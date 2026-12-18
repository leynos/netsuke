//! Host path-spelling rules shared by shell selection and trusted resolution.
//!
//! The rule decides whether a spelling is absolute for a given host family. It
//! is a pure text predicate, so both families' rules run on either build host,
//! and it shares no state with the types that retain an accepted spelling.
//!
//! Re-use policy: shell selection and shell configuration only. Candidate
//! joining for executable search is a different concern and stays private to
//! the trusted resolver's search path.

use super::HostFamily;

impl HostFamily {
    /// Report whether `text` is an absolute path on this host family.
    ///
    /// A Unix-like absolute path begins with `/`. A Windows absolute path names
    /// a drive and its root, or a complete UNC share; a drive-relative path, a
    /// rooted path with no drive, and an incomplete UNC prefix are not
    /// absolute. Both separators are significant on Windows.
    ///
    /// # Examples
    ///
    /// ```text
    /// HostFamily::UnixLike: "/bin/sh" -> true,   "bin/sh" -> false
    /// HostFamily::Windows:  "C:\\tools\\dash" -> true, "C:dash" -> false
    /// ```
    #[must_use]
    pub(crate) fn is_absolute_path(self, text: &str) -> bool {
        match self {
            Self::UnixLike => text.starts_with('/'),
            Self::Windows => has_drive_absolute(text) || is_unc_share(text),
        }
    }
}

/// Report whether `text` begins with an ASCII drive letter, a colon, and a root.
fn has_drive_absolute(text: &str) -> bool {
    let mut characters = text.chars();
    matches!(
        (characters.next(), characters.next(), characters.next()),
        (Some(drive), Some(':'), Some(separator))
            if drive.is_ascii_alphabetic() && is_windows_separator(separator)
    )
}

/// Report whether `text` names a complete UNC share.
///
/// Two leading separators alone are not a share: `\\`, `//`, `\\server`, and
/// `\\server\` each name something unresolved. A share needs a server and a
/// share name, which is what the two components after the separators supply.
fn is_unc_share(text: &str) -> bool {
    text.strip_prefix(['/', '\\'])
        .and_then(|rest| rest.strip_prefix(['/', '\\']))
        .is_some_and(names_server_and_share)
}

/// Report whether `remainder` starts with two non-empty path components.
fn names_server_and_share(remainder: &str) -> bool {
    let mut components = remainder.split(['/', '\\']);
    components.next().is_some_and(|server| !server.is_empty())
        && components.next().is_some_and(|share| !share.is_empty())
}

/// Report whether `character` separates Windows path components.
const fn is_windows_separator(character: char) -> bool {
    matches!(character, '/' | '\\')
}

#[cfg(test)]
mod tests;
