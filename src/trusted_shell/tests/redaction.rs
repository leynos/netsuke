//! INV-BOUND: admission and error `Debug` output hides trusted `PATH` text.
//!
//! The sentinel is a directory text no rendering may echo. `ResolvedShell` is
//! exempt because its path is the result.

use crate::shell_selection::{HostFamily, ShellName};
use crate::trusted_shell::error::{
    MisconfiguredShell, PathExtFault, ShellResolutionError, SystemLocationCause,
    SystemLocationFault, UnavailableCause, UnusableReason,
};
use crate::trusted_shell::registry::ShellFault;
use crate::trusted_shell::search_path::{EntryIndex, SearchPath, SkipReason, TrustedEnvironment};
use camino::Utf8PathBuf;
use std::ffi::OsString;
use std::io;

/// A directory text that no admission or error rendering may echo.
const SENTINEL: &str = "netsuke-sentinel-9f3a";

/// Parse the fixture shell name.
fn name() -> ShellName {
    ShellName::parse("dash").expect("the fixture name is valid")
}

/// Admission and environment debug output reports positions, not text.
#[test]
fn admission_debug_hides_path_text() {
    let environment = TrustedEnvironment::new(
        HostFamily::UnixLike,
        Some(OsString::from(format!("/{SENTINEL}:/opt/{SENTINEL}"))),
        Some(OsString::from(format!(".{SENTINEL}"))),
    );
    let path = SearchPath::admit(&environment);
    assert!(
        path.kept().len() == 2,
        "the fixture should keep both sentinel directories"
    );
    let mut renderings = vec![format!("{environment:?}"), format!("{path:?}")];
    renderings.extend(path.kept().iter().map(|directory| format!("{directory:?}")));
    for rendered in renderings {
        assert!(
            !rendered.contains(SENTINEL),
            "admission debug output must not echo a PATH value: {rendered}"
        );
    }
}

/// Every path-bearing failure hides its operator text in `Debug`.
#[test]
fn failure_debug_hides_path_text() {
    let executable = Utf8PathBuf::from(format!("/{SENTINEL}/dash"));
    for error in path_bearing_failures(&executable) {
        let rendered = format!("{error:?}");
        assert!(
            !rendered.contains(SENTINEL),
            "a failure's debug output must not echo operator text: {rendered}"
        );
    }
    let bearing = io::Error::other(format!("cannot inspect /{SENTINEL}/dash"));
    let locator = ShellResolutionError::Unavailable {
        name: name(),
        cause: UnavailableCause::SystemLocation {
            fault: SystemLocationFault {
                expected: Some(Utf8PathBuf::from(format!("/{SENTINEL}/powershell"))),
                cause: SystemLocationCause::Inspection(bearing),
            },
        },
    };
    assert!(
        !format!("{locator:?}").contains(SENTINEL),
        "a locator inspection error's debug output must not echo its text"
    );
    let diagnostic = crate::trusted_shell::diagnostic::ShellDiagnostic::from_resolution(
        locator,
        HostFamily::UnixLike,
    );
    assert!(
        !format!("{diagnostic:?}").contains(SENTINEL),
        "a diagnostic's debug output must not echo its retained source"
    );
    let misconfigured = MisconfiguredShell {
        index: 0,
        name: name(),
        fault: ShellFault::Reserved,
    };
    assert!(
        !format!("{misconfigured:?}").contains(SENTINEL),
        "a configuration failure's debug output must not echo operator text"
    );
}

/// Build each failure that retains operator or `PATH` text.
fn path_bearing_failures(executable: &Utf8PathBuf) -> Vec<ShellResolutionError> {
    vec![
        ShellResolutionError::Unavailable {
            name: name(),
            cause: UnavailableCause::Missing {
                executable: executable.clone(),
            },
        },
        ShellResolutionError::Unavailable {
            name: name(),
            cause: UnavailableCause::Unusable {
                executable: executable.clone(),
                reason: UnusableReason::NotRegularOrExecutable,
            },
        },
        ShellResolutionError::Unavailable {
            name: name(),
            cause: UnavailableCause::UnsafeName {
                executable: format!("/{SENTINEL}/tool"),
                skipped: vec![(EntryIndex::new(0), SkipReason::NotAbsolute)],
            },
        },
        ShellResolutionError::Unavailable {
            name: name(),
            cause: UnavailableCause::NotOnSearchPath {
                executable: format!("dash-{SENTINEL}"),
                skipped: vec![(EntryIndex::new(0), SkipReason::Empty)],
                first_unusable: Some((EntryIndex::new(1), UnusableReason::PermissionDenied)),
            },
        },
        ShellResolutionError::Unavailable {
            name: name(),
            cause: UnavailableCause::SystemLocation {
                fault: SystemLocationFault {
                    expected: Some(executable.clone()),
                    cause: SystemLocationCause::Missing,
                },
            },
        },
        ShellResolutionError::Unavailable {
            name: name(),
            cause: UnavailableCause::Inspection {
                entry: None,
                skipped: Vec::new(),
                source: io::Error::other("inspection failed"),
            },
        },
        ShellResolutionError::TrustedEnvironment {
            name: name(),
            fault: PathExtFault::EntryMalformed {
                index: EntryIndex::new(0),
            },
        },
        ShellResolutionError::Unknown { name: name() },
        ShellResolutionError::Unsupported {
            shell: crate::shell_selection::BuiltInShell::PowerShell,
            host: HostFamily::UnixLike,
        },
    ]
}
