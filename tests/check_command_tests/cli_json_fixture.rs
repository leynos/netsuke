//! The directory rule as seen through `netsuke --json check`.
//!
//! The incorporated plan for issue #1023 asks for the CLI to be exercised with
//! a small shared-rule fixture: targets select rules whose delegation branches
//! share a subgraph that reaches a `mkdir` recipe. This runs the real binary,
//! so it checks the analysed pipeline and the published JSON shape rather than
//! the classifier in isolation.

use anyhow::{Context, Result, ensure};
use serde_json::Value;
use test_support::netsuke::run_netsuke_in;

use super::support::{diagnostic, document};

/// The rule identifier the fixture must report.
const DIRECTORY_RULE: &str = "netsuke::lint::directory_dep_not_order_only";

/// A manifest whose shared delegation graph reaches a directory recipe.
const SHARED_DIRECTORY: &str = concat!(
    "netsuke_version: \"1.0.0\"\n",
    "rules:\n",
    "  - name: maker\n",
    "    command: \"mkdir -p build\"\n",
    "  - name: left\n",
    "    rule: [maker]\n",
    "  - name: right\n",
    "    rule: [maker]\n",
    "targets:\n",
    "  - name: first\n",
    "    rule: left\n",
    "  - name: first/report.txt\n",
    "    deps: first\n",
    "    command: \"report > {{ outs }}\"\n",
    "  - name: second\n",
    "    rule: right\n",
    "  - name: second/report.txt\n",
    "    deps: second\n",
    "    command: \"report > {{ outs }}\"\n",
);

/// Return the byte offset and length of the `deps: <value>` scalar.
fn dependency_span(value: &str) -> Result<(u64, u64)> {
    let needle = format!("deps: {value}");
    let start = SHARED_DIRECTORY
        .find(&needle)
        .with_context(|| format!("the fixture should contain {needle}"))?
        + "deps: ".len();
    let offset = u64::try_from(start).context("the dependency offset should fit in u64")?;
    let length = u64::try_from(value.len()).context("the dependency length should fit in u64")?;
    Ok((offset, length))
}

/// Run the fixture at the warning threshold, returning its JSON document.
///
/// The run is expected to fail, so the findings live in the diagnostic
/// document on stderr; the returned flag records which branch was taken.
fn check_fixture() -> Result<(Value, bool)> {
    let workspace = tempfile::TempDir::new().context("create a workspace")?;
    test_support::fs::write(workspace.path().join("Netsukefile"), SHARED_DIRECTORY)
        .context("write the manifest")?;
    let run = run_netsuke_in(
        workspace.path(),
        &["--json", "check", "--fail-on", "warning"],
    )?;
    let parsed = if run.success {
        document(&run)?
    } else {
        diagnostic(&run)?
    };
    Ok((parsed, !run.success))
}

/// Both shared-branch directory dependencies are reported with a location.
#[test]
fn the_cli_reports_each_shared_branch_dependency() -> Result<()> {
    let (parsed, failed) = check_fixture()?;
    ensure!(
        failed,
        "the directory findings should fail the run at the warning threshold"
    );
    let related = parsed
        .pointer("/diagnostics/0/related")
        .and_then(Value::as_array)
        .context("the threshold document should carry related findings")?;
    let directory_findings: Vec<&Value> = related
        .iter()
        .filter(|finding| finding.pointer("/code") == Some(&Value::from(DIRECTORY_RULE)))
        .collect();
    ensure!(
        directory_findings.len() == 2,
        "expected one finding per shared branch, got {directory_findings:#?}"
    );

    let mut messages: Vec<&str> = directory_findings
        .iter()
        .filter_map(|finding| finding.pointer("/message").and_then(Value::as_str))
        .collect();
    messages.sort_unstable();
    ensure!(
        messages
            == [
                "depends on the directory `first` through `deps`",
                "depends on the directory `second` through `deps`",
            ],
        "expected one finding per shared branch, got {messages:?}"
    );

    for finding in &directory_findings {
        let message = finding
            .pointer("/message")
            .and_then(Value::as_str)
            .context("the finding should carry a message")?;
        let snippet = finding
            .pointer("/primary_span/snippet")
            .and_then(Value::as_str)
            .context("the finding should locate its dependency")?;
        let dependency = if message.contains("`first`") {
            "first"
        } else if message.contains("`second`") {
            "second"
        } else {
            anyhow::bail!("unexpected directory finding: {message}");
        };
        let (offset, length) = dependency_span(dependency)?;
        ensure!(
            finding
                .pointer("/primary_span/offset")
                .and_then(Value::as_u64)
                == Some(offset),
            "the finding for {dependency} should start at byte {offset}: {finding:#?}"
        );
        ensure!(
            finding
                .pointer("/primary_span/length")
                .and_then(Value::as_u64)
                == Some(length),
            "the finding for {dependency} should span {length} bytes: {finding:#?}"
        );
        ensure!(
            snippet.contains(dependency),
            "the finding for {dependency} should locate it, got {snippet:?}"
        );
    }
    Ok(())
}
