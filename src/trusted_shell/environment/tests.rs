//! Pin capture's exact ambient reads with a strict mock provider.
//!
//! `MockEnv` panics on an unexpected call, so a capture that reads a third
//! variable or reads twice fails here rather than silently widening the
//! trusted boundary.

use super::capture;
use crate::shell_selection::HostFamily;
use mockable::MockEnv;
use std::ffi::OsString;

/// Build a provider that expects exactly `PATH` with `path`.
fn path_only(path: Option<OsString>) -> MockEnv {
    let mut env = MockEnv::new();
    env.expect_os_string()
        .withf(|key| key == "PATH")
        .once()
        .return_once(move |_| path);
    env
}

/// A Unix-like capture reads `PATH` and nothing else.
#[test]
fn unix_like_capture_reads_only_path() {
    let env = path_only(Some(OsString::from("/opt/tools")));
    let environment = capture(HostFamily::UnixLike, &env);
    assert!(
        environment.raw_path().is_some(),
        "PATH should have been captured"
    );
    assert!(
        environment.raw_pathext().is_none(),
        "PATHEXT must not be read for a Unix-like host"
    );
}

/// A Windows capture reads `PATH` and then `PATHEXT`, once each.
#[test]
fn windows_capture_reads_path_and_pathext() {
    let mut env = MockEnv::new();
    env.expect_os_string()
        .withf(|key| key == "PATH")
        .once()
        .return_once(|_| Some(OsString::from(r"C:\tools")));
    env.expect_os_string()
        .withf(|key| key == "PATHEXT")
        .once()
        .return_once(|_| Some(OsString::from(".EXE")));
    let environment = capture(HostFamily::Windows, &env);
    assert!(
        environment.raw_path().is_some(),
        "PATH should have been captured"
    );
    assert!(
        environment.raw_pathext().is_some(),
        "PATHEXT should have been captured on a Windows host"
    );
}
