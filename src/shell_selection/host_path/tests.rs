//! Pin the absoluteness rule for both host families on either build host.

use super::HostFamily;
use rstest::rstest;

/// Accept Unix-like paths rooted at `/`.
#[rstest]
#[case::root("/")]
#[case::single("/bin")]
#[case::nested("/usr/bin/dash")]
#[case::repeated("/opt//tools")]
fn unix_like_absolute_spellings_are_absolute(#[case] text: &str) {
    assert!(
        HostFamily::UnixLike.is_absolute_path(text),
        "{text:?} should be absolute on a Unix-like host"
    );
}

/// Reject bare names, relative paths, and Windows spellings on Unix-like hosts.
#[rstest]
#[case::empty("")]
#[case::bare("bash")]
#[case::relative("bin/bash")]
#[case::dotted("./bash")]
#[case::home("~/.dotnet/tools")]
#[case::windows_drive("C:\\tools\\dash")]
#[case::windows_unc("\\\\server\\share")]
fn unix_like_other_spellings_are_relative(#[case] text: &str) {
    assert!(
        !HostFamily::UnixLike.is_absolute_path(text),
        "{text:?} should not be absolute on a Unix-like host"
    );
}

/// Accept drive-rooted and complete UNC spellings on Windows.
#[rstest]
#[case::drive_backslash("C:\\tools\\dash")]
#[case::drive_slash("C:/tools/dash")]
#[case::drive_root("c:\\")]
#[case::program_files("C:\\Program Files\\PowerShell\\7\\pwsh.exe")]
#[case::unc_backslash("\\\\server\\share")]
#[case::unc_slash("//server/share")]
#[case::unc_nested("\\\\server\\share\\dir")]
fn windows_absolute_spellings_are_absolute(#[case] text: &str) {
    assert!(
        HostFamily::Windows.is_absolute_path(text),
        "{text:?} should be absolute on a Windows host"
    );
}

/// Reject drive-relative, unresolved, and Unix-only spellings on Windows.
#[rstest]
#[case::empty("")]
#[case::bare("dash")]
#[case::drive_relative("C:dash")]
#[case::drive_only("C:")]
#[case::rooted_without_drive("\\tools")]
#[case::forward_rooted_without_drive("/tools")]
#[case::double_separator("\\\\")]
#[case::server_only("\\\\server")]
#[case::server_with_separator("\\\\server\\")]
#[case::relative("relative\\dash")]
#[case::mixed_relative("bin/dash")]
#[case::home("~/.dotnet/tools")]
#[case::unix_absolute("/usr/bin/dash")]
fn windows_other_spellings_are_relative(#[case] text: &str) {
    assert!(
        !HostFamily::Windows.is_absolute_path(text),
        "{text:?} should not be absolute on a Windows host"
    );
}
