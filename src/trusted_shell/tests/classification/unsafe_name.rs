//! D22 unsafe-name rows through the production resolver.
//!
//! Every refused row asserts the typed unsafe-name cause and an empty
//! inspected sequence, so removing a rule branch makes at least one row fail.
//! The accepted rows pin the boundary between a reserved device stem and an
//! ordinary name that merely begins with one.

use super::{Recorder, configured, failure, resolved, resolver, unused_locator};
use crate::shell_selection::{HostFamily, ShellName, ShellSelection};
use crate::trusted_shell::error::{Inspection, ShellResolutionError, UnavailableCause};
use crate::trusted_shell::resolver::HostLookups;
use rstest::rstest;

/// Refuse every D22-unsafe configured executable without inspecting.
#[rstest]
#[case::reserved_con("CON")]
#[case::reserved_prn("PRN")]
#[case::reserved_aux("AUX")]
#[case::reserved_nul("NUL")]
#[case::reserved_conin("CONIN$")]
#[case::reserved_conout("CONOUT$")]
#[case::reserved_com1("COM1")]
#[case::reserved_lpt1("LPT1")]
#[case::reserved_superscript("COM¹")]
#[case::reserved_with_extension("NUL.exe")]
#[case::reserved_with_other_extension("COM1.txt")]
#[case::trailing_dot("tool.")]
#[case::trailing_space("tool ")]
#[case::control_character("tool\u{7}")]
#[case::reserved_character("tool<name")]
#[case::absolute_reserved(r"C:\tools\NUL")]
#[case::absolute_trailing_dot(r"C:\tools\tool.")]
#[case::absolute_device_namespace(r"\\.\pipe\x")]
fn an_unsafe_executable_is_refused_before_inspection(#[case] executable: &str) {
    let resolver = resolver(
        HostFamily::Windows,
        Some(r"C:\a"),
        Some(".EXE"),
        vec![configured("dash", executable, &["-c"])],
    );
    let recorder = Recorder::new(&[]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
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
        "{executable:?} should be refused as unsafe, got {error:?}"
    );
    assert!(
        recorder.seen().is_empty(),
        "{executable:?} must be refused before any inspection"
    );
}

/// Resolve device-like names whose stem is not exactly reserved.
#[rstest]
#[case::trailing_digits("COM10", r"C:\a\COM10.exe")]
#[case::hyphen_suffix("COM1-shell", r"C:\a\COM1-shell.exe")]
#[case::lpt_suffix("LPT2helper", r"C:\a\LPT2helper.exe")]
#[case::no_digit("LPT", r"C:\a\LPT.exe")]
#[case::longer_stem("CONSOLE", r"C:\a\CONSOLE.exe")]
fn a_device_like_name_is_not_reserved(#[case] executable: &str, #[case] expected: &str) {
    let resolver = resolver(
        HostFamily::Windows,
        Some(r"C:\a"),
        Some(".EXE"),
        vec![configured("dash", executable, &["-c"])],
    );
    let recorder = Recorder::new(&[(expected, Ok(Inspection::Executable))]);
    let lookups = HostLookups {
        inspect: recorder.inspect(),
        locate_power_shell: unused_locator,
    };
    let selection = ShellSelection::Named(ShellName::parse("dash").expect("valid name"));
    let shell = resolved(resolver.resolve(&selection, &lookups));
    assert_eq!(
        shell.executable().as_str(),
        expected,
        "{executable:?} should resolve to its extended candidate"
    );
    assert_eq!(
        recorder.seen(),
        [expected],
        "{executable:?} should inspect exactly one candidate"
    );
}
