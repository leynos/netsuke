//! Search the admitted directories and inspect executable candidates.
//!
//! These methods and helpers are the resolver's search half: candidate joining
//! is textual under the host family's separator, the unsafe-name rule applies
//! only on Windows, and an inspection fault stops the search with its error
//! retained. Candidates are visited directory-major and extension-minor, which
//! is the order the verification model states.

use super::{HostLookups, ShellResolver};
use crate::shell_selection::{HostFamily, ShellName};
use crate::trusted_shell::error::{
    Inspection, ShellResolutionError, SystemLocationFault, UnavailableCause, UnusableReason,
};
use crate::trusted_shell::resolved::ResolvedShell;
use crate::trusted_shell::search_path::{AdmittedDirectory, SearchPath, pathext};
use camino::{Utf8Path, Utf8PathBuf};
use std::io;

/// One executable reference to resolve and the arguments it receives.
pub(super) struct Invocation<'a> {
    /// The registry name the selection used.
    pub(super) name: &'a ShellName,
    /// The executable spelling to inspect directly or search for.
    pub(super) reference: &'a str,
    /// The fixed arguments that precede the rendered source.
    pub(super) args: Vec<String>,
}

/// The validated search inputs for one bare name.
struct SearchPlan {
    /// The admitted directories, in `PATH` order.
    path: SearchPath,
    /// The extension columns to try within each directory.
    columns: Vec<String>,
}

/// Classify one candidate inspection.
enum CandidateOutcome {
    /// The candidate is a regular executable.
    Hit,
    /// The candidate is absent or unusable; the search continues.
    Miss,
    /// The candidate exists but cannot be executed.
    Unusable(UnusableReason),
    /// The inspection failed in a way that stops the search.
    Fault(io::Error),
}

impl ShellResolver {
    /// Inspect one absolute executable exactly as it is spelled.
    pub(super) fn resolve_absolute<I, L>(
        &self,
        invocation: Invocation<'_>,
        lookups: &HostLookups<I, L>,
    ) -> Result<ResolvedShell, ShellResolutionError>
    where
        I: Fn(&Utf8Path) -> io::Result<Inspection>,
        L: Fn() -> Result<Utf8PathBuf, SystemLocationFault>,
    {
        if self.environment.host() == HostFamily::Windows
            && is_unsafe_absolute(invocation.reference)
        {
            return Err(ShellResolutionError::Unavailable {
                name: invocation.name.clone(),
                cause: UnavailableCause::UnsafeName {
                    executable: invocation.reference.to_owned(),
                },
            });
        }
        let executable = Utf8PathBuf::from(invocation.reference);
        inspect_exact(invocation, executable, lookups)
    }

    /// Validate the environment and derive the candidate columns.
    fn plan_search(
        &self,
        invocation: &Invocation<'_>,
        host: HostFamily,
    ) -> Result<SearchPlan, ShellResolutionError> {
        let reference = invocation.reference;
        let extensions = match host {
            HostFamily::UnixLike => None,
            HostFamily::Windows => Some(
                pathext::parse_pathext(self.environment.raw_pathext()).map_err(|fault| {
                    ShellResolutionError::TrustedEnvironment {
                        name: invocation.name.clone(),
                        fault,
                    }
                })?,
            ),
        };
        if self.environment.raw_path().is_none() {
            return Err(ShellResolutionError::Unavailable {
                name: invocation.name.clone(),
                cause: UnavailableCause::SearchPathUnset,
            });
        }
        let path = SearchPath::admit(&self.environment);
        if path.kept().is_empty() {
            return Err(ShellResolutionError::Unavailable {
                name: invocation.name.clone(),
                cause: UnavailableCause::NoAdmissibleDirectory {
                    skipped: path.skipped().to_vec(),
                },
            });
        }
        if host == HostFamily::Windows && is_unsafe_name(reference) {
            return Err(ShellResolutionError::Unavailable {
                name: invocation.name.clone(),
                cause: UnavailableCause::UnsafeName {
                    executable: reference.to_owned(),
                },
            });
        }
        let columns: Vec<String> = match extensions {
            Some(parsed) if !is_extended(reference) => parsed,
            _ => vec![String::new()],
        };
        Ok(SearchPlan { path, columns })
    }

    /// Search the admitted directories for one bare executable name.
    pub(super) fn search<I, L>(
        &self,
        invocation: Invocation<'_>,
        lookups: &HostLookups<I, L>,
    ) -> Result<ResolvedShell, ShellResolutionError>
    where
        I: Fn(&Utf8Path) -> io::Result<Inspection>,
        L: Fn() -> Result<Utf8PathBuf, SystemLocationFault>,
    {
        let host = self.environment.host();
        let reference = invocation.reference;
        let plan = self.plan_search(&invocation, host)?;
        let columns = plan.columns;
        let mut first_unusable = None;
        let candidates = plan.path.kept().iter().flat_map(|directory| {
            columns.iter().map(move |suffix| {
                (
                    directory,
                    join_candidate(directory, reference, suffix, host),
                )
            })
        });
        for (directory, candidate) in candidates {
            match inspect_candidate(&lookups.inspect, &candidate) {
                CandidateOutcome::Hit => {
                    return Ok(ResolvedShell::new(
                        invocation.name.as_str().to_owned(),
                        candidate,
                        invocation.args,
                    ));
                }
                CandidateOutcome::Miss => {}
                CandidateOutcome::Unusable(reason) => {
                    first_unusable.get_or_insert_with(|| (directory.index(), reason));
                }
                CandidateOutcome::Fault(source) => {
                    return Err(ShellResolutionError::Unavailable {
                        name: invocation.name.clone(),
                        cause: UnavailableCause::Inspection {
                            executable: candidate,
                            entry: Some(directory.index()),
                            source,
                        },
                    });
                }
            }
        }
        Err(ShellResolutionError::Unavailable {
            name: invocation.name.clone(),
            cause: UnavailableCause::NotOnSearchPath {
                executable: reference.to_owned(),
                skipped: plan.path.skipped().to_vec(),
                first_unusable,
            },
        })
    }
}

/// Classify one inspection result.
fn inspect_candidate<I>(inspect: &I, candidate: &Utf8Path) -> CandidateOutcome
where
    I: Fn(&Utf8Path) -> io::Result<Inspection>,
{
    match inspect(candidate) {
        Ok(Inspection::Executable) => CandidateOutcome::Hit,
        Ok(Inspection::Missing) => CandidateOutcome::Miss,
        Ok(Inspection::Unusable(reason)) => CandidateOutcome::Unusable(reason),
        Err(source) => CandidateOutcome::Fault(source),
    }
}

/// Inspect one exact executable path and classify the outcome.
fn inspect_exact<I, L>(
    invocation: Invocation<'_>,
    executable: Utf8PathBuf,
    lookups: &HostLookups<I, L>,
) -> Result<ResolvedShell, ShellResolutionError>
where
    I: Fn(&Utf8Path) -> io::Result<Inspection>,
    L: Fn() -> Result<Utf8PathBuf, SystemLocationFault>,
{
    let name = invocation.name;
    match (lookups.inspect)(&executable) {
        Ok(Inspection::Executable) => Ok(ResolvedShell::new(
            name.as_str().to_owned(),
            executable,
            invocation.args,
        )),
        Ok(Inspection::Missing) => Err(ShellResolutionError::Unavailable {
            name: name.clone(),
            cause: UnavailableCause::Missing { executable },
        }),
        Ok(Inspection::Unusable(reason)) => Err(ShellResolutionError::Unavailable {
            name: name.clone(),
            cause: UnavailableCause::Unusable { executable, reason },
        }),
        Err(source) => Err(ShellResolutionError::Unavailable {
            name: name.clone(),
            cause: UnavailableCause::Inspection {
                executable,
                entry: None,
                source,
            },
        }),
    }
}

/// Join one candidate path textually under the host family's separator.
fn join_candidate(
    directory: &AdmittedDirectory,
    reference: &str,
    suffix: &str,
    host: HostFamily,
) -> Utf8PathBuf {
    let mut text = directory.as_str().to_owned();
    let separated = match host {
        HostFamily::UnixLike => text.ends_with('/'),
        HostFamily::Windows => text.ends_with(['/', '\\']),
    };
    if !separated {
        text.push(match host {
            HostFamily::UnixLike => '/',
            HostFamily::Windows => '\\',
        });
    }
    text.push_str(reference);
    text.push_str(suffix);
    Utf8PathBuf::from(text)
}

/// Report whether the final component already carries an extension (D21).
fn is_extended(reference: &str) -> bool {
    reference
        .rfind('.')
        .is_some_and(|position| position != 0 && position + 1 != reference.len())
}

/// Report whether an absolute Windows executable cannot be resolved safely.
fn is_unsafe_absolute(text: &str) -> bool {
    crate::trusted_shell::search_path::names_windows_namespace(text) || {
        let final_component = text.rsplit(['/', '\\']).next().unwrap_or(text);
        is_unsafe_name(final_component)
    }
}

/// Report whether one Windows file-name component is unsafe (D22).
fn is_unsafe_name(component: &str) -> bool {
    if component.ends_with('.') || component.ends_with(' ') {
        return true;
    }
    if component.chars().any(|character| {
        character.is_control() || matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*')
    }) {
        return true;
    }
    has_reserved_stem(component)
}

/// Report whether the text before the first dot names a Windows device.
fn has_reserved_stem(component: &str) -> bool {
    let stem = component
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut characters = upper.chars();
    matches!(
        (
            characters.next(),
            characters.next(),
            characters.next(),
            characters.next(),
        ),
        (Some('C'), Some('O'), Some('M'), Some(digit))
            | (Some('L'), Some('P'), Some('T'), Some(digit))
            if matches!(digit, '0'..='9' | '¹' | '²' | '³')
    )
}
