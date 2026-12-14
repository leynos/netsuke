//! INV-JOIN: a joined candidate preserves its directory and final component.
//!
//! The table pins `/`, drive roots, forward-slash drives, UNC roots, and
//! trailing separators; the properties generalise over generated components.
//! A join that always inserts a separator fails the `/` row, and dropping the
//! directory fails every row.

use super::{AdmittedDirectory, EntryIndex, join_candidate};
use crate::shell_selection::HostFamily;
use proptest::prelude::*;

/// Assert the join contract for one directory, reference, and suffix.
fn assert_join(directory_text: &str, reference: &str, suffix: &str, host: HostFamily) {
    let Some(directory) = AdmittedDirectory::admit(EntryIndex::new(0), directory_text, host) else {
        panic!("the fixture directory should be admissible: {directory_text:?}");
    };
    let joined = join_candidate(&directory, reference, suffix, host);
    let text = joined.as_str();
    assert!(
        host.is_absolute_path(text),
        "{text:?} should be absolute for {host:?}"
    );
    let trimmed = match host {
        HostFamily::UnixLike => directory_text.strip_suffix('/').unwrap_or(directory_text),
        HostFamily::Windows => directory_text
            .strip_suffix(['/', '\\'])
            .unwrap_or(directory_text),
    };
    assert!(
        text.starts_with(trimmed),
        "{text:?} should preserve the directory {trimmed:?}"
    );
    let Some(rest) = text.strip_prefix(trimmed) else {
        panic!("{text:?} should start with the directory {trimmed:?}");
    };
    let mut characters = rest.chars();
    let Some(separator) = characters.next() else {
        panic!("{text:?} should separate the directory from its candidate");
    };
    let separated = match host {
        HostFamily::UnixLike => separator == '/',
        HostFamily::Windows => matches!(separator, '/' | '\\'),
    };
    assert!(
        separated,
        "{text:?} should use a {host:?} separator, got {separator:?}"
    );
    let wanted = format!("{reference}{suffix}");
    assert_eq!(
        characters.as_str(),
        wanted,
        "{text:?} should end in exactly the reference and suffix"
    );
}

/// Join each root, drive, UNC, and trailing-separator row.
#[test]
fn the_join_table_covers_both_families() {
    let unix = ["/", "/a", "/a/", "/a/b", "//double", "/with space"];
    for directory in unix {
        assert_join(directory, "tool", "", HostFamily::UnixLike);
        assert_join(directory, "tool", ".exe", HostFamily::UnixLike);
    }
    let windows = [
        r"C:\",
        r"C:\a",
        r"C:\a\",
        "C:/a",
        "C:/a/",
        r"\\server\share",
        r"\\server\share\",
        r"\\server\share\dir",
    ];
    for directory in windows {
        assert_join(directory, "tool", "", HostFamily::Windows);
        assert_join(directory, "tool", ".exe", HostFamily::Windows);
    }
}

proptest! {
    /// A generated Unix-like join keeps the directory and final component.
    #[test]
    fn unix_joins_preserve_the_directory(
        directory in "/[a-z0-9]{1,8}(/[a-z0-9]{1,8}){0,3}/?",
        reference in "[a-z][a-z0-9]{0,10}",
        extension in proptest::option::of(r"\.[a-z0-9]{1,4}"),
    ) {
        assert_join(
            &directory,
            &reference,
            extension.as_deref().unwrap_or(""),
            HostFamily::UnixLike,
        );
    }

    /// A generated Windows join keeps the directory and final component.
    #[test]
    fn windows_joins_preserve_the_directory(
        directory in r"[A-Z]:[\\/][a-z0-9]{1,6}([\\/][a-z0-9]{1,6}){0,3}[\\/]?",
        reference in "[a-z][a-z0-9]{0,10}",
        extension in proptest::option::of(r"\.[a-z0-9]{1,4}"),
    ) {
        assert_join(
            &directory,
            &reference,
            extension.as_deref().unwrap_or(""),
            HostFamily::Windows,
        );
    }
}
