//! Classify each component of one captured `PATH` value for a host family.
//!
//! The value is split on the family's separator byte before any decoding, so a
//! component that is not valid Unicode can be skipped at its exact index
//! instead of failing the whole value. The standard library's path-splitting helper applies only the
//! build host's rules and silently removes quotes on Windows, so it is not
//! used.

use super::{AdmittedDirectory, EntryIndex, SkipReason, names_windows_namespace};
use crate::shell_selection::HostFamily;
use std::ffi::OsStr;

/// Admit the components of `raw`, reporting every skipped position.
pub(super) fn admit(
    raw: Option<&OsStr>,
    host: HostFamily,
) -> (Vec<AdmittedDirectory>, Vec<(EntryIndex, SkipReason)>) {
    let mut kept = Vec::new();
    let mut skipped = Vec::new();
    let Some(value) = raw else {
        return (kept, skipped);
    };
    for (position, bytes) in split_components(value, host).into_iter().enumerate() {
        let index = EntryIndex::new(position);
        match classify(bytes, index, host) {
            Ok(directory) => kept.push(directory),
            Err(reason) => skipped.push((index, reason)),
        }
    }
    (kept, skipped)
}

/// Split raw `PATH` bytes on the host family's separator byte.
fn split_components(raw: &OsStr, host: HostFamily) -> Vec<&[u8]> {
    let separator = match host {
        HostFamily::UnixLike => b':',
        HostFamily::Windows => b';',
    };
    raw.as_encoded_bytes()
        .split(|byte| *byte == separator)
        .collect()
}

/// Classify one component as an admitted directory or a skip reason.
fn classify(
    bytes: &[u8],
    index: EntryIndex,
    host: HostFamily,
) -> Result<AdmittedDirectory, SkipReason> {
    let Some(component) = std::str::from_utf8(bytes).ok() else {
        return Err(SkipReason::NotUnicode);
    };
    if let Some(reason) = skip_reason(component, host) {
        return Err(reason);
    }
    AdmittedDirectory::admit(index, component, host).ok_or(SkipReason::NotAbsolute)
}

/// Report the first admission rule `component` breaks, in reporting order.
fn skip_reason(component: &str, host: HostFamily) -> Option<SkipReason> {
    if component.contains('\0') {
        Some(SkipReason::Nul)
    } else if component.is_empty() {
        Some(SkipReason::Empty)
    } else if host == HostFamily::Windows && component.contains('"') {
        Some(SkipReason::Quoted)
    } else if host == HostFamily::Windows && names_windows_namespace(component) {
        Some(SkipReason::DeviceNamespace)
    } else if !host.is_absolute_path(component) {
        Some(SkipReason::NotAbsolute)
    } else {
        None
    }
}
