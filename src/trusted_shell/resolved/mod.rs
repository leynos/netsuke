//! Carry the complete execution value the manifest-facing layer may not build.
//!
//! A resolved shell holds only what execution needs: the registry name as an
//! owned string, one absolute executable path, and the fixed arguments. It has
//! private fields, read-only accessors, no serialization, and one constructor
//! visible only to the resolver, so no manifest value, template, or adapter can
//! fabricate one. The persisted form belongs to the action-plan codec.

use camino::{Utf8Path, Utf8PathBuf};

/// Represent a resolved selection: direct execution, or one resolved shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ResolvedSelection {
    /// Run the command directly without a shell.
    Direct,
    /// Run the rendered source through the resolved shell.
    Shell(ResolvedShell),
}

/// Represent one resolved shell invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedShell {
    /// The registry name the selection used.
    name: String,
    /// The one absolute executable inspection accepted.
    executable: Utf8PathBuf,
    /// The fixed arguments that precede the rendered source.
    args: Vec<String>,
}

impl ResolvedShell {
    /// Retain the resolved parts; visible only to the resolver.
    pub(in crate::trusted_shell) const fn new(
        name: String,
        executable: Utf8PathBuf,
        args: Vec<String>,
    ) -> Self {
        Self {
            name,
            executable,
            args,
        }
    }

    /// Borrow the registry name.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3: read by structured-command lowering only \
                      from 11.3.1"
        )
    )]
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Borrow the resolved absolute executable.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3: read by structured-command lowering only \
                      from 11.3.1"
        )
    )]
    pub(crate) fn executable(&self) -> &Utf8Path {
        &self.executable
    }

    /// Borrow the fixed arguments.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3: read by structured-command lowering only \
                      from 11.3.1"
        )
    )]
    pub(crate) fn args(&self) -> &[String] {
        &self.args
    }
}
