//! Search-order, absolute-executable, and exhaustion rows.
//!
//! Each row states the exact candidate paths that may be inspected; the
//! recorder in the parent module returns an inspection error for any other
//! path, so an unexpected inspection fails the row's inspected-sequence
//! assertion.

use super::*;
use crate::trusted_shell::error::UnusableReason;
use crate::trusted_shell::registry::{ExecutableReference, RegistryEntry};
use crate::trusted_shell::search_path::{EntryIndex, SkipReason};
/// One search row that must resolve to a specific executable.
struct SearchRow {
    /// The modelled host family.
    host: HostFamily,
    /// The raw `PATH` value.
    path: Option<&'static str>,
    /// The raw `PATHEXT` value.
    pathext: Option<&'static str>,
    /// The configured definitions.
    configured: Vec<ConfiguredShell>,
    /// The declared inspection outcomes.
    outcomes: Vec<(&'static str, Outcome)>,
    /// The requested shell name.
    name: &'static str,
    /// The executable the row must resolve.
    executable: &'static str,
    /// The fixed arguments the row must keep.
    args: Vec<&'static str>,
    /// The exact inspected sequence.
    seen: Vec<&'static str>,
}

/// Resolve each row to its expected executable and inspected sequence.
#[rstest]
#[case(SearchRow {
    host: HostFamily::UnixLike,
    path: Some("/opt/a:/opt/b"),
    pathext: None,
    configured: vec![configured("dash", "dash", &["-c"])],
    outcomes: vec![
        ("/opt/a/dash", Ok(Inspection::Missing)),
        ("/opt/b/dash", Ok(Inspection::Executable)),
    ],
    name: "dash",
    executable: "/opt/b/dash",
    args: vec!["-c"],
    seen: vec!["/opt/a/dash", "/opt/b/dash"],
})]
#[case(SearchRow {
    host: HostFamily::Windows,
    path: Some("relative"),
    pathext: Some(";"),
    configured: vec![configured("dash", r"C:\tools\dash", &["-c"])],
    outcomes: vec![(r"C:\tools\dash", Ok(Inspection::Executable))],
    name: "dash",
    executable: r"C:\tools\dash",
    args: vec!["-c"],
    seen: vec![r"C:\tools\dash"],
})]
#[case(SearchRow {
    host: HostFamily::Windows,
    path: Some(r"C:\a"),
    pathext: Some(".COM;.EXE"),
    configured: vec![configured("ps7", "pwsh.exe", &["-Command"])],
    outcomes: vec![(r"C:\a\pwsh.exe", Ok(Inspection::Executable))],
    name: "ps7",
    executable: r"C:\a\pwsh.exe",
    args: vec!["-Command"],
    seen: vec![r"C:\a\pwsh.exe"],
})]
fn a_search_resolves_the_expected_executable(#[case] row: SearchRow) {
    let resolver = resolver(row.host, row.path, row.pathext, row.configured);
    let recorder = Recorder::new(&row.outcomes);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse(row.name).expect("valid name"));
    let shell = resolved(resolver.resolve(&selection, &lookups));
    assert_eq!(shell.executable().as_str(), row.executable);
    assert_eq!(
        shell.args().iter().map(String::as_str).collect::<Vec<_>>(),
        row.args
    );
    assert_eq!(recorder.seen(), row.seen);
}

/// Windows PowerShell ignores `PATH` and `PATHEXT`, including a workspace copy.
#[test]
fn windows_powershell_ignores_the_search_path() {
    let resolver = resolver(
        HostFamily::Windows,
        Some(r"C:\repo\bin"),
        Some(";"),
        Vec::new(),
    );
    let recorder = Recorder::new(&[(r"C:\repo\bin\powershell.exe", Ok(Inspection::Executable))]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: fixture_powershell,
    };
    let selection = ShellSelection::Named(ShellName::parse("powershell").expect("valid name"));
    let shell = resolved(resolver.resolve(&selection, &lookups));
    assert_eq!(
        shell.executable().as_str(),
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    );
    assert_eq!(
        recorder.seen().len(),
        0,
        "no file should have been inspected"
    );
}

/// A bare name tries every extension within each directory in order.
#[test]
fn a_windows_bare_name_tries_extensions_per_directory() {
    let resolver = resolver(
        HostFamily::Windows,
        Some(r"C:\a;C:\b"),
        Some(".COM;.EXE"),
        vec![configured("pwsh7", "pwsh", &["-Command"])],
    );
    let recorder = Recorder::new(&[
        (r"C:\a\pwsh.com", Ok(Inspection::Missing)),
        (r"C:\a\pwsh.exe", Ok(Inspection::Executable)),
    ]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("pwsh").expect("valid name"));
    let shell = resolved(resolver.resolve(&selection, &lookups));
    assert_eq!(shell.executable().as_str(), r"C:\a\pwsh.exe");
    assert_eq!(recorder.seen(), [r"C:\a\pwsh.com", r"C:\a\pwsh.exe"]);
}

/// An unsafe Windows bare name disables only itself.
#[test]
fn an_unsafe_name_disables_only_itself() {
    let resolver = resolver(
        HostFamily::Windows,
        Some(r"C:\a"),
        Some(".EXE"),
        vec![configured("dash", "dash:evil", &["-c"])],
    );
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: fixture_powershell,
    };
    assert_eq!(
        resolved(resolver.resolve(&ShellSelection::PlatformDefault, &lookups))
            .executable()
            .as_str(),
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
        "the platform default must be unaffected"
    );
    let selection = ShellSelection::Named(ShellName::parse("dash").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    assert!(
        matches!(
            error,
            ShellResolutionError::Unavailable {
                cause: UnavailableCause::UnsafeName { .. },
                ..
            }
        ),
        "expected an unsafe-name failure, got {error:?}"
    );
}

/// An inspection fault stops the search and names the component.
#[test]
fn an_inspection_fault_stops_the_search() {
    let resolver = resolver(
        HostFamily::UnixLike,
        Some("/mnt/a:/usr/bin"),
        None,
        vec![configured("dash", "bash", &["-c"])],
    );
    let recorder = Recorder::new(&[
        ("/mnt/a/bash", Err(io::ErrorKind::TimedOut)),
        ("/usr/bin/bash", Ok(Inspection::Executable)),
    ]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("bash").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    assert!(
        matches!(
            error,
            ShellResolutionError::Unavailable {
                cause: UnavailableCause::Inspection { entry: Some(_), .. },
                ..
            }
        ),
        "expected an inspection failure, got {error:?}"
    );
    assert_eq!(
        recorder.seen(),
        ["/mnt/a/bash"],
        "the search must stop at the fault"
    );
}

/// An exhausted search reports the skipped entries and the first unusable one.
#[test]
fn an_exhausted_search_reports_skipped_and_unusable_entries() {
    let resolver = resolver(
        HostFamily::UnixLike,
        Some("bin:/opt/a::/opt/b"),
        None,
        vec![configured("dash", "bash", &["-c"])],
    );
    let recorder = Recorder::new(&[
        (
            "/opt/a/bash",
            Ok(Inspection::Unusable(UnusableReason::PermissionDenied)),
        ),
        (
            "/opt/b/bash",
            Ok(Inspection::Unusable(UnusableReason::NotRegularOrExecutable)),
        ),
    ]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("bash").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    match error {
        ShellResolutionError::Unavailable {
            cause:
                UnavailableCause::NotOnSearchPath {
                    skipped,
                    first_unusable,
                    ..
                },
            ..
        } => {
            assert_eq!(
                skipped,
                vec![
                    (EntryIndex::new(0), SkipReason::NotAbsolute),
                    (EntryIndex::new(2), SkipReason::Empty),
                ],
                "the skipped entries should keep their original positions"
            );
            let (index, reason) =
                first_unusable.expect("the unusable candidate should be remembered");
            assert_eq!(index.get(), 1);
            assert_eq!(reason, UnusableReason::PermissionDenied);
        }
        other => panic!("expected a search miss, got {other:?}"),
    }
    assert_eq!(recorder.seen(), ["/opt/a/bash", "/opt/b/bash"]);
}

/// An unset `PATH` is unavailable, and no directory is assumed.
#[test]
fn an_unset_path_is_unavailable() {
    let resolver = resolver(
        HostFamily::Windows,
        None,
        Some(".EXE"),
        vec![configured("dash", "bash", &["-c"])],
    );
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("bash").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    assert!(
        matches!(
            error,
            ShellResolutionError::Unavailable {
                cause: UnavailableCause::SearchPathUnset,
                ..
            }
        ),
        "expected an unset-search-path failure, got {error:?}"
    );
}

/// A registry with no admissible component is unavailable.
#[test]
fn no_admissible_component_is_unavailable() {
    let resolver = resolver(
        HostFamily::UnixLike,
        Some("bin:~/tools"),
        None,
        vec![configured("dash", "bash", &["-c"])],
    );
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("bash").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    match error {
        ShellResolutionError::Unavailable {
            cause: UnavailableCause::NoAdmissibleDirectory { skipped },
            ..
        } => assert_eq!(skipped.len(), 2, "both components should be reported"),
        other => panic!("expected no admissible directory, got {other:?}"),
    }
}

/// A test-only unchecked registry proves a configured entry never shadows a
/// built-in: the built-in lookup wins even when a configured entry claims its
/// name.
#[test]
fn a_configured_entry_never_shadows_a_built_in() {
    let environment = environment(HostFamily::UnixLike, Some("/opt/a"), None);
    let resolver = ShellResolver::from_entries_unchecked(
        environment,
        vec![
            RegistryEntry {
                name: ShellName::parse("sh").expect("valid name"),
                executable: ExecutableReference::Bare("dash".to_owned()),
                args: vec!["-c".to_owned()],
            },
            RegistryEntry {
                name: ShellName::parse("bash").expect("valid name"),
                executable: ExecutableReference::Bare("bash".to_owned()),
                args: vec!["-c".to_owned()],
            },
        ],
    );
    let recorder = Recorder::new(&[("/bin/sh", Ok(Inspection::Executable))]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("sh").expect("valid name"));
    let shell = resolved(resolver.resolve(&selection, &lookups));
    assert_eq!(
        shell.executable().as_str(),
        "/bin/sh",
        "the built-in lookup must win over a configured entry"
    );
    assert_eq!(
        recorder.seen(),
        ["/bin/sh"],
        "the configured entry's search path must not be used"
    );
}
