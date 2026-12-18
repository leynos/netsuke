//! Process-level check that a trailing stdout marker survives a large prefix.

use super::super::{StderrMode, output_forwarding::spawn_and_stream_output};
use std::process::{Command, Stdio};

/// Stable action identity used by the generated marker.
const ACTION_IDENTITY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn a_trailing_stdout_marker_is_attributed_only_on_failure() {
    let marker = format!("netsuke command-list failure: action {ACTION_IDENTITY}, entry 2");

    for (exit_code, should_attribute) in [(0_u8, false), (1_u8, true)] {
        let script = format!("yes x | head -c 2048; printf '%s\\n' '{marker}'; exit {exit_code}");
        let mut command = Command::new("sh");
        command
            .args(["-c", &script])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let child = command.spawn().expect("the fixture shell should spawn");
        let (status, attribution) =
            spawn_and_stream_output(child, None, StderrMode::Suppress, true)
                .expect("the fixture shell should stream cleanly");

        assert_eq!(
            status.code(),
            Some(i32::from(exit_code)),
            "the fixture must exit with status {exit_code}"
        );
        if should_attribute {
            let failure = attribution.expect("a failing exit must attribute its stdout marker");
            assert_eq!(
                failure.action_identity(),
                ACTION_IDENTITY,
                "the attributed marker must keep its action identity"
            );
            assert_eq!(
                failure.entry_index(),
                2,
                "the attributed marker must keep its entry index"
            );
        } else {
            assert!(
                attribution.is_none(),
                "a successful exit must not attribute stdout output"
            );
        }
    }
}
