//! Parse the strict `PATHEXT` contract into normalized extension suffixes.
//!
//! The contract is fail-closed. An unset value is the fixed default, while a
//! present value must be valid Unicode, NUL-free, and non-empty, and every
//! entry must be non-blank after trimming ASCII spaces and tabs and must match
//! `\.?[A-Za-z0-9]+`. Entries are lower-cased, given one leading dot, and
//! de-duplicated in first-occurrence order. A violation is reported at its
//! zero-based entry index; nothing is skipped and the default never replaces a
//! malformed value.

use crate::trusted_shell::error::PathExtFault;
use crate::trusted_shell::search_path::EntryIndex;
use indexmap::IndexSet;
use std::ffi::OsStr;

#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod tests;

/// The fixed extensions tried when `PATHEXT` is unset, in ADR-019 order.
pub(crate) const DEFAULT_PATHEXT: [&str; 11] = [
    ".com", ".exe", ".bat", ".cmd", ".vbs", ".vbe", ".js", ".jse", ".wsf", ".wsh", ".msc",
];

/// Parse the raw `PATHEXT` value into normalized extension suffixes.
///
/// # Errors
///
/// Returns a [`PathExtFault`] for a whole value that is not Unicode,
/// contains NUL, or is empty, and for the first entry that is blank or
/// malformed after trimming.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "roadmap 11.2.3: parsed only by a bare-name search from EP-M3a"
    )
)]
pub(crate) fn parse_pathext(raw: Option<&OsStr>) -> Result<Vec<String>, PathExtFault> {
    let Some(value) = raw else {
        return Ok(DEFAULT_PATHEXT.into_iter().map(str::to_owned).collect());
    };
    let text = value.to_str().ok_or(PathExtFault::ValueNotUnicode)?;
    if text.contains('\0') {
        return Err(PathExtFault::ValueNul);
    }
    if text.is_empty() {
        return Err(PathExtFault::ValueEmpty);
    }
    let mut extensions: IndexSet<String> = IndexSet::new();
    for (position, entry) in text.split(';').enumerate() {
        let index = EntryIndex::new(position);
        extensions.insert(normalize_entry(entry, index)?);
    }
    Ok(extensions.into_iter().collect())
}

/// Normalize one entry, rejecting a blank or malformed spelling.
fn normalize_entry(entry: &str, index: EntryIndex) -> Result<String, PathExtFault> {
    let trimmed = entry.trim_matches([' ', '\t']);
    if trimmed.is_empty() {
        return Err(PathExtFault::EntryBlank { index });
    }
    let digits = trimmed.strip_prefix('.').unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(PathExtFault::EntryMalformed { index });
    }
    Ok(format!(".{}", digits.to_ascii_lowercase()))
}
