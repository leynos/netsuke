//! Probe that typed behaviour scenarios run inside the library test target.
//!
//! Roadmap 11.2.3's subject is crate-private, so an integration test cannot
//! reach it. This module proves that `#[scenario]` and typed steps compile and
//! run in the library's unit-test target, with
//! `strict-compile-time-validation` turning an unmatched step into a
//! `compile_error!`.

use crate::shell_selection::HostFamily;
use crate::trusted_shell::environment;
use crate::trusted_shell::search_path::{SearchPath, TrustedEnvironment};
use mockable::MockEnv;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};
use std::ffi::OsString;

/// State the steps in one scenario share.
#[derive(Default)]
struct ProbeWorld {
    /// Model host family the capture is interpreted against.
    host: Option<HostFamily>,
    /// Raw `PATH` value the steps installed.
    path: Option<OsString>,
    /// Raw `PATHEXT` value the steps installed.
    pathext: Option<OsString>,
    /// Snapshot the `When` step captured.
    captured: Option<TrustedEnvironment>,
}

/// Provide the scenario world.
#[fixture]
fn world() -> ProbeWorld {
    ProbeWorld::default()
}

/// Select the Unix-like model host and its `PATH`.
#[given("a Unix-like probe host whose PATH is {path}")]
fn unix_host(world: &mut ProbeWorld, path: String) {
    world.host = Some(HostFamily::UnixLike);
    world.path = Some(path.into());
}

/// Select the Windows model host, its `PATH`, and its `PATHEXT`.
#[given("a Windows probe host whose PATH is {path} and PATHEXT is {pathext}")]
fn windows_host(world: &mut ProbeWorld, path: String, pathext: String) {
    world.host = Some(HostFamily::Windows);
    world.path = Some(path.into());
    world.pathext = Some(pathext.into());
}

/// Capture the environment with a strict mock provider.
#[when("the trusted environment is captured")]
fn capture_environment(world: &mut ProbeWorld) {
    let Some(host) = world.host else {
        panic!("a Given step must select the host before the When step");
    };
    let path = world.path.clone();
    let pathext = world.pathext.clone();
    let mut env = MockEnv::new();
    env.expect_os_string()
        .withf(|key| key == "PATH")
        .once()
        .return_once(move |_| path);
    if host == HostFamily::Windows {
        env.expect_os_string()
            .withf(|key| key == "PATHEXT")
            .once()
            .return_once(move |_| pathext);
    }
    world.captured = Some(environment::capture(host, &env));
}

/// Assert both raw values were captured.
#[then("the captured environment reports PATH and PATHEXT present")]
fn both_present(world: &ProbeWorld) {
    let Some(captured) = world.captured.as_ref() else {
        panic!("the When step must run before the Then step");
    };
    assert!(
        captured.raw_path().is_some(),
        "PATH should have been captured"
    );
    assert!(
        captured.raw_pathext().is_some(),
        "PATHEXT should have been captured on a Windows host"
    );
}

/// Assert only `PATH` was captured.
#[then("the captured environment reports PATH present and PATHEXT absent")]
fn only_path_present(world: &ProbeWorld) {
    let Some(captured) = world.captured.as_ref() else {
        panic!("the When step must run before the Then step");
    };
    assert!(
        captured.raw_path().is_some(),
        "PATH should have been captured"
    );
    assert!(
        captured.raw_pathext().is_none(),
        "PATHEXT must not be read for a Unix-like host"
    );
}

/// Run the scenario, exercising `#[scenario]` inside the library target.
#[scenario(
    path = "src/trusted_shell/tests/trusted_shell.feature",
    name = "A Windows capture reads PATH and PATHEXT"
)]
fn windows_capture_reads_both(world: ProbeWorld) {
    assert_eq!(
        world.host,
        Some(HostFamily::Windows),
        "the scenario's Given step should have selected the Windows host"
    );
}

/// Run the Unix-like scenario.
#[scenario(
    path = "src/trusted_shell/tests/trusted_shell.feature",
    name = "A Unix-like capture reads only PATH"
)]
fn unix_capture_reads_only_path(world: ProbeWorld) {
    assert_eq!(
        world.host,
        Some(HostFamily::UnixLike),
        "the scenario's Given step should have selected the Unix-like host"
    );
}

/// Admit a Unix-like `PATH` and record the skipped components in order.
#[test]
fn admission_records_skipped_components() {
    let environment = TrustedEnvironment::new(
        HostFamily::UnixLike,
        Some(OsString::from("bin:/opt/a::/opt/b")),
        None,
    );
    let path = SearchPath::admit(&environment);
    assert_eq!(
        path.kept().to_vec(),
        vec![
            crate::trusted_shell::search_path::AdmittedDirectory::admit(
                "/opt/a",
                HostFamily::UnixLike
            )
            .expect("an absolute component is admissible"),
            crate::trusted_shell::search_path::AdmittedDirectory::admit(
                "/opt/b",
                HostFamily::UnixLike
            )
            .expect("an absolute component is admissible"),
        ],
        "only the absolute components should be admitted"
    );
    assert_eq!(
        path.skipped().to_vec(),
        vec![
            (
                crate::trusted_shell::search_path::EntryIndex::new(0),
                crate::trusted_shell::search_path::SkipReason::NotAbsolute
            ),
            (
                crate::trusted_shell::search_path::EntryIndex::new(2),
                crate::trusted_shell::search_path::SkipReason::Empty
            ),
        ],
        "the relative and empty components should be reported"
    );
    assert_eq!(
        path.skipped()
            .iter()
            .map(|(index, _)| index.get())
            .collect::<Vec<_>>(),
        vec![0, 2],
        "the skipped indexes should be zero-based positions in the original value"
    );
}

/// Parse a well-formed `PATHEXT` value into normalized, ordered suffixes.
#[test]
fn pathext_normalizes_and_deduplicates() {
    use crate::trusted_shell::error::PathExtFault;
    use crate::trusted_shell::search_path::EntryIndex;
    use crate::trusted_shell::search_path::pathext::parse_pathext;
    use std::ffi::OsStr;

    assert_eq!(
        parse_pathext(Some(OsStr::new(" .EXE ;.com;.exe"))),
        Ok(vec![".exe".to_owned(), ".com".to_owned()]),
        "spacing, case, and repeated entries should normalize in first order"
    );
    assert_eq!(
        parse_pathext(Some(OsStr::new(".EXE;"))),
        Err(PathExtFault::EntryBlank {
            index: EntryIndex::new(1),
        }),
        "a trailing separator names an empty entry, which is rejected rather than skipped"
    );
}
