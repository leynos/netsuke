//! Pin admission for both host families on either build host.
//!
//! Each case states the raw value, so a failure names the component that was
//! misclassified rather than an abstract property. The property suites compare
//! the same production walk against an independent oracle over generated
//! sequences.

use super::{AdmittedDirectory, SearchPath, SkipReason, TrustedEnvironment};
use crate::shell_selection::HostFamily;
use rstest::rstest;
use std::ffi::OsString;

/// Admit `raw` for `host`, returning the kept texts and the skipped entries.
fn admit(host: HostFamily, raw: Option<&str>) -> (Vec<String>, Vec<(usize, SkipReason)>) {
    let environment = TrustedEnvironment::new(host, raw.map(OsString::from), None);
    let path = SearchPath::admit(&environment);
    (
        path.kept()
            .iter()
            .map(|directory| directory.as_str().to_owned())
            .collect(),
        path.skipped()
            .iter()
            .map(|(index, reason)| (index.get(), *reason))
            .collect(),
    )
}

/// Admit or skip each component under its host family's rules.
#[rstest]
#[case::unix_keep_single(HostFamily::UnixLike, "/a", &["/a"], &[])]
#[case::unix_keep_two(HostFamily::UnixLike, "/a:/b", &["/a", "/b"], &[])]
#[case::unix_keep_around_empty(HostFamily::UnixLike, "/a::/b", &["/a", "/b"], &[(1, SkipReason::Empty)])]
#[case::unix_keep_duplicate(HostFamily::UnixLike, "/a:/a", &["/a", "/a"], &[])]
#[case::unix_keep_double_slash(HostFamily::UnixLike, "//double", &["//double"], &[])]
#[case::unix_keep_space(HostFamily::UnixLike, "/a b:/c", &["/a b", "/c"], &[])]
#[case::unix_skip_empty(HostFamily::UnixLike, "", &[], &[(0, SkipReason::Empty)])]
#[case::unix_skip_colon(HostFamily::UnixLike, ":", &[], &[(0, SkipReason::Empty), (1, SkipReason::Empty)])]
#[case::unix_skip_relative(HostFamily::UnixLike, "rel", &[], &[(0, SkipReason::NotAbsolute)])]
#[case::unix_skip_relative_then_absolute(HostFamily::UnixLike, "rel:/a", &["/a"], &[(0, SkipReason::NotAbsolute)])]
#[case::unix_skip_dotnet_tools(HostFamily::UnixLike, "~/.dotnet/tools:/a", &["/a"], &[(0, SkipReason::NotAbsolute)])]
#[case::unix_skip_drive_on_unix(HostFamily::UnixLike, "C:\\x:/a", &["/a"], &[(0, SkipReason::NotAbsolute), (1, SkipReason::NotAbsolute)])]
#[case::unix_skip_unc_on_unix(HostFamily::UnixLike, "\\\\server\\share:/a", &["/a"], &[(0, SkipReason::NotAbsolute)])]
#[case::unix_skip_parent_traversal(HostFamily::UnixLike, "nin:/a:bin/../tools", &["/a"], &[(0, SkipReason::NotAbsolute), (2, SkipReason::NotAbsolute)])]
#[case::windows_keep_drives(HostFamily::Windows, "C:\\a;C:\\b", &["C:\\a", "C:\\b"], &[])]
#[case::windows_keep_forward_slash(HostFamily::Windows, "C:/a", &["C:/a"], &[])]
#[case::windows_keep_lower_drive(HostFamily::Windows, "c:\\", &["c:\\"], &[])]
#[case::windows_keep_unc_then_drive(HostFamily::Windows, "\\\\server\\share;C:\\a", &["\\\\server\\share", "C:\\a"], &[])]
#[case::windows_skip_empty(HostFamily::Windows, "", &[], &[(0, SkipReason::Empty)])]
#[case::windows_skip_relative(HostFamily::Windows, "rel;C:\\a", &["C:\\a"], &[(0, SkipReason::NotAbsolute)])]
#[case::windows_skip_drive_relative(HostFamily::Windows, "C:rel;C:\\a", &["C:\\a"], &[(0, SkipReason::NotAbsolute)])]
#[case::windows_skip_rooted(HostFamily::Windows, "\\rooted;C:\\a", &["C:\\a"], &[(0, SkipReason::NotAbsolute)])]
#[case::windows_skip_unix_absolute(HostFamily::Windows, "/unix;C:\\a", &["C:\\a"], &[(0, SkipReason::NotAbsolute)])]
#[case::windows_skip_quoted(HostFamily::Windows, "C:\\a\"b;C:\\c", &["C:\\c"], &[(0, SkipReason::Quoted)])]
#[case::windows_skip_device_pipe(HostFamily::Windows, "\\\\.\\pipe;C:\\a", &["C:\\a"], &[(0, SkipReason::DeviceNamespace)])]
#[case::windows_skip_forward_device(HostFamily::Windows, "//./pipe;C:\\a", &["C:\\a"], &[(0, SkipReason::DeviceNamespace)])]
#[case::windows_skip_verbatim(HostFamily::Windows, "\\\\?\\C:\\a;C:\\b", &["C:\\b"], &[(0, SkipReason::DeviceNamespace)])]
fn components_are_admitted_or_skipped(
    #[case] host: HostFamily,
    #[case] raw: &str,
    #[case] kept: &[&str],
    #[case] skipped: &[(usize, SkipReason)],
) {
    let expected_kept: Vec<String> = kept.iter().map(|text| (*text).to_owned()).collect();
    assert_eq!(
        admit(host, Some(raw)),
        (expected_kept, skipped.to_vec()),
        "{host:?} admission of {raw:?} should match"
    );
}

/// Treat an unset value differently from a present empty one.
#[test]
fn an_unset_value_is_not_an_empty_component() {
    assert_eq!(
        admit(HostFamily::UnixLike, None),
        (Vec::new(), Vec::new()),
        "an unset PATH has no component to classify"
    );
    assert_eq!(
        admit(HostFamily::UnixLike, Some("")),
        (Vec::new(), vec![(0, SkipReason::Empty)]),
        "a present empty PATH is one empty component"
    );
}

/// Reject a component containing NUL at its exact position.
#[test]
fn a_nul_component_is_skipped() {
    assert_eq!(
        admit(HostFamily::UnixLike, Some("/a\0b:/c")),
        (vec!["/c".to_owned()], vec![(0, SkipReason::Nul)]),
        "a NUL component must not become a directory"
    );
}

/// Report a component that is not valid Unicode at its exact position.
#[test]
fn a_non_unicode_component_is_skipped() {
    let raw = non_unicode_value();
    let environment = TrustedEnvironment::new(HostFamily::UnixLike, Some(raw), None);
    let path = SearchPath::admit(&environment);
    let kept: Vec<&str> = path.kept().iter().map(AdmittedDirectory::as_str).collect();
    assert_eq!(kept, vec!["/a", "/b"], "the Unicode components survive");
    let indexes: Vec<usize> = path
        .kept()
        .iter()
        .map(|directory| directory.index().get())
        .collect();
    assert_eq!(
        indexes,
        vec![0, 2],
        "kept directories should keep their original PATH positions"
    );
    assert_eq!(
        path.skipped()
            .iter()
            .map(|(index, reason)| (index.get(), *reason))
            .collect::<Vec<_>>(),
        vec![(1, SkipReason::NotUnicode)],
        "the non-Unicode component must be reported at its own index"
    );
}

/// Build `/a:<invalid>:/b` in the build host's own encoding.
#[cfg(unix)]
fn non_unicode_value() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(b"/a:\xFF:/b".to_vec())
}

/// Build `/a:<lone surrogate>:/b` in the build host's own encoding.
#[cfg(windows)]
fn non_unicode_value() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(&[
        u16::from(b'/'),
        u16::from(b'a'),
        u16::from(b':'),
        0xD800,
        u16::from(b':'),
        u16::from(b'/'),
        u16::from(b'b'),
    ])
}

/// The captured value's debug rendering reports presence only.
#[test]
fn debug_reports_presence_without_the_raw_value() {
    let environment = TrustedEnvironment::new(
        HostFamily::Windows,
        Some(OsString::from("C:\\sentinel-directory")),
        Some(OsString::from(".SENTINEL")),
    );
    let rendered = format!("{environment:?}");
    assert!(
        !rendered.contains("sentinel") && !rendered.contains("SENTINEL"),
        "debug output must not echo a captured value: {rendered}"
    );
    assert!(
        rendered.contains("path_present: true") && rendered.contains("pathext_present: true"),
        "debug output should report presence: {rendered}"
    );
}
