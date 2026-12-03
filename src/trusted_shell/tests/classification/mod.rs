//! Classify every selection kind against finite host, environment, and
//! inspection states.
//!
//! Each row states the exact candidate paths that may be inspected. An
//! inspection of any other path panics, so a wrong precedence either changes
//! the asserted class or fails the test outright. The inspection records what
//! it saw, so a test asserts the exact inspected sequence, not only the final
//! value.

mod search;

use crate::shell_selection::{HostFamily, ShellName, ShellSelection};
use crate::trusted_shell::error::{
    Inspection, MisconfiguredShell, ShellResolutionError, SystemLocationCause, SystemLocationFault,
    UnavailableCause,
};
use crate::trusted_shell::registry::{ConfiguredShell, ShellFault};
use crate::trusted_shell::resolved::{ResolvedSelection, ResolvedShell};
use crate::trusted_shell::resolver::{HostLookups, ShellResolver};
use crate::trusted_shell::search_path::TrustedEnvironment;
use camino::{Utf8Path, Utf8PathBuf};
use rstest::rstest;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::rc::Rc;

/// One candidate outcome the inspection may report.
type Outcome = Result<Inspection, io::ErrorKind>;

/// Inspect only the listed paths, remembering every path it saw.
struct Recorder {
    outcomes: BTreeMap<String, Outcome>,
    seen: Rc<RefCell<Vec<String>>>,
}

impl Recorder {
    /// Build a recorder that panics on any path it was not given.
    fn new(outcomes: &[(&str, Outcome)]) -> Self {
        Self {
            outcomes: outcomes
                .iter()
                .map(|(path, outcome)| ((*path).to_owned(), *outcome))
                .collect(),
            seen: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// Borrow the inspection closure.
    fn inspect(&self) -> impl Fn(&Utf8Path) -> io::Result<Inspection> + '_ {
        move |path| {
            let text = path.as_str().to_owned();
            self.seen.borrow_mut().push(text.clone());
            match self.outcomes.get(&text) {
                Some(Ok(inspection)) => Ok(*inspection),
                Some(Err(kind)) => Err(io::Error::from(*kind)),
                None => Err(io::Error::other(format!("unexpected inspection of {text}"))),
            }
        }
    }

    /// Return the inspected paths in order.
    fn seen(&self) -> Vec<String> {
        self.seen.borrow().clone()
    }
}

/// Build a trusted environment from optional raw values.
fn environment(host: HostFamily, path: Option<&str>, pathext: Option<&str>) -> TrustedEnvironment {
    TrustedEnvironment::new(host, path.map(OsString::from), pathext.map(OsString::from))
}

/// Build one configured definition.
fn configured(name: &str, executable: &str, args: &[&str]) -> ConfiguredShell {
    ConfiguredShell {
        name: ShellName::parse(name).expect("the test name is valid"),
        executable: executable.to_owned(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
    }
}

/// Build a resolver, expecting the registry to be accepted.
fn resolver(
    host: HostFamily,
    path: Option<&str>,
    pathext: Option<&str>,
    configured_shells: Vec<ConfiguredShell>,
) -> ShellResolver {
    ShellResolver::new(environment(host, path, pathext), configured_shells)
        .expect("the fixture registry is admissible")
}

/// A locator whose call would be a scenario mistake.
///
/// A selection that reaches it resolves as an unavailable system location,
/// which fails the scenario's intended class; the helper must not panic,
/// because a panic in a `Result`-returning function is itself a lint finding.
fn unused_locator() -> Result<Utf8PathBuf, SystemLocationFault> {
    Err(SystemLocationFault {
        expected: None,
        cause: SystemLocationCause::DirectoryUnusable,
    })
}

/// A locator that returns the fixture Windows PowerShell path.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the fixture must match the locator closure's fallible signature"
)]
fn fixture_powershell() -> Result<Utf8PathBuf, SystemLocationFault> {
    Ok(Utf8PathBuf::from(
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
    ))
}

/// Borrow the resolved shell, or panic with the failure.
fn resolved(outcome: Result<ResolvedSelection, ShellResolutionError>) -> ResolvedShell {
    match outcome {
        Ok(ResolvedSelection::Shell(shell)) => shell,
        Ok(ResolvedSelection::Direct) => panic!("expected a shell, got direct execution"),
        Err(error) => panic!("expected a resolved shell, got {error:?}"),
    }
}

/// Return the failure, or panic with the value.
fn failure(outcome: Result<ResolvedSelection, ShellResolutionError>) -> ShellResolutionError {
    match outcome {
        Ok(value) => panic!("expected a failure, got {value:?}"),
        Err(error) => error,
    }
}

/// Every locator cause is constructible and renders in a fault.
#[test]
fn every_system_location_cause_is_representable() {
    use crate::trusted_shell::error::SystemLocationCause;

    let causes = [
        SystemLocationCause::DirectoryUnusable,
        SystemLocationCause::Missing,
        SystemLocationCause::NotRegularFile,
        SystemLocationCause::Inspection(io::Error::other("fixture")),
    ];
    for cause in causes {
        let fault = SystemLocationFault {
            expected: None,
            cause,
        };
        if let SystemLocationCause::Inspection(source) = &fault.cause {
            assert!(
                !source.to_string().is_empty(),
                "an inspection cause should retain its error"
            );
        }
        assert!(
            !format!("{fault:?}").is_empty(),
            "every cause should render in a fault"
        );
    }
}

/// Construction rejects a definition spelled for the other host family.
#[test]
fn a_definition_for_the_other_host_is_misconfigured() {
    let result = ShellResolver::new(
        environment(HostFamily::Windows, Some(r"C:\a"), Some(".EXE")),
        vec![configured("dash", "/usr/bin/dash", &["-c"])],
    );
    assert!(
        matches!(
            result,
            Err(MisconfiguredShell {
                fault: ShellFault::Spelling,
                index: 0,
                ..
            })
        ),
        "expected a spelling fault at index 0"
    );
}

/// Direct execution returns before any environment step.
#[rstest]
#[case::unix_like(HostFamily::UnixLike, None, None)]
#[case::windows(HostFamily::Windows, Some("relative"), Some(";"))]
fn direct_never_reads_the_environment(
    #[case] host: HostFamily,
    #[case] path: Option<&str>,
    #[case] pathext: Option<&str>,
) {
    let resolver = resolver(host, path, pathext, Vec::new());
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    assert!(
        matches!(
            resolver.resolve(&ShellSelection::Direct, &lookups),
            Ok(ResolvedSelection::Direct)
        ),
        "direct selection must not resolve anything"
    );
    assert!(
        recorder.seen().is_empty(),
        "direct selection must not inspect anything, saw {:?}",
        recorder.seen()
    );
}

/// A Unix-like platform default is the fixed `/bin/sh`.
#[test]
fn the_unix_like_platform_default_is_bin_sh() {
    let resolver = resolver(
        HostFamily::UnixLike,
        Some("relative"),
        Some(";"),
        Vec::new(),
    );
    let recorder = Recorder::new(&[("/bin/sh", Ok(Inspection::Executable))]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let shell = resolved(resolver.resolve(&ShellSelection::PlatformDefault, &lookups));
    assert_eq!(shell.name(), "sh");
    assert_eq!(shell.executable().as_str(), "/bin/sh");
    assert_eq!(
        shell.args().iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["-c"]
    );
    assert_eq!(recorder.seen(), ["/bin/sh"]);
}

/// The Windows platform default binds the trusted PowerShell location.
#[test]
fn the_windows_platform_default_is_the_trusted_powershell() {
    let resolver = resolver(HostFamily::Windows, Some("relative"), Some(";"), Vec::new());
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: fixture_powershell,
    };
    let shell = resolved(resolver.resolve(&ShellSelection::PlatformDefault, &lookups));
    assert_eq!(shell.name(), "powershell");
    assert_eq!(
        shell.executable().as_str(),
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    );
    assert_eq!(
        shell.args().iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]
    );
    assert!(
        recorder.seen().is_empty(),
        "the trusted locator must not search"
    );
}

/// A locator failure is an unavailable system location.
#[test]
fn a_locator_failure_is_an_unavailable_system_location() {
    let resolver = resolver(HostFamily::Windows, Some("relative"), Some(";"), Vec::new());
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: || {
            Err(SystemLocationFault {
                expected: Some(Utf8PathBuf::from(r"C:\missing\powershell.exe")),
                cause: SystemLocationCause::Missing,
            })
        },
    };
    let error = failure(resolver.resolve(&ShellSelection::PlatformDefault, &lookups));
    match error {
        ShellResolutionError::Unavailable {
            cause: UnavailableCause::SystemLocation { fault },
            ..
        } => {
            assert!(
                fault.expected.is_some(),
                "the fault should name the expected location"
            );
            assert!(
                matches!(fault.cause, SystemLocationCause::Missing),
                "the fault should carry the locator's cause"
            );
        }
        other => panic!("expected a system-location failure, got {other:?}"),
    }
}

/// An unsupported built-in fails before the environment is read.
#[test]
fn an_unsupported_built_in_precedes_the_environment() {
    let resolver = resolver(HostFamily::Windows, Some("relative"), Some(";"), Vec::new());
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("sh").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    assert!(
        matches!(error, ShellResolutionError::Unsupported { .. }),
        "expected an unsupported failure, got {error:?}"
    );
}

/// A Windows-only built-in is unsupported on a Unix-like host.
#[test]
fn windows_powershell_is_unsupported_on_unix_like_hosts() {
    let resolver = resolver(HostFamily::UnixLike, None, None, Vec::new());
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("powershell").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    assert!(
        matches!(error, ShellResolutionError::Unsupported { .. }),
        "expected an unsupported failure, got {error:?}"
    );
    assert_eq!(
        recorder.seen().len(),
        0,
        "no file should have been inspected"
    );
}

/// An unknown name fails before the environment is read.
#[test]
fn an_unknown_name_precedes_the_environment() {
    let resolver = resolver(HostFamily::Windows, Some("relative"), Some(";"), Vec::new());
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("fish").expect("valid name"));
    let error = failure(resolver.resolve(&selection, &lookups));
    assert!(
        matches!(error, ShellResolutionError::Unknown { .. }),
        "expected an unknown failure, got {error:?}"
    );
    assert_eq!(
        recorder.seen().len(),
        0,
        "no file should have been inspected"
    );
}

/// A malformed `PATHEXT` is reported before any inspection.
#[test]
fn a_malformed_pathext_precedes_the_search() {
    let resolver = resolver(
        HostFamily::Windows,
        Some(r"C:\a"),
        Some(".EXE;;.COM"),
        Vec::new(),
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
            ShellResolutionError::TrustedEnvironment {
                fault: crate::trusted_shell::error::PathExtFault::EntryBlank { index },
                ..
            } if index.get() == 1
        ),
        "expected a blank-entry fault at index 1, got {error:?}"
    );
    assert!(recorder.seen().is_empty(), "nothing may be inspected");
}
