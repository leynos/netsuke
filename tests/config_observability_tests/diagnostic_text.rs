//! Text of a configuration-load failure at the binary boundary.
//!
//! Human reports must keep the application's own layout while project text can
//! neither add a line nor emit a terminal control. JSON documents carry the
//! decoded values and leave escaping to their encoder.

use anyhow::{Context, Result, ensure};
use insta::Settings;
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

/// Snapshot the whole human report for `config` under `name`.
///
/// Tracing records carry a timestamp and the workspace is temporary, so the
/// records are removed and the directory of a configuration path is redacted.
///
/// # Errors
///
/// Returns an error when the build cannot run, or accepts the configuration.
fn snapshot_report(name: &str, config: &str) -> Result<()> {
    let stderr = rejected_stderr(config, &["build"])?;
    let report: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.contains(" netsuke::config_load: "))
        .collect();
    let mut settings = Settings::clone_current();
    settings.set_snapshot_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots"));
    settings.add_filter(
        r"'[^']*[/\\](missing\\npart\.toml|\.netsuke\.toml)'",
        "'[WORKSPACE]/$1'",
    );
    settings.bind(|| insta::assert_snapshot!(name, report.join("\n")));
    Ok(())
}

/// The complete report keeps its layout for an ordinary error, a TOML excerpt
/// and a value holding a decoded control.
#[rstest]
#[case::ordinary("config_report_ordinary", "jobs = \"many\"\n")]
#[case::toml_excerpt("config_report_toml_excerpt", "jobs = = 4\n")]
#[case::multibyte_mark("config_report_multibyte_mark", "\"\u{202e}\" = 1\n\"\u{202e}\" = 2\n")]
#[case::hostile_host(
    "config_report_hostile_host",
    r#"fetch_allow_host = ["bad\u001bhost"]"#
)]
fn human_report_matches_its_snapshot(#[case] name: &str, #[case] config: &str) -> Result<()> {
    snapshot_report(name, config)
}

/// A missing file whose name holds a line break is reported on one line.
///
/// Windows rejects such a name before it looks for the file, so the cause it
/// reports is worded differently.
#[cfg(unix)]
#[test]
fn hostile_extends_report_matches_its_snapshot() -> Result<()> {
    snapshot_report(
        "config_report_hostile_extends",
        r#"extends = "missing\npart.toml""#,
    )
}
