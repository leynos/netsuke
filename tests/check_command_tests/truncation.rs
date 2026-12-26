//! Verdict and total contracts for a complete run whose report is truncated.
//!
//! The recipe is lowered for the host's default shell, PowerShell on Windows
//! and POSIX elsewhere. Both accept it, and rules scan the authored text, so
//! the findings do not depend on the host.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_json::Value;
use test_support::netsuke::NetsukeRun;

use super::support::{Workspace, diagnostic, document};

/// A retired `$$` escape ahead of a bashism, so `--limit 1` keeps the former.
const TWO_FINDINGS: &str = concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: out.txt\n",
    "    command: \"cp $$SRC {{ outs }} && [[ -f in ]]\"\n",
);

/// The only finding `--limit 1` leaves in the report.
const RETAINED: &str = "netsuke::lint::manual_ninja_escape";

/// Check `TWO_FINDINGS` with a one-finding report.
fn check_truncated(extra: &[&str]) -> Result<NetsukeRun> {
    let mut args = vec!["--locale", "en-US", "--json", "check", "--limit", "1"];
    // The chained command also draws a clarity advisory, which is not at issue.
    args.extend_from_slice(&["--rule", "clarity=off"]);
    args.extend_from_slice(extra);
    Workspace::new(TWO_FINDINGS)?.run(&args)
}

/// A passing run totals the omitted finding as well as the retained one.
#[rstest]
#[case::below_the_threshold(&["--fail-on", "error"], 2, 0)]
#[case::never_failing(&["--fail-on", "never", "--rule", "bashism=error"], 1, 1)]
fn a_truncated_passing_run_totals_every_finding(
    #[case] extra: &[&str],
    #[case] warnings: u64,
    #[case] errors: u64,
) -> Result<()> {
    let run = check_truncated(extra)?;
    ensure!(run.success, "the run should pass: {}", run.stderr);
    let result = document(&run)?;
    for (pointer, expected) in [
        ("/result/summary/warning", Value::from(warnings)),
        ("/result/summary/error", Value::from(errors)),
        ("/result/summary/reported", Value::from(1)),
        ("/result/summary/omitted", Value::from(1)),
        ("/result/truncated", Value::from(true)),
        ("/result/findings/0/code", Value::from(RETAINED)),
    ] {
        ensure!(
            result.pointer(pointer) == Some(&expected),
            "{pointer} should be {expected}: {}",
            run.stdout
        );
    }
    Ok(())
}

/// A failing finding outside the displayed limit still decides the verdict.
#[rstest]
#[case::only_the_omitted_finding_fails(&["--fail-on", "error", "--rule", "bashism=error"], 1)]
#[case::both_findings_fail(&["--fail-on", "warning"], 2)]
fn a_truncated_failing_run_counts_findings_beyond_the_limit(
    #[case] extra: &[&str],
    #[case] failing: u8,
) -> Result<()> {
    let run = check_truncated(extra)?;
    ensure!(!run.success, "the run should fail");
    ensure!(run.stdout.is_empty(), "stdout should stay empty");
    let report = diagnostic(&run)?;
    let entry = report
        .pointer("/diagnostics/0")
        .context("the document should carry one top-level diagnostic")?;
    ensure!(
        entry.get("code") == Some(&Value::from("netsuke::lint::threshold_exceeded")),
        "unexpected diagnostic: {report}"
    );
    let message = entry
        .get("message")
        .and_then(Value::as_str)
        .context("the diagnostic should carry a message")?;
    // Fluent wraps placeables in isolation marks.
    let plain = message.replace(['\u{2068}', '\u{2069}'], "");
    let totals = format!("{failing} of 2 reported");
    ensure!(plain.contains(&totals), "expected {totals:?}: {plain}");
    let related = entry
        .get("related")
        .and_then(Value::as_array)
        .context("the summary should carry the retained findings")?;
    let codes: Vec<_> = related.iter().filter_map(|item| item.get("code")).collect();
    ensure!(
        codes == [RETAINED],
        "only the first finding fits: {codes:?}"
    );
    Ok(())
}
