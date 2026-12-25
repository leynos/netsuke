//! Text of a configuration-load failure at the binary boundary.
//!
//! Human reports must keep the application's own layout while project text can
//! neither add a line nor emit a terminal control. JSON documents carry the
//! decoded values and leave escaping to their encoder.

use anyhow::{Context, Result, ensure};
use rstest::rstest;

use super::run_config_layer_build;

/// An invalid configuration and the report it must produce.
struct Report {
    /// Content of `.netsuke.toml`.
    config: &'static str,
    /// Text the report must show.
    shown: &'static str,
    /// Raw text the report must not show.
    hidden: &'static str,
}

/// An `extends` path carrying a newline, escape, C1 and bidi characters.
const HOSTILE_EXTENDS: &str = r#"extends = "a\nb\u001bc\u009bd\u202ee.toml""#;

/// Build with `config`, which must be rejected, and return stderr.
///
/// # Errors
///
/// Returns an error when the build cannot run, or accepts the configuration.
fn rejected_stderr(config: &str, args: &[&str]) -> Result<String> {
    let run = run_config_layer_build("rejected configuration", config, args, &[])?;
    ensure!(!run.success, "invalid configuration must fail");
    Ok(run.stderr)
}

/// Decoded controls are escaped, and a TOML syntax error keeps the parser's
/// lines with its caret under the offending character even when an escaped
/// control widens the source line.
#[rstest]
#[case::extends(Report {
    config: r#"extends = "missing\npart.toml""#,
    shown: r"missing\npart",
    hidden: "missing\npart",
})]
#[case::host(Report {
    config: r#"fetch_allow_host = ["bad\u001bhost"]"#,
    shown: r"bad\u{1b}host",
    hidden: "bad\u{1b}host",
})]
#[case::toml_layout(Report {
    config: "jobs = = 4\n",
    shown: concat!(
        "TOML parse error at line 1, column 8\n",
        "  |\n",
        "1 | jobs = = 4\n",
        "  |        ^\n",
        "extra `=`, expected nothing\n",
    ),
    hidden: r"\n",
})]
#[case::control_before_the_caret(Report {
    config: "a = \"\u{202e}\" x\n",
    shown: concat!("\n  |\n", r#"1 | a = "\u{202e}" x"#, "\n  |                ^\n"),
    hidden: "\u{202e}",
})]
fn human_report_keeps_its_layout_and_escapes_values(#[case] report: Report) -> Result<()> {
    let stderr = rejected_stderr(report.config, &["build"])?;
    ensure!(
        stderr.contains(report.shown),
        "expected {:?} in {stderr:?}",
        report.shown
    );
    ensure!(
        !stderr.contains(report.hidden),
        "unexpected {:?} in {stderr:?}",
        report.hidden
    );
    Ok(())
}

/// A hostile `extends` path adds no line to the report and emits no control.
#[test]
fn human_hostile_extends_path_adds_no_line() -> Result<()> {
    let hostile = rejected_stderr(HOSTILE_EXTENDS, &["build"])?;
    let benign = rejected_stderr(r#"extends = "abcde.toml""#, &["build"])?;
    ensure!(
        hostile.lines().count() == benign.lines().count(),
        "line count depends on the path: {hostile:?} against {benign:?}"
    );
    for raw in ["a\nb", "b\u{1b}c", "\u{9b}", "\u{202e}"] {
        ensure!(!hostile.contains(raw), "raw {raw:?} in {hostile:?}");
    }
    let escaped = r"a\nb\u{1b}c\u{9b}d\u{202e}e.toml";
    ensure!(
        hostile.contains(escaped),
        "expected {escaped:?} in {hostile:?}"
    );
    Ok(())
}

/// JSON diagnostics carry the decoded values, leaving escaping to the encoder.
#[rstest]
#[case::extends(Report {
    config: HOSTILE_EXTENDS,
    shown: "a\nb\u{1b}c\u{9b}d\u{202e}e.toml",
    hidden: r"\u{1b}",
})]
#[case::host(Report {
    config: r#"fetch_allow_host = ["bad\u001bhost"]"#,
    shown: "bad\u{1b}host",
    hidden: r"\u{1b}",
})]
fn json_report_keeps_decoded_values(#[case] report: Report) -> Result<()> {
    let stderr = rejected_stderr(report.config, &["--json", "build"])?;
    let document: serde_json::Value =
        serde_json::from_str(&stderr).context("parse the diagnostic document")?;
    let message = document
        .pointer("/diagnostics/0/message")
        .and_then(serde_json::Value::as_str)
        .context("read the diagnostic message")?;
    ensure!(
        message.contains(report.shown) && !message.contains(report.hidden),
        "expected {:?} without {:?} in {message:?}",
        report.shown,
        report.hidden
    );
    Ok(())
}
