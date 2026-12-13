//! Build one case for every diagnostic class and cause.
//!
//! Each value comes from the production conversion, never from a hand-built
//! message, so the table fails when a classification stops being rendered.

use super::{Case, index, misconfigured_case, name, resolution_case, skipped};
use crate::localization::keys;
use crate::shell_selection::{BuiltInShell, HostFamily};
use crate::trusted_shell::error::{
    PathExtFault, ShellResolutionError, SystemLocationCause, SystemLocationFault, UnavailableCause,
    UnusableReason,
};
use crate::trusted_shell::registry::ShellFault;
use crate::trusted_shell::search_path::SkipReason;
use camino::Utf8PathBuf;
use std::io;

/// Build every case the conversion can produce.
pub(super) fn cases() -> Vec<Case> {
    let mut cases = vec![
        resolution_case(
            ShellResolutionError::Unknown { name: name("dash") },
            keys::SHELL_SELECTION_UNKNOWN,
            keys::SHELL_SELECTION_HELP_REGISTRY,
            &["dash"],
        ),
        resolution_case(
            ShellResolutionError::Unsupported {
                shell: BuiltInShell::PowerShell,
                host: HostFamily::UnixLike,
            },
            keys::SHELL_SELECTION_UNSUPPORTED,
            keys::SHELL_SELECTION_HELP_REGISTRY,
            &["powershell"],
        ),
    ];
    cases.extend(environment_cases());
    cases.extend(unavailable_cases());
    cases.extend(misconfigured_cases());
    cases
}

/// Cover every rejected `PATHEXT` value and entry.
fn environment_cases() -> Vec<Case> {
    let environment = |key, fault, fragments: &[&str]| {
        resolution_case(
            ShellResolutionError::TrustedEnvironment {
                name: name("pwsh"),
                fault,
            },
            key,
            keys::SHELL_SELECTION_HELP_ENVIRONMENT,
            fragments,
        )
    };
    vec![
        environment(
            keys::SHELL_SELECTION_ENVIRONMENT_ENTRY,
            PathExtFault::EntryBlank { index: index(2) },
            &["PATHEXT", "2"],
        ),
        environment(
            keys::SHELL_SELECTION_ENVIRONMENT_ENTRY,
            PathExtFault::EntryMalformed { index: index(0) },
            &["PATHEXT", "0"],
        ),
        environment(
            keys::SHELL_SELECTION_ENVIRONMENT_VALUE,
            PathExtFault::ValueNotUnicode,
            &["PATHEXT"],
        ),
        environment(
            keys::SHELL_SELECTION_ENVIRONMENT_VALUE,
            PathExtFault::ValueNul,
            &["PATHEXT"],
        ),
        environment(
            keys::SHELL_SELECTION_ENVIRONMENT_VALUE,
            PathExtFault::ValueEmpty,
            &["PATHEXT"],
        ),
    ]
}

/// Cover every reason a valid shell has no usable executable.
fn unavailable_cases() -> Vec<Case> {
    let mut cases = search_cases();
    cases.extend(locator_cases());
    cases.extend(absolute_cases());
    cases
}

/// Cover the failures that arise while searching the trusted `PATH`.
fn search_cases() -> Vec<Case> {
    vec![
        resolution_case(
            ShellResolutionError::Unavailable {
                name: name("dash"),
                cause: UnavailableCause::SearchPathUnset,
            },
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["dash"],
        ),
        resolution_case(
            ShellResolutionError::Unavailable {
                name: name("dash"),
                cause: UnavailableCause::NoAdmissibleDirectory {
                    skipped: skipped(&[(1, SkipReason::Empty), (2, SkipReason::NotAbsolute)]),
                },
            },
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["dash", "2 (", "1: empty", "2: not absolute"],
        ),
        resolution_case(
            ShellResolutionError::Unavailable {
                name: name("pwsh"),
                cause: UnavailableCause::NotOnSearchPath {
                    executable: "pwsh".to_owned(),
                    skipped: skipped(&[(0, SkipReason::Quoted)]),
                    first_unusable: Some((index(3), UnusableReason::PermissionDenied)),
                },
            },
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["pwsh", "1 (0: quoted)", "3 (permission denied)"],
        ),
    ]
}

/// Cover the trusted Windows PowerShell locator's failures.
fn locator_cases() -> Vec<Case> {
    let locator = |cause, expected: Option<Utf8PathBuf>| ShellResolutionError::Unavailable {
        name: name("powershell"),
        cause: UnavailableCause::SystemLocation {
            fault: SystemLocationFault { expected, cause },
        },
    };
    let expected = || Some(Utf8PathBuf::from("/opt/powershell/pwsh"));
    let mut cases = vec![
        resolution_case(
            locator(SystemLocationCause::DirectoryUnusable, None),
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["powershell"],
        ),
        resolution_case(
            locator(SystemLocationCause::Missing, expected()),
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["powershell", "/opt/powershell/pwsh"],
        ),
        resolution_case(
            locator(SystemLocationCause::NotRegularFile, expected()),
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["powershell", "/opt/powershell/pwsh"],
        ),
    ];
    let mut inspection = resolution_case(
        locator(
            SystemLocationCause::Inspection(io::Error::from(io::ErrorKind::PermissionDenied)),
            expected(),
        ),
        keys::SHELL_SELECTION_UNAVAILABLE,
        keys::SHELL_SELECTION_HELP_INSTALL,
        &["powershell"],
    );
    inspection.retains_source = true;
    cases.push(inspection);
    cases
}

/// Cover an absolute executable that is absent, unusable, unsafe, or unreadable.
fn absolute_cases() -> Vec<Case> {
    let mut cases = vec![
        resolution_case(
            ShellResolutionError::Unavailable {
                name: name("dash"),
                cause: UnavailableCause::Missing {
                    executable: Utf8PathBuf::from("/opt/dash"),
                },
            },
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["dash", "/opt/dash"],
        ),
        resolution_case(
            ShellResolutionError::Unavailable {
                name: name("dash"),
                cause: UnavailableCause::Unusable {
                    executable: Utf8PathBuf::from("/opt/dash"),
                    reason: UnusableReason::NotRegularOrExecutable,
                },
            },
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["dash", "/opt/dash", "not a regular executable file"],
        ),
        resolution_case(
            ShellResolutionError::Unavailable {
                name: name("pwsh"),
                cause: UnavailableCause::UnsafeName {
                    executable: "dir\\evil".to_owned(),
                    skipped: Vec::new(),
                },
            },
            keys::SHELL_SELECTION_UNAVAILABLE,
            keys::SHELL_SELECTION_HELP_INSTALL,
            &["pwsh", "dir"],
        ),
    ];
    let mut inspection = resolution_case(
        ShellResolutionError::Unavailable {
            name: name("dash"),
            cause: UnavailableCause::Inspection {
                entry: Some(index(1)),
                skipped: Vec::new(),
                source: io::Error::from(io::ErrorKind::PermissionDenied),
            },
        },
        keys::SHELL_SELECTION_UNAVAILABLE,
        keys::SHELL_SELECTION_HELP_INSTALL,
        &["dash"],
    );
    inspection.retains_source = true;
    cases.push(inspection);
    cases
}

/// Cover every registry rule a configured definition may break.
fn misconfigured_cases() -> Vec<Case> {
    vec![
        misconfigured_case(0, "bash", ShellFault::Reserved, &["shells[0]", "bash"]),
        misconfigured_case(
            2,
            "dash",
            ShellFault::Duplicate { first: 0 },
            &["shells[2]", "dash"],
        ),
        misconfigured_case(1, "dash", ShellFault::Spelling, &["shells[1]", "dash"]),
    ]
}
