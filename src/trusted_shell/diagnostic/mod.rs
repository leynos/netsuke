//! Convert typed shell failures into one bounded, localized diagnostic.
//!
//! The Kani build allows `unused_assignments` for this module alone: the Kani
//! compiler reports the derived diagnostic's field reads as dead under
//! `--cfg kani`, while every other build lints it normally. The module is
//! presentation-only and outside the proof boundary.
//!
//! Configuration faults and resolution failures meet here, so the rest of the
//! system never renders user-facing text. Messages use closed selectors on a
//! cause or fault token, and program-rendered fragments (`$skipped`,
//! `$first_unusable`, `$reason`, `$builtins`, and the listing command) carry
//! technical identifiers whose internal words stay as identifiers. Operator
//! text is bounded and escaped with the configuration text helpers, so no
//! diagnostic echoes a complete `PATH`, `PATHEXT`, or arbitrarily long value,
//! and an inspection failure travels as the diagnostic's source rather than as
//! interpolated text.

#![cfg_attr(kani, allow(unused_assignments))]

use crate::cli::config::shells::preview::{bounded, preview};
use crate::localization::{LocalizedMessage, keys, message};
use crate::shell_selection::{BuiltInShell, HostFamily};
use crate::trusted_shell::error::{
    MisconfiguredShell, PathExtFault, ShellResolutionError, SystemLocationCause,
    SystemLocationFault, UnavailableCause, UnusableReason,
};
use crate::trusted_shell::registry::ShellFault;
use crate::trusted_shell::search_path::{EntryIndex, SkipReason};
use miette::Diagnostic;
use std::io;
use thiserror::Error;

/// The configuration key a misconfigured definition occupies.
fn definition_key(index: usize) -> String {
    format!("shells[{index}]")
}

/// List the built-in shells this host supports.
fn supported_builtins(host: HostFamily) -> String {
    BuiltInShell::ALL
        .iter()
        .filter(|shell| shell.is_supported_on(host))
        .map(|shell| shell.name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Name one skipped-component kind as a stable diagnostic token.
const fn skip_kind(reason: SkipReason) -> &'static str {
    match reason {
        SkipReason::NotUnicode => "not unicode",
        SkipReason::Nul => "nul",
        SkipReason::Empty => "empty",
        SkipReason::Quoted => "quoted",
        SkipReason::DeviceNamespace => "device namespace",
        SkipReason::NotAbsolute => "not absolute",
    }
}

/// Name one unusable-candidate kind as a stable diagnostic token.
const fn unusable_kind(reason: UnusableReason) -> &'static str {
    match reason {
        UnusableReason::NotRegularOrExecutable => "not a regular executable file",
        UnusableReason::PermissionDenied => "permission denied",
    }
}

/// Render the bounded skipped-entry summary: at most three indexes and a count.
fn skipped_summary(skipped: &[(EntryIndex, SkipReason)]) -> String {
    if skipped.is_empty() {
        return "none".to_owned();
    }
    let shown = skipped
        .iter()
        .take(3)
        .map(|(index, reason)| format!("{}: {}", index.get(), skip_kind(*reason)))
        .collect::<Vec<_>>()
        .join("; ");
    format!("{} ({shown})", skipped.len())
}

/// Render the first unusable entry, if one was remembered.
fn first_unusable_summary(first: Option<(EntryIndex, UnusableReason)>) -> String {
    match first {
        None => "none".to_owned(),
        Some((index, reason)) => format!("{} ({})", index.get(), unusable_kind(reason)),
    }
}

/// The listing command for the faulty variable, with zero-based positions.
const PATHEXT_LIST_COMMAND: &str =
    "$i=0; $env:PATHEXT -split ';' | ForEach-Object { '{0}: {1}' -f $i++, $_ }";

/// One localized shell diagnostic.
///
/// `Debug` is hand-written so a retained inspection error's text never leaks;
/// `thiserror` still exposes it through `source`.
#[derive(Error, Diagnostic)]
pub(crate) enum ShellDiagnostic {
    /// No built-in or configured entry declares the name.
    #[error("{message}")]
    #[diagnostic(code(netsuke::shell::unknown))]
    Unknown {
        /// Localized summary naming the requested shell.
        message: LocalizedMessage,
        /// Localized hint naming the registry remedies.
        #[help]
        help: LocalizedMessage,
    },
    /// The built-in is valid but does not support this host.
    #[error("{message}")]
    #[diagnostic(code(netsuke::shell::unsupported))]
    Unsupported {
        /// Localized summary naming the requested shell.
        message: LocalizedMessage,
        /// Localized hint naming the registry remedies.
        #[help]
        help: LocalizedMessage,
    },
    /// The shell is valid but no executable could be resolved.
    #[error("{message}")]
    #[diagnostic(code(netsuke::shell::unavailable))]
    Unavailable {
        /// Localized summary naming the cause.
        message: LocalizedMessage,
        /// Localized hint naming the installation remedies.
        #[help]
        help: LocalizedMessage,
        /// The inspection failure, when one stopped the search.
        #[source]
        source: Option<io::Error>,
    },
    /// A configured definition violates the registry contract.
    #[error("{message}")]
    #[diagnostic(code(netsuke::shell::misconfigured))]
    Misconfigured {
        /// Localized summary naming the key and definition.
        message: LocalizedMessage,
        /// Localized hint naming the registry remedies.
        #[help]
        help: LocalizedMessage,
    },
    /// The trusted environment contains a rejected `PATHEXT` entry.
    #[error("{message}")]
    #[diagnostic(code(netsuke::shell::trusted_environment))]
    EnvironmentEntry {
        /// Localized summary naming the variable and entry.
        message: LocalizedMessage,
        /// Localized hint naming the environment remedies.
        #[help]
        help: LocalizedMessage,
    },
    /// The trusted environment holds a rejected `PATHEXT` value.
    #[error("{message}")]
    #[diagnostic(code(netsuke::shell::trusted_environment))]
    EnvironmentValue {
        /// Localized summary naming the variable and fault.
        message: LocalizedMessage,
        /// Localized hint naming the environment remedies.
        #[help]
        help: LocalizedMessage,
    },
}

/// Render a diagnostic's class and message without echoing its I/O source.
impl std::fmt::Debug for ShellDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (class, message) = match self {
            Self::Unknown { message, .. } => ("Unknown", message),
            Self::Unsupported { message, .. } => ("Unsupported", message),
            Self::Unavailable { message, .. } => ("Unavailable", message),
            Self::Misconfigured { message, .. } => ("Misconfigured", message),
            Self::EnvironmentEntry { message, .. } => ("EnvironmentEntry", message),
            Self::EnvironmentValue { message, .. } => ("EnvironmentValue", message),
        };
        f.debug_struct(class).field("message", message).finish()
    }
}

impl ShellDiagnostic {
    /// Convert one resolution failure for the given host family.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3: the composition root converts failures only \
                      from 11.3.1"
        )
    )]
    pub(crate) fn from_resolution(error: ShellResolutionError, host: HostFamily) -> Self {
        let registry_help = || {
            message(keys::SHELL_SELECTION_HELP_REGISTRY)
                .with_arg("builtins", supported_builtins(host))
        };
        match error {
            ShellResolutionError::Unknown { name } => Self::Unknown {
                message: message(keys::SHELL_SELECTION_UNKNOWN).with_arg("name", name.as_str()),
                help: registry_help(),
            },
            ShellResolutionError::Unsupported { shell, .. } => Self::Unsupported {
                message: message(keys::SHELL_SELECTION_UNSUPPORTED).with_arg("name", shell.name()),
                help: registry_help(),
            },
            ShellResolutionError::TrustedEnvironment { fault, .. } => {
                Self::from_environment(&fault)
            }
            ShellResolutionError::Unavailable { name, cause } => {
                Self::from_unavailable(name.as_str(), cause)
            }
        }
    }

    /// Convert one configuration failure for the given host family.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3: the composition root converts failures only \
                      from 11.3.1"
        )
    )]
    pub(crate) fn from_configuration(error: &MisconfiguredShell, host: HostFamily) -> Self {
        let fault = match error.fault {
            ShellFault::Reserved => "reserved",
            ShellFault::Duplicate { .. } => "duplicate",
            ShellFault::Spelling => "spelling",
        };
        Self::Misconfigured {
            message: message(keys::SHELL_SELECTION_MISCONFIGURED)
                .with_arg("fault", fault)
                .with_arg("key", definition_key(error.index))
                .with_arg("name", error.name.as_str()),
            help: message(keys::SHELL_SELECTION_HELP_REGISTRY)
                .with_arg("builtins", supported_builtins(host)),
        }
    }

    /// Build the trusted-environment diagnostic for one extension fault.
    fn from_environment(fault: &PathExtFault) -> Self {
        let help = || {
            message(keys::SHELL_SELECTION_HELP_ENVIRONMENT)
                .with_arg("variable", "PATHEXT")
                .with_arg("command", PATHEXT_LIST_COMMAND)
        };
        match fault {
            PathExtFault::EntryBlank { index } => Self::EnvironmentEntry {
                message: message(keys::SHELL_SELECTION_ENVIRONMENT_ENTRY)
                    .with_arg("fault", "blank")
                    .with_arg("variable", "PATHEXT")
                    .with_arg("index", index.get()),
                help: help(),
            },
            PathExtFault::EntryMalformed { index } => Self::EnvironmentEntry {
                message: message(keys::SHELL_SELECTION_ENVIRONMENT_ENTRY)
                    .with_arg("fault", "malformed")
                    .with_arg("variable", "PATHEXT")
                    .with_arg("index", index.get()),
                help: help(),
            },
            PathExtFault::ValueNotUnicode => Self::EnvironmentValue {
                message: message(keys::SHELL_SELECTION_ENVIRONMENT_VALUE)
                    .with_arg("fault", "not_unicode")
                    .with_arg("variable", "PATHEXT"),
                help: help(),
            },
            PathExtFault::ValueNul => Self::EnvironmentValue {
                message: message(keys::SHELL_SELECTION_ENVIRONMENT_VALUE)
                    .with_arg("fault", "nul")
                    .with_arg("variable", "PATHEXT"),
                help: help(),
            },
            PathExtFault::ValueEmpty => Self::EnvironmentValue {
                message: message(keys::SHELL_SELECTION_ENVIRONMENT_VALUE)
                    .with_arg("fault", "empty")
                    .with_arg("variable", "PATHEXT"),
                help: help(),
            },
        }
    }

    /// Build the unavailable diagnostic for one cause.
    fn from_unavailable(name: &str, cause: UnavailableCause) -> Self {
        let (summary, source) = Self::unavailable_parts(name, cause);
        Self::Unavailable {
            message: summary,
            help: message(keys::SHELL_SELECTION_HELP_INSTALL),
            source,
        }
    }

    /// Build the message and retained source for one unavailable cause.
    fn unavailable_parts(
        name: &str,
        cause: UnavailableCause,
    ) -> (LocalizedMessage, Option<io::Error>) {
        match cause {
            UnavailableCause::SearchPathUnset => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "search_path_unset")
                    .with_arg("name", name),
                None,
            ),
            UnavailableCause::NoAdmissibleDirectory { skipped } => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "no_admissible")
                    .with_arg("name", name)
                    .with_arg("skipped", skipped_summary(&skipped)),
                None,
            ),
            UnavailableCause::NotOnSearchPath {
                executable,
                skipped,
                first_unusable,
            } => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "not_on_search_path")
                    .with_arg("name", name)
                    .with_arg("executable", bounded(&executable))
                    .with_arg("skipped", skipped_summary(&skipped))
                    .with_arg("first_unusable", first_unusable_summary(first_unusable)),
                None,
            ),
            UnavailableCause::SystemLocation { fault } => Self::system_location(name, fault),
            UnavailableCause::Missing { executable } => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "missing")
                    .with_arg("name", name)
                    .with_arg("executable", bounded(executable.as_str())),
                None,
            ),
            UnavailableCause::Unusable { executable, reason } => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "unusable")
                    .with_arg("name", name)
                    .with_arg("executable", bounded(executable.as_str()))
                    .with_arg("reason", unusable_kind(reason)),
                None,
            ),
            UnavailableCause::UnsafeName {
                executable,
                skipped,
            } => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "unsafe_name")
                    .with_arg("name", name)
                    .with_arg("executable", bounded(&executable))
                    .with_arg("skipped", skipped_summary(&skipped)),
                None,
            ),
            UnavailableCause::Inspection {
                skipped, source, ..
            } => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "inspection")
                    .with_arg("name", name)
                    .with_arg("skipped", skipped_summary(&skipped)),
                Some(source),
            ),
        }
    }

    /// Build the unavailable parts for one trusted-locator failure.
    fn system_location(
        name: &str,
        fault: SystemLocationFault,
    ) -> (LocalizedMessage, Option<io::Error>) {
        let expected = fault
            .expected
            .as_ref()
            .map_or_else(String::new, |path| preview(path.as_str()));
        match fault.cause {
            SystemLocationCause::DirectoryUnusable => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "system_location_directory")
                    .with_arg("name", name),
                None,
            ),
            SystemLocationCause::Missing => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "system_location_missing")
                    .with_arg("name", name)
                    .with_arg("expected", expected),
                None,
            ),
            SystemLocationCause::NotRegularFile => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "system_location_not_regular")
                    .with_arg("name", name)
                    .with_arg("expected", expected),
                None,
            ),
            SystemLocationCause::Inspection(source) => (
                message(keys::SHELL_SELECTION_UNAVAILABLE)
                    .with_arg("cause", "system_location_inspection")
                    .with_arg("name", name),
                Some(source),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
