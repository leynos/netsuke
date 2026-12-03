//! Classify trusted-environment faults with bounded, non-echoing detail.
//!
//! A fault names the variable and, where one exists, the zero-based entry
//! index. It never retains the raw value: `PATH` and `PATHEXT` can be large,
//! and a diagnostic that echoed one would be both unbounded and sensitive.

use crate::trusted_shell::search_path::EntryIndex;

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
