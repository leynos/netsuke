//! Refusal contracts for a `netsuke check` run that finds too much to report.

use anyhow::{Result, ensure};
use rstest::rstest;
use serde_json::Value;

use super::support::{Workspace, diagnostic};

/// Build a manifest that draws one finding more than the count limit.
///
/// The recipe is lowered for the host's default shell, PowerShell on Windows
/// and POSIX elsewhere. Both accept it, and rules scan the authored text, so
/// the findings do not depend on the host.
fn too_many_findings() -> String {
    let body = "[[ x ]]; ".repeat(65_537);
    format!("netsuke_version: 1.0.0\ntargets:\n  - name: out\n    script: |\n      {body}\n")
}

/// Build a manifest whose few findings exceed the text limit.
///
/// The long name belongs to a phony target that creates a directory. Two rules
/// each quote it in full for every one of the 11 dependencies on it, which
/// comes to more than 17 MB of messages.
fn too_much_text() -> String {
    let name = "d".repeat(800_000);
    let dependencies = "      - \"{{ long }}\"\n".repeat(11);
    format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "vars:\n",
            "  long: \"{}\"\n",
            "targets:\n",
            "  - name: \"{{{{ long }}}}\"\n",
            "    phony: true\n",
            "    command: \"mkdir -p x\"\n",
            "  - name: out\n",
            "    command: \"touch out\"\n",
            "    deps:\n",
            "{}",
        ),
        name, dependencies
    )
}

/// Exhaustion publishes nothing, even when no threshold could fail the run,
/// and the diagnostic names the limit that was reached.
#[rstest]
#[case::findings(too_many_findings(), "lint-findings", "65536")]
#[case::text(too_much_text(), "lint-finding-bytes", "16777216")]
fn finding_collection_rejects_excess_before_report_truncation(
    #[case] manifest: String,
    #[case] stage: &str,
    #[case] limit: &str,
    #[values(&[], &["--fail-on", "never"])] threshold: &[&str],
) -> Result<()> {
    let mut args = vec!["--json", "check", "--limit", "1"];
    args.extend_from_slice(threshold);
    let run = Workspace::new(&manifest)?.run(&args)?;
    ensure!(
        !run.success && run.stdout.is_empty(),
        "an exhausted run cannot publish a partial report"
    );
    let report = diagnostic(&run)?;
    let field = |name: &str| {
        report
            .pointer(&format!("/diagnostics/0/{name}"))
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    ensure!(
        field("code") == "netsuke::lint::collection_limit",
        "unexpected diagnostic: {report}"
    );
    // Fluent isolates each argument, so the delimiters keep a longer stage
    // name or a longer number from matching.
    for argument in [stage, limit] {
        ensure!(
            field("message").contains(&format!("\u{2068}{argument}\u{2069}")),
            "the message should name `{argument}`: {report}"
        );
    }
    Ok(())
}
