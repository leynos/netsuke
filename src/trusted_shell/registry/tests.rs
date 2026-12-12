//! Pin executable-reference parsing for both host families.

use super::{ExecutableReference, ShellFault};
use crate::shell_selection::HostFamily;
use rstest::rstest;

/// One expected parse result, reduced to its class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    /// An absolute path, inspected exactly as spelled.
    Absolute,
    /// A bare name, searched in the trusted directories.
    Bare,
    /// A rejected spelling.
    Rejected,
}

/// Classify one parse result.
fn class_of(text: &str, host: HostFamily) -> Class {
    match ExecutableReference::parse(text, host) {
        Ok(ExecutableReference::Absolute(_)) => Class::Absolute,
        Ok(ExecutableReference::Bare(_)) => Class::Bare,
        Err(ShellFault::Spelling) => Class::Rejected,
        Err(other) => panic!("unexpected fault {other:?} for {text:?}"),
    }
}

/// Accept Unix-like bare names and rooted paths; reject everything else.
#[rstest]
#[case::bare("dash", Class::Bare)]
#[case::rooted("/bin/dash", Class::Absolute)]
#[case::rooted_space("/opt/my tools/dash", Class::Absolute)]
#[case::empty("", Class::Rejected)]
#[case::nul("da\0sh", Class::Rejected)]
#[case::dot(".", Class::Rejected)]
#[case::dotdot("..", Class::Rejected)]
#[case::relative("bin/dash", Class::Rejected)]
#[case::backslash("bin\\dash", Class::Rejected)]
#[case::windows_drive("C:\\tools\\dash", Class::Rejected)]
fn unix_like_spellings_are_classified(#[case] text: &str, #[case] expected: Class) {
    assert_eq!(
        class_of(text, HostFamily::UnixLike),
        expected,
        "{text:?} should classify as {expected:?} on a Unix-like host"
    );
}

/// Accept Windows bare names, drive-rooted paths, and UNC shares.
#[rstest]
#[case::bare("pwsh.exe", Class::Bare)]
#[case::bare_with_dots("python3.12", Class::Bare)]
#[case::drive_backslash("C:\\tools\\pwsh.exe", Class::Absolute)]
#[case::drive_slash("C:/tools/pwsh.exe", Class::Absolute)]
#[case::unc("\\\\server\\share\\pwsh.exe", Class::Absolute)]
#[case::empty("", Class::Rejected)]
#[case::nul("pw\0sh", Class::Rejected)]
#[case::dot(".", Class::Rejected)]
#[case::dotdot("..", Class::Rejected)]
#[case::drive_relative("C:pwsh.exe", Class::Rejected)]
#[case::rooted_without_drive("\\tools\\pwsh.exe", Class::Rejected)]
#[case::unix_rooted("/usr/bin/pwsh", Class::Rejected)]
#[case::relative("tools\\pwsh.exe", Class::Rejected)]
#[case::drive_only("C:", Class::Rejected)]
fn windows_spellings_are_classified(#[case] text: &str, #[case] expected: Class) {
    assert_eq!(
        class_of(text, HostFamily::Windows),
        expected,
        "{text:?} should classify as {expected:?} on a Windows host"
    );
}

/// Keep the accepted spelling exactly as configured.
#[test]
fn the_accepted_spelling_is_preserved() {
    assert_eq!(
        ExecutableReference::parse("/opt/my tools/dash", HostFamily::UnixLike),
        Ok(ExecutableReference::Absolute(
            "/opt/my tools/dash".to_owned()
        )),
        "the reference should keep the configured text"
    );
    assert_eq!(
        ExecutableReference::parse("pwsh.exe", HostFamily::Windows),
        Ok(ExecutableReference::Bare("pwsh.exe".to_owned())),
        "the reference should keep the configured text"
    );
}
