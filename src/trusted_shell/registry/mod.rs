//! Translate configured definitions into validated executable references.
//!
//! A definition reaches the domain as three owned fields, so this module names
//! no configuration type. Parsing accepts exactly what the configuration
//! schema accepts for an executable: a bare program name, or an absolute path
//! on the host family. That agreement with the schema's own parser is a
//! property test in the crate's `tests` module, where importing it is
//! permitted.

#[cfg(test)]
mod tests;

use crate::shell_selection::{HostFamily, ShellName};
use thiserror::Error;

/// One operator entry, translated from configuration without a CLI type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConfiguredShell {
    /// The name a manifest selects.
    pub(crate) name: ShellName,
    /// The executable spelling exactly as the operator declared it.
    pub(crate) executable: String,
    /// The fixed arguments that precede the rendered source.
    pub(crate) args: Vec<String>,
}

/// One validated entry the resolver searches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::trusted_shell) struct RegistryEntry {
    /// The name a manifest selects.
    pub(in crate::trusted_shell) name: ShellName,
    /// The parsed executable reference.
    pub(in crate::trusted_shell) executable: ExecutableReference,
    /// The fixed arguments that precede the rendered source.
    pub(in crate::trusted_shell) args: Vec<String>,
}

/// Reference one executable without searching or inspecting it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::trusted_shell) enum ExecutableReference {
    /// Inspect this absolute path exactly as it is spelled.
    Absolute(String),
    /// Search the trusted directories for this bare name.
    Bare(String),
}

impl ExecutableReference {
    /// Parse one configured spelling under the host family's rules.
    ///
    /// # Errors
    ///
    /// Returns [`ShellFault::Spelling`] when the text is empty, contains NUL,
    /// is `.` or `..`, is relative, or is Windows drive-relative or rooted
    /// without a drive.
    pub(in crate::trusted_shell) fn parse(
        text: &str,
        host: HostFamily,
    ) -> Result<Self, ShellFault> {
        if !is_accepted_spelling(text, host) {
            return Err(ShellFault::Spelling);
        }
        Ok(if host.is_absolute_path(text) {
            Self::Absolute(text.to_owned())
        } else {
            Self::Bare(text.to_owned())
        })
    }
}

/// Report whether `text` is an accepted executable spelling on `host`.
///
/// This restates the configuration schema's acceptance without importing it;
/// the agreement is checked by a property test.
fn is_accepted_spelling(text: &str, host: HostFamily) -> bool {
    if has_rejected_character(text) || matches!(text, "." | "..") {
        return false;
    }
    match host {
        HostFamily::UnixLike => text.starts_with('/') || !text.contains(['/', '\\']),
        HostFamily::Windows => {
            host.is_absolute_path(text) || (!has_drive_prefix(text) && !text.contains(['/', '\\']))
        }
    }
}

/// Report whether `text` is empty or contains a NUL byte.
fn has_rejected_character(text: &str) -> bool {
    text.is_empty() || text.contains('\0')
}

/// Report whether `text` begins with an ASCII drive letter and a colon.
fn has_drive_prefix(text: &str) -> bool {
    let mut characters = text.chars();
    matches!(
        (characters.next(), characters.next()),
        (Some(drive), Some(':')) if drive.is_ascii_alphabetic()
    )
}

/// Classify the registry rules a definition may violate.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub(crate) enum ShellFault {
    /// Report a name that reuses a built-in shell.
    #[error("its name is a built-in shell")]
    Reserved,
    /// Report a name an earlier definition already declares.
    #[error("its name repeats the definition at index {first}")]
    Duplicate {
        /// Position of the definition that claimed the name first.
        first: usize,
    },
    /// Report an executable spelling the host family cannot accept.
    #[error("its executable is not a valid spelling on this host")]
    Spelling,
}
