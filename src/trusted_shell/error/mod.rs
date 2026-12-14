//! Classify trusted-shell failures with bounded, non-echoing detail.
//!
//! A fault names the variable and, where one exists, the zero-based entry
//! index. It never retains the raw value: `PATH` and `PATHEXT` can be large,
//! and a diagnostic that echoed one would be both unbounded and sensitive.
//!
//! Configuration faults and resolution failures are distinct types, because
//! construction fails only as misconfigured and resolution cannot fail for a
//! configuration reason. Both convert into one localized diagnostic at the
//! application boundary; nothing here renders user-facing text.

use super::registry::ShellFault;
use super::search_path::{EntryIndex, SkipReason};
use crate::shell_selection::{BuiltInShell, HostFamily, ShellName};
use camino::Utf8PathBuf;
use std::fmt;
use std::io;
use thiserror::Error;

/// Classify a rejected `PATHEXT` value or entry.
///
/// The parser constructs every variant, and the derived trait implementations
/// read the retained index, so this type needs no `dead_code` expectation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PathExtFault {
    /// The whole value is not valid Unicode.
    ValueNotUnicode,
    /// The whole value contains a NUL byte.
    ValueNul,
    /// The whole value is empty.
    ValueEmpty,
    /// One entry is empty after trimming ASCII spaces and tabs.
    EntryBlank {
        /// Position of the offending entry, counted from zero.
        index: EntryIndex,
    },
    /// One entry does not match the raw extension grammar.
    EntryMalformed {
        /// Position of the offending entry, counted from zero.
        index: EntryIndex,
    },
}

/// Classify what one executable inspection found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Inspection {
    /// The candidate is a regular executable.
    Executable,
    /// The candidate is absent or is not a directory entry.
    Missing,
    /// The candidate exists but cannot be executed.
    Unusable(UnusableReason),
}

/// Classify why a present candidate is unusable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnusableReason {
    /// The path is not a regular file with an execute bit.
    NotRegularOrExecutable,
    /// The process may not reach the path.
    PermissionDenied,
}

/// Domain view of the trusted locator's failure; no locator type.
pub(crate) struct SystemLocationFault {
    /// The path the locator expected, when it could name one.
    pub(crate) expected: Option<Utf8PathBuf>,
    /// Why the location could not be used.
    pub(crate) cause: SystemLocationCause,
}

/// Classify why the trusted Windows PowerShell location is unusable.
pub(crate) enum SystemLocationCause {
    /// The host supplied no usable system directory.
    DirectoryUnusable,
    /// The expected executable is absent.
    Missing,
    /// The expected path is not a regular file.
    NotRegularFile,
    /// The expected path could not be inspected.
    Inspection(io::Error),
}

/// Report the first registry fault a construction attempt found.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("shells[{index}] ({name}) is misconfigured: {fault}")]
pub(crate) struct MisconfiguredShell {
    /// Position of the offending definition.
    pub(crate) index: usize,
    /// Name the offending definition declares.
    pub(crate) name: ShellName,
    /// The rule the definition breaks.
    pub(crate) fault: ShellFault,
}

/// Classify every resolution failure that is not a configuration fault.
#[derive(Debug, Error)]
pub(crate) enum ShellResolutionError {
    /// No built-in or configured entry declares the name.
    #[error("shell {name} is neither built in nor configured")]
    Unknown {
        /// The requested name.
        name: ShellName,
    },
    /// The built-in is valid but does not support this host.
    #[error("shell {shell} is not supported on {host:?} hosts")]
    Unsupported {
        /// The requested built-in.
        shell: BuiltInShell,
        /// The host family that refuses it.
        host: HostFamily,
    },
    /// The trusted environment violates the resolution contract.
    #[error("the trusted environment is misconfigured for shell {name}")]
    TrustedEnvironment {
        /// The requested shell name.
        name: ShellName,
        /// The extension fault, naming its index.
        fault: PathExtFault,
    },
    /// The shell is valid but no executable could be resolved.
    #[error("shell {name} is unavailable")]
    Unavailable {
        /// The requested shell name.
        name: ShellName,
        /// Why the executable could not be resolved.
        cause: UnavailableCause,
    },
}

/// Classify why a valid shell has no usable executable.
pub(crate) enum UnavailableCause {
    /// The trusted `PATH` is not set.
    SearchPathUnset,
    /// No `PATH` component is an admissible absolute directory.
    NoAdmissibleDirectory {
        /// Every skipped component, by ascending index.
        skipped: Vec<(EntryIndex, SkipReason)>,
    },
    /// The bare name was not found in any admissible directory.
    NotOnSearchPath {
        /// The searched executable name.
        executable: String,
        /// Every skipped component, by ascending index.
        skipped: Vec<(EntryIndex, SkipReason)>,
        /// The first unusable candidate, when one was seen.
        first_unusable: Option<(EntryIndex, UnusableReason)>,
    },
    /// The trusted Windows PowerShell locator failed.
    SystemLocation {
        /// The locator's domain failure.
        fault: SystemLocationFault,
    },
    /// An absolute executable is absent.
    Missing {
        /// The expected executable.
        executable: Utf8PathBuf,
    },
    /// An absolute executable exists but cannot be executed.
    Unusable {
        /// The expected executable.
        executable: Utf8PathBuf,
        /// Why it cannot be executed.
        reason: UnusableReason,
    },
    /// The name cannot be resolved safely on Windows.
    UnsafeName {
        /// The refused spelling.
        executable: String,
        /// Every skipped `PATH` component, by ascending index.
        skipped: Vec<(EntryIndex, SkipReason)>,
    },
    /// An inspection failed in a way that stops the search.
    Inspection {
        /// The `PATH` component being searched, when the search supplied one.
        ///
        /// The localized diagnostic reports the admitted path's skipped
        /// entries and keeps the I/O error as its source, and the redaction
        /// test renders this field, so it is read on every build.
        entry: Option<EntryIndex>,
        /// Every skipped `PATH` component, by ascending index.
        skipped: Vec<(EntryIndex, SkipReason)>,
        /// The inspection failure.
        source: io::Error,
    },
}

/// Render the locator's failure without echoing the expected path.
impl fmt::Debug for SystemLocationFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemLocationFault")
            .field("expected_present", &self.expected.is_some())
            .field("cause", &self.cause)
            .finish()
    }
}

/// Render a resolution cause without echoing operator or `PATH` text.
impl fmt::Debug for UnavailableCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SearchPathUnset => f.write_str("SearchPathUnset"),
            Self::NoAdmissibleDirectory { skipped } => f
                .debug_struct("NoAdmissibleDirectory")
                .field("skipped", skipped)
                .finish(),
            Self::NotOnSearchPath {
                skipped,
                first_unusable,
                ..
            } => f
                .debug_struct("NotOnSearchPath")
                .field("skipped", skipped)
                .field("first_unusable", first_unusable)
                .finish_non_exhaustive(),
            Self::SystemLocation { fault } => f.debug_tuple("SystemLocation").field(fault).finish(),
            Self::Missing { .. } => f.write_str("Missing"),
            Self::Unusable { reason, .. } => f
                .debug_struct("Unusable")
                .field("reason", reason)
                .finish_non_exhaustive(),
            Self::UnsafeName { skipped, .. } => f
                .debug_struct("UnsafeName")
                .field("skipped", skipped)
                .finish_non_exhaustive(),
            Self::Inspection { entry, skipped, .. } => f
                .debug_struct("Inspection")
                .field("entry", entry)
                .field("skipped", skipped)
                .finish_non_exhaustive(),
        }
    }
}

/// Render a locator cause without echoing the retained I/O error's text.
impl fmt::Debug for SystemLocationCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DirectoryUnusable => f.write_str("DirectoryUnusable"),
            Self::Missing => f.write_str("Missing"),
            Self::NotRegularFile => f.write_str("NotRegularFile"),
            Self::Inspection(error) => f
                .debug_struct("Inspection")
                .field("kind", &error.kind())
                .finish(),
        }
    }
}
