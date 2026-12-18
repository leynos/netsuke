//! Resolve a shell selection against the trusted environment and registry.
//!
//! Construction checks the registry once, so no caller can build one whose
//! entries shadow a built-in, repeat a name, or carry a spelling the host
//! cannot accept. Resolution is then total over the selection: it can report
//! an unknown name, an unsupported built-in, a trusted-environment fault, or
//! an unavailable executable, but never a configuration fault. Both conversions
//! meet in one crate-internal diagnostic type, and the value carries only the
//! name, one absolute executable, and the fixed arguments.
//!
//! The resolver reads no process state of its own: the captured
//! [`TrustedEnvironment`] supplies the values, and [`HostLookups`] supplies the
//! one executable inspection and the trusted Windows PowerShell locator. No
//! parameter can carry a command's environment overlay, a manifest value, or a
//! workspace directory.

mod search;

use super::error::{
    Inspection, MisconfiguredShell, ShellResolutionError, SystemLocationFault, UnavailableCause,
};
use super::registry::ShellFault;
use super::registry::{ConfiguredShell, ExecutableReference, RegistryEntry};
use super::resolved::{ResolvedSelection, ResolvedShell};
use super::search_path::TrustedEnvironment;
use crate::shell_selection::{BuiltInExecutable, BuiltInShell, ShellName, ShellSelection};
use camino::{Utf8Path, Utf8PathBuf};
use search::Invocation;
use std::io;

/// Host facilities the resolver may consult, injected by the adapters.
pub(crate) struct HostLookups<I, L> {
    /// Inspect one candidate path, classifying what the filesystem reports.
    pub(crate) inspect: I,
    /// Locate the trusted Windows PowerShell executable.
    pub(crate) locate_power_shell: L,
}

/// Hold the trusted environment and the validated registry.
pub(crate) struct ShellResolver {
    /// The captured host values, read once before any command overlay exists.
    environment: TrustedEnvironment,
    /// The validated configured entries, in declaration order.
    entries: Vec<RegistryEntry>,
}

impl ShellResolver {
    /// Build a resolver, rejecting an inadmissible registry.
    ///
    /// # Errors
    ///
    /// Returns the first definition that reuses a built-in name, repeats an
    /// earlier name, or carries a spelling the host family cannot accept.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3: the composition root builds the resolver \
                      only from 11.3.1"
        )
    )]
    pub(crate) fn new(
        environment: TrustedEnvironment,
        configured: Vec<ConfiguredShell>,
    ) -> Result<Self, MisconfiguredShell> {
        let host = environment.host();
        let mut entries: Vec<RegistryEntry> = Vec::with_capacity(configured.len());
        for (index, definition) in configured.into_iter().enumerate() {
            let duplicate = entries
                .iter()
                .position(|entry| entry.name.as_str() == definition.name.as_str())
                .map(|first| ShellFault::Duplicate { first });
            let broken = if BuiltInShell::lookup(&definition.name).is_some() {
                Some(ShellFault::Reserved)
            } else {
                duplicate
            };
            if let Some(fault) = broken {
                return Err(MisconfiguredShell {
                    index,
                    name: definition.name,
                    fault,
                });
            }
            let executable = ExecutableReference::parse(&definition.executable, host).map_err(
                |spelling_fault| MisconfiguredShell {
                    index,
                    name: definition.name.clone(),
                    fault: spelling_fault,
                },
            )?;
            entries.push(RegistryEntry {
                name: definition.name,
                executable,
                args: definition.args,
            });
        }
        Ok(Self {
            environment,
            entries,
        })
    }

    /// Build a resolver without registry validation, for lookup-order tests.
    ///
    /// This exists so a test can present a configured entry that shadows a
    /// built-in and prove the built-in lookup wins; no production caller can
    /// build such a registry.
    #[cfg(test)]
    pub(crate) const fn from_entries_unchecked(
        environment: TrustedEnvironment,
        entries: Vec<RegistryEntry>,
    ) -> Self {
        Self {
            environment,
            entries,
        }
    }

    /// Resolve one selection into the execution value or a typed failure.
    ///
    /// # Errors
    ///
    /// Returns an unknown, unsupported, trusted-environment, or unavailable
    /// outcome; a misconfigured registry cannot reach this call.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3: structured-command lowering calls this \
                      only from 11.3.1"
        )
    )]
    pub(crate) fn resolve<I, L>(
        &self,
        selection: &ShellSelection,
        lookups: &HostLookups<I, L>,
    ) -> Result<ResolvedSelection, ShellResolutionError>
    where
        I: Fn(&Utf8Path) -> io::Result<Inspection>,
        L: Fn() -> Result<Utf8PathBuf, SystemLocationFault>,
    {
        match selection {
            ShellSelection::Direct => Ok(ResolvedSelection::Direct),
            ShellSelection::PlatformDefault => {
                self.resolve_built_in(BuiltInShell::host_default(self.environment.host()), lookups)
            }
            ShellSelection::Named(name) => self.resolve_named(name, lookups),
        }
    }

    /// Resolve a named selection through the built-ins and then the registry.
    fn resolve_named<I, L>(
        &self,
        name: &ShellName,
        lookups: &HostLookups<I, L>,
    ) -> Result<ResolvedSelection, ShellResolutionError>
    where
        I: Fn(&Utf8Path) -> io::Result<Inspection>,
        L: Fn() -> Result<Utf8PathBuf, SystemLocationFault>,
    {
        if let Some(shell) = BuiltInShell::lookup(name) {
            return self.resolve_built_in(shell, lookups);
        }
        self.entries
            .iter()
            .find(|entry| entry.name.as_str() == name.as_str())
            .map_or_else(
                || Err(ShellResolutionError::Unknown { name: name.clone() }),
                |entry| self.resolve_entry(entry, lookups),
            )
    }

    /// Resolve one built-in through its fixed invocation.
    fn resolve_built_in<I, L>(
        &self,
        shell: BuiltInShell,
        lookups: &HostLookups<I, L>,
    ) -> Result<ResolvedSelection, ShellResolutionError>
    where
        I: Fn(&Utf8Path) -> io::Result<Inspection>,
        L: Fn() -> Result<Utf8PathBuf, SystemLocationFault>,
    {
        let host = self.environment.host();
        if !shell.is_supported_on(host) {
            return Err(ShellResolutionError::Unsupported { shell, host });
        }
        let name = ShellName::from(shell);
        let args: Vec<String> = shell
            .fixed_args()
            .iter()
            .map(|arg| (*arg).to_owned())
            .collect();
        let resolved = match shell.executable() {
            BuiltInExecutable::AbsolutePath(path) => self.resolve_absolute(
                Invocation {
                    name: &name,
                    reference: path,
                    args,
                },
                lookups,
            )?,
            BuiltInExecutable::BareName(bare) => self.search(
                Invocation {
                    name: &name,
                    reference: bare,
                    args,
                },
                lookups,
            )?,
            BuiltInExecutable::TrustedSystemLocation => {
                let executable = (lookups.locate_power_shell)().map_err(|fault| {
                    ShellResolutionError::Unavailable {
                        name: name.clone(),
                        cause: UnavailableCause::SystemLocation { fault },
                    }
                })?;
                ResolvedShell::new(name.as_str().to_owned(), executable, args)
            }
        };
        Ok(ResolvedSelection::Shell(resolved))
    }

    /// Resolve one configured entry through its parsed executable reference.
    fn resolve_entry<I, L>(
        &self,
        entry: &RegistryEntry,
        lookups: &HostLookups<I, L>,
    ) -> Result<ResolvedSelection, ShellResolutionError>
    where
        I: Fn(&Utf8Path) -> io::Result<Inspection>,
        L: Fn() -> Result<Utf8PathBuf, SystemLocationFault>,
    {
        let name = entry.name.clone();
        let resolved = match &entry.executable {
            ExecutableReference::Absolute(text) => self.resolve_absolute(
                Invocation {
                    name: &name,
                    reference: text,
                    args: entry.args.clone(),
                },
                lookups,
            )?,
            ExecutableReference::Bare(bare) => self.search(
                Invocation {
                    name: &name,
                    reference: bare,
                    args: entry.args.clone(),
                },
                lookups,
            )?,
        };
        Ok(ResolvedSelection::Shell(resolved))
    }
}
