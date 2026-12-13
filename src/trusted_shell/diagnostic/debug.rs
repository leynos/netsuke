//! Redacted `Debug` rendering for the shell diagnostic.
//!
//! The enum retains an inspection failure as its source, and a derived `Debug`
//! would print that error's text. This implementation reports the class and
//! the localized message only, so no operator or `PATH` text reaches a debug
//! rendering (`INV-BOUND`); `thiserror` still exposes the source.

use super::ShellDiagnostic;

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
