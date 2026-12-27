//! Ensure decoded names are safe to print while JSON retains their values.

use anyhow::{Result, ensure};
use rstest::rstest;
use serde_json::Value;

use super::support::{Workspace, diagnostic, document};

#[rstest]
#[case::passing("never", true)]
#[case::threshold("warning", false)]
fn check_message_escapes_only_for_humans(
    #[case] threshold: &str,
    #[case] passes: bool,
) -> Result<()> {
    let workspace = Workspace::new(concat!(
        "netsuke_version: '1.0.0'\n",
        "vars:\n  \"spare\\u001bkey\": value\n",
        "targets:\n  - name: out\n    command: 'touch {{ outs }}'\n",
    ))?;
    let human = workspace.run(&["check", "--fail-on", threshold])?;
    let json = workspace.run(&["--json", "check", "--fail-on", threshold])?;
    ensure!(
        human.success == passes && json.success == passes,
        "wrong verdict for {threshold}"
    );
    let (text, payload, pointer) = if passes {
        (
            &human.stdout,
            document(&json)?,
            "/result/findings/0/message",
        )
    } else {
        (
            &human.stderr,
            diagnostic(&json)?,
            "/diagnostics/0/related/0/message",
        )
    };
    ensure!(
        payload
            .pointer(pointer)
            .and_then(Value::as_str)
            .is_some_and(|s| s.contains("spare\u{1b}key")),
        "JSON must retain the decoded identifier: {payload}"
    );
    ensure!(
        text.contains(r"spare\u{1b}key") && !text.contains("spare\u{1b}key"),
        "human messages must make the control visible: {text:?}"
    );
    Ok(())
}
