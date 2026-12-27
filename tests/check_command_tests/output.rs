//! Process-boundary output contracts for `netsuke check`.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_json::Value;
use tempfile::TempDir;
use test_support::fs as test_fs;
use test_support::netsuke::run_netsuke_in;

use super::support::{WARNS, Workspace, clean_workspace, diagnostic, document, warning_workspace};

/// A finding below the failure threshold is reported without failing the run.
#[rstest]
fn a_finding_below_the_threshold_succeeds(warning_workspace: Result<Workspace>) -> Result<()> {
    let run = warning_workspace?.run(&["--json", "check"])?;
    ensure!(run.success, "the run should succeed: {}", run.stderr);
    let document = document(&run)?;
    ensure!(
        document.pointer("/result/command") == Some(&Value::from("check")),
        "the result should name the command"
    );
    ensure!(
        document.pointer("/result/status") == Some(&Value::from("pass")),
        "the result should report the verdict"
    );
    ensure!(
        document.pointer("/result/summary/warning") == Some(&Value::from(1)),
        "the summary should count the warning: {}",
        run.stdout
    );
    ensure!(
        run.stderr.is_empty() || !run.stderr.contains("diagnostics"),
        "a passing run should write no diagnostic document"
    );
    Ok(())
}

/// Apply file suppression through the check process and count the hidden warning.
#[test]
fn file_suppression_reaches_the_check_summary() -> Result<()> {
    let baseline = Workspace::new(WARNS)?.run(&["--json", "check"])?;
    ensure!(
        document(&baseline)?.pointer("/result/summary/warning") == Some(&Value::from(1)),
        "the unsuppressed fixture should report its warning: {}",
        baseline.stdout
    );
    let manifest = format!("# netsuke-lint-file: allow manual-ninja-escape -- deliberate\n{WARNS}");
    let run = Workspace::new(&manifest)?.run(&["--json", "check"])?;
    ensure!(
        run.success,
        "the suppressed check should succeed: {}",
        run.stderr
    );
    let report = document(&run)?;
    ensure!(
        report.pointer("/result/summary/suppressed") == Some(&Value::from(1)),
        "the summary should credit the file directive: {report}"
    );
    ensure!(
        report
            .pointer("/result/findings")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty),
        "the warning should be absent from output: {report}"
    );
    Ok(())
}

/// Both branches must carry the same per-finding shape, so a consumer parses
/// one representation and selects the array by presence.
#[rstest]
fn both_branches_carry_the_same_finding_shape(warning_workspace: Result<Workspace>) -> Result<()> {
    let workspace = warning_workspace?;
    let passing = workspace.run(&["--json", "check"])?;
    let failing = workspace.run(&["--json", "check", "--fail-on", "warning"])?;
    let from_result = document(&passing)?
        .pointer("/result/findings/0")
        .cloned()
        .context("the passing run should report a finding")?;
    let from_diagnostic = diagnostic(&failing)?
        .pointer("/diagnostics/0/related/0")
        .cloned()
        .context("the failing run should report a finding")?;
    ensure!(
        from_result == from_diagnostic,
        "the two branches disagree:\n{from_result:#}\n{from_diagnostic:#}"
    );
    Ok(())
}

#[rstest]
fn a_clean_manifest_reports_nothing(clean_workspace: Result<Workspace>) -> Result<()> {
    let run = clean_workspace?.run(&["--json", "check"])?;
    ensure!(run.success, "the run should succeed: {}", run.stderr);
    let findings = document(&run)?
        .pointer("/result/findings")
        .and_then(Value::as_array)
        .cloned()
        .context("the result should carry a findings array")?;
    ensure!(findings.is_empty(), "got {findings:?}");
    Ok(())
}

/// Check manifests without running their recipes or creating build output.
#[test]
fn check_is_read_only_at_the_process_boundary() -> Result<()> {
    let workspace = Workspace::new(concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: generated.txt\n",
        "    command: \"touch recipe-ran-marker && touch {{ outs }}\"\n",
    ))?;
    let run = workspace.run(&["--json", "check"])?;
    ensure!(run.success, "check should succeed: {}", run.stderr);
    for path in ["recipe-ran-marker", "generated.txt", "build.ninja"] {
        ensure!(
            !test_fs::exists(workspace.directory.path().join(path)),
            "check should not create {path}"
        );
    }
    Ok(())
}

/// Check refuses a template helper with side effects instead of running it.
///
/// `check` loads through the source-preserving query loader, so it must apply
/// the same restricted standard library as the other query commands: a
/// `shell` helper in an evaluated field is rejected by name, never runs, and
/// the failure is a load error rather than a lint finding.
#[test]
fn check_refuses_an_effectful_template_helper() -> Result<()> {
    let workspace = Workspace::new(concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: hello\n",
        "    description: >-\n",
        "      {{ 'ignored' | shell('touch helper-ran-marker') }}\n",
        "    command: echo hi\n",
    ))?;
    let run = workspace.run(&["--json", "check"])?;
    ensure!(
        !run.success,
        "check should refuse the effectful helper: {}",
        run.stdout
    );
    for path in ["helper-ran-marker", ".netsuke"] {
        ensure!(
            !test_fs::exists(workspace.directory.path().join(path)),
            "check must not run the helper or create {path}"
        );
    }
    ensure!(
        run.stderr.contains("shell"),
        "the diagnostic should name the refused helper, got {}",
        run.stderr
    );
    // A template load failure carries no diagnostic code, so the assertion is
    // only that no lint code appears.
    let document = diagnostic(&run)?;
    let code = document
        .pointer("/diagnostics/0/code")
        .and_then(Value::as_str);
    ensure!(
        !code.is_some_and(|found| found.starts_with("netsuke::lint::")),
        "a refused helper is a load failure, not a lint finding, got {document}"
    );
    Ok(())
}

/// Human output goes to stdout and carries the source snippet a reader needs.
#[rstest]
fn human_output_shows_the_offending_source(warning_workspace: Result<Workspace>) -> Result<()> {
    let run = warning_workspace?.run(&["--locale", "en-US", "--color", "never", "check"])?;
    ensure!(run.success, "the run should succeed: {}", run.stderr);
    for expected in ["manual-ninja-escape", "$$SRC", "Lint results"] {
        ensure!(
            run.stdout.contains(expected),
            "human output should contain {expected:?}, got {}",
            run.stdout
        );
    }
    Ok(())
}

/// Help for `check` renders without requiring a manifest or build tools.
#[test]
fn help_check_renders_the_check_command_reference() -> Result<()> {
    let directory = TempDir::new().context("create a workspace")?;
    let run = run_netsuke_in(directory.path(), &["help", "check"])?;
    ensure!(run.success, "check help should succeed: {}", run.stderr);
    for expected in [
        "Analyse the selected manifest for constructs that parse but are likely erroneous, unsafe,",
        "non-portable, or hostile to caching.",
        "Usage: check [OPTIONS]",
        "--rule <NAME=SEVERITY>",
        "--fail-on <SEVERITY>",
        "--limit <N>",
        "--explain [<RULE>]",
    ] {
        ensure!(
            run.stdout.contains(expected),
            "check help should contain {expected:?}, got {}",
            run.stdout
        );
    }
    Ok(())
}

/// A missing manifest is an ordinary command failure, not a lint finding.
#[test]
fn a_missing_manifest_fails_before_any_rule_runs() -> Result<()> {
    let directory = TempDir::new().context("create a workspace")?;
    let run = run_netsuke_in(directory.path(), &["--json", "check"])?;
    ensure!(!run.success, "the run should fail");
    let code = diagnostic(&run)?
        .pointer("/diagnostics/0/code")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .context("the diagnostic should carry a code")?;
    ensure!(
        !code.starts_with("netsuke::lint::"),
        "a missing manifest is not a lint failure, got {code}"
    );
    Ok(())
}

/// A recipe shared by many targets is analysed once and reported for each
/// target, so the command boundary preserves the per-target findings.
#[test]
fn every_target_sharing_a_recipe_is_reported() -> Result<()> {
    let workspace = Workspace::new(concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: package\n",
        "    command: \"python tools/package.py --input build/seed.txt --format tar\"\n",
        "targets:\n",
        "  - name: build/seed.txt\n",
        "    command: \"touch {{ outs }}\"\n",
        "  - name: dist/one.tar\n",
        "    rule: package\n",
        "  - name: dist/two.tar\n",
        "    rule: package\n",
        "  - name: dist/three.tar\n",
        "    rule: package\n",
    ))?;
    let run = workspace.run(&["--json", "check"])?;
    ensure!(
        run.success,
        "a warning-only run should succeed: {}",
        run.stderr
    );
    let findings = document(&run)?
        .pointer("/result/findings")
        .and_then(Value::as_array)
        .cloned()
        .context("the result should carry a findings array")?;
    ensure!(
        findings.len() == 3,
        "each target sharing the recipe should be reported, got {findings:?}"
    );
    for finding in &findings {
        ensure!(
            finding.pointer("/code").and_then(Value::as_str)
                == Some("netsuke::lint::undeclared_target_input"),
            "every finding should come from the rule, got {finding:?}"
        );
    }
    let snippets: Vec<&str> = findings
        .iter()
        .filter_map(|finding| {
            finding
                .pointer("/primary_span/snippet")
                .and_then(Value::as_str)
        })
        .collect();
    for target in ["dist/one.tar", "dist/two.tar", "dist/three.tar"] {
        ensure!(
            snippets.iter().any(|snippet| snippet.contains(target)),
            "the findings should be anchored at {target}, got {snippets:?}"
        );
    }
    Ok(())
}

/// Recipe bytes that exhaust the production 32 MiB scan budget.
///
/// The rule charges twice the recipe length for the fingerprint and twice for
/// the scan, so a recipe a little over 8 MiB is refused at the scan. The
/// manifest loader's source and rendered-value limits are raised for the test
/// to admit a manifest this large.
const BUDGET_RECIPE_BYTES: usize = (8 * 1024 * 1024) + 4096;

/// The raised manifest byte limit passed to the budget runs (12 MiB).
const RAISED_MANIFEST_BYTES: &str = "12582912";

/// Build a manifest whose single recipe exhausts the scan budget.
///
/// The unused variable supplies a second finding so the notice's sort
/// position can be observed. With `directive`, a file-scoped directive
/// allows the rule and must silence the notice.
fn budget_manifest(directive: bool) -> String {
    let mut yaml = String::with_capacity(BUDGET_RECIPE_BYTES.saturating_add(256));
    yaml.push_str("netsuke_version: \"1.0.0\"\n");
    if directive {
        yaml.push_str("# netsuke-lint-file: allow undeclared-target-input -- budget fixture\n");
    }
    yaml.push_str("vars:\n  spare: unused\ntargets:\n  - name: app\n    command: \"true ");
    yaml.push_str(&"x".repeat(BUDGET_RECIPE_BYTES));
    yaml.push_str("\"\n");
    yaml
}

/// Run `check` with the manifest budgets raised enough to admit the fixture.
fn run_budget_check(workspace: &Workspace) -> Result<Value> {
    let run = workspace.run(&[
        "--json",
        "--manifest-source-bytes",
        RAISED_MANIFEST_BYTES,
        "--manifest-rendered-value-bytes",
        RAISED_MANIFEST_BYTES,
        "--manifest-rendered-manifest-bytes",
        RAISED_MANIFEST_BYTES,
        "check",
    ])?;
    ensure!(
        run.success,
        "a warning-only run should succeed: {}",
        run.stderr
    );
    document(&run)
}

/// The production budget limit reports the manifest-wide notice to the
/// command boundary, anchored at the start of the source.
///
/// The unused variable's finding starts later, so the notice leading the
/// array proves the global rank orders it ahead of ordinary findings.
#[test]
fn an_exhausted_budget_reports_the_global_notice() -> Result<()> {
    let workspace = Workspace::new(&budget_manifest(false))?;
    let document = run_budget_check(&workspace)?;
    let findings = document
        .pointer("/result/findings")
        .and_then(Value::as_array)
        .context("the result should carry a findings array")?;
    let notice = findings.first().context("the run should report a notice")?;
    ensure!(
        notice.pointer("/code").and_then(Value::as_str)
            == Some("netsuke::lint::undeclared_target_input"),
        "the first finding should be the budget notice, got {findings:?}"
    );
    ensure!(
        notice
            .pointer("/message")
            .and_then(Value::as_str)
            .is_some_and(
                |message| message.contains("recipe analysis stopped at the lint scan budget")
            ),
        "the notice should name the scan budget, got {notice:?}"
    );
    ensure!(
        notice
            .pointer("/primary_span/offset")
            .and_then(Value::as_u64)
            == Some(0),
        "the notice should be anchored at offset zero, got {notice:?}"
    );
    ensure!(
        findings
            .get(1)
            .and_then(|finding| finding.pointer("/code"))
            .and_then(Value::as_str)
            == Some("netsuke::lint::unused_var"),
        "the unused variable should follow the notice, got {findings:?}"
    );
    Ok(())
}

/// A file-scoped directive silences the budget notice at the process boundary.
#[test]
fn a_file_scoped_directive_silences_the_budget_notice() -> Result<()> {
    let workspace = Workspace::new(&budget_manifest(true))?;
    let document = run_budget_check(&workspace)?;
    let findings = document
        .pointer("/result/findings")
        .and_then(Value::as_array)
        .context("the result should carry a findings array")?;
    ensure!(
        findings.iter().all(|finding| {
            finding.pointer("/code").and_then(Value::as_str)
                != Some("netsuke::lint::undeclared_target_input")
        }),
        "the file-scoped directive should silence the notice, got {findings:?}"
    );
    Ok(())
}
