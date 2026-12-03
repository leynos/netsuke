//! Capture reads the trusted environment once; resolution reuses the snapshot.
//!
//! `MockEnv` panics on an unexpected call, so a capture that read a third
//! variable or read twice fails here. Resolution is then repeated against the
//! same value, which must not consult the environment again: the resolver has
//! no environment handle, so an added read would have to arrive as a new
//! parameter and fail to compile here.

use crate::shell_selection::{HostFamily, ShellName, ShellSelection};
use crate::trusted_shell::environment::capture;
use crate::trusted_shell::error::Inspection;
use crate::trusted_shell::registry::ConfiguredShell;
use crate::trusted_shell::resolved::ResolvedSelection;
use crate::trusted_shell::resolver::{HostLookups, ShellResolver};
use camino::Utf8Path;
use mockable::MockEnv;
use std::cell::RefCell;
use std::ffi::OsString;
use std::rc::Rc;

/// Capture a Windows environment with a strict provider.
fn capture_windows() -> crate::trusted_shell::search_path::TrustedEnvironment {
    let mut env = MockEnv::new();
    env.expect_os_string()
        .withf(|key| key == "PATH")
        .once()
        .return_once(|_| Some(OsString::from(r"C:\a;C:\b")));
    env.expect_os_string()
        .withf(|key| key == "PATHEXT")
        .once()
        .return_once(|_| Some(OsString::from(".EXE")));
    capture(HostFamily::Windows, &env)
}

/// Capture once, resolve repeatedly, and inspect the first hit each time.
#[test]
fn capture_reads_the_environment_once_then_resolves_repeatedly() {
    let environment = capture_windows();
    let resolver = ShellResolver::new(
        environment,
        vec![ConfiguredShell {
            name: ShellName::parse("pwsh7").expect("the fixture name is valid"),
            executable: "pwsh".to_owned(),
            args: vec!["-Command".to_owned()],
        }],
    )
    .expect("the fixture registry is admissible");
    let seen = Rc::new(RefCell::new(Vec::new()));
    let recorder = Rc::clone(&seen);
    let inspect = move |path: &Utf8Path| {
        recorder.borrow_mut().push(path.as_str().to_owned());
        if path.as_str() == r"C:\a\pwsh.exe" {
            Ok(Inspection::Executable)
        } else {
            Ok(Inspection::Missing)
        }
    };
    let lookups = HostLookups {
        inspect,
        locate_power_shell: || {
            Err(crate::trusted_shell::error::SystemLocationFault {
                expected: None,
                cause: crate::trusted_shell::error::SystemLocationCause::DirectoryUnusable,
            })
        },
    };
    let selection = ShellSelection::Named(ShellName::parse("pwsh7").expect("valid name"));
    for attempt in 0..2 {
        let outcome = resolver
            .resolve(&selection, &lookups)
            .expect("the captured environment should resolve the shell");
        match outcome {
            ResolvedSelection::Shell(shell) => assert_eq!(
                shell.executable().as_str(),
                r"C:\a\pwsh.exe",
                "attempt {attempt} should resolve the first hit"
            ),
            ResolvedSelection::Direct => panic!("expected a shell"),
        }
    }
    assert_eq!(
        seen.borrow().clone(),
        vec![r"C:\a\pwsh.exe".to_owned(), r"C:\a\pwsh.exe".to_owned()],
        "each resolution should inspect the first candidate once"
    );
}
