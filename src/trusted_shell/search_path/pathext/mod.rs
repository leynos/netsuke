//! Parse the strict `PATHEXT` contract into normalized extension suffixes.
//!
//! The contract is fail-closed: an unset value is the fixed default, while a
//! present value must be non-empty, valid Unicode, and NUL-free, and each entry
//! must be non-blank and match `\.?[A-Za-z0-9]+`. Entries are trimmed of ASCII
//! spaces and tabs, lower-cased, given a leading dot, and de-duplicated while
//! first-occurrence order is retained.

use crate::trusted_shell::error::PathExtFault;
use crate::trusted_shell::search_path::EntryIndex;
use std::ffi::OsStr;

/// The fixed extensions tried when `PATHEXT` is unset, in ADR-019 order.
pub(crate) const DEFAULT_PATHEXT: [&str; 11] = [
    ".com", ".exe", ".bat", ".cmd", ".vbs", ".vbe", ".js", ".jse", ".wsf", ".wsh", ".msc",
];

/// Parse the raw `PATHEXT` value into normalized extension suffixes.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "roadmap 11.2.3 probe: the resolver parses extensions only \
                  from EP-M3a"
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
    let mut extensions: Vec<String> = Vec::new();
    for (index, entry) in text.split(';').enumerate() {
        let extension = normalize_entry(entry).map_err(|fault| fault.at(EntryIndex::new(index)))?;
        if !extensions.contains(&extension) {
            extensions.push(extension);
        }
    }
    Ok(extensions)
}

/// Normalize one entry, rejecting a blank or malformed spelling.
fn normalize_entry(entry: &str) -> Result<String, EntryFault> {
    let trimmed = entry.trim_matches([' ', '\t']);
    if trimmed.is_empty() {
        return Err(EntryFault::Blank);
    }
    let digits = trimmed.strip_prefix('.').unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(EntryFault::Malformed);
    }
    Ok(format!(".{}", digits.to_ascii_lowercase()))
}

/// Classify one entry fault before it is given its index.
enum EntryFault {
    /// The entry is empty after trimming ASCII spaces and tabs.
    Blank,
    /// The entry does not match the raw extension grammar.
    Malformed,
}

impl EntryFault {
    /// Attach the entry's zero-based index.
    const fn at(self, index: EntryIndex) -> PathExtFault {
        match self {
            Self::Blank => PathExtFault::EntryBlank { index },
            Self::Malformed => PathExtFault::EntryMalformed { index },
        }
    }
}
