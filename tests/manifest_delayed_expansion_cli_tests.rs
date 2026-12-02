//! Exercise delayed path-placeholder expansion through the real binary.
//!
//! `generate` is the primary path: full rendering turns `{{ ins }}` and
//! `{{ outs }}` into internal markers, and IR lowering charges their later
//! expansion. The `check` and `help targets` queries load recipes without full
//! rendering, so their cases write the rendered marker directly and exercise
//! the same graph-construction charge. Each case pins the stable redacted
//! diagnostic code, the `graph_construction` stage, both budget sources (flag
//! and environment), and the absence of command or path text in either stream.

use anyhow::{Context, Result, ensure};
use assert_cmd::{Command, cargo::cargo_bin_cmd};
use netsuke::ir::INS_TOKEN;
use rstest::rstest;
use tempfile::tempdir;
use test_support::{fluent::normalize_fluent_isolates, fs as test_fs};

/// Stable diagnostic code for any manifest budget exhaustion.
const BUDGET_CODE: &str = "netsuke::runner::manifest_budget_exceeded";

/// Path prefix used to make delayed expansion much larger than its marker.
const DELAYED_INPUT_PREFIX: &str = "secret-input-";

/// Exact byte length of the delayed-expansion input path.
const DELAYED_INPUT_BYTES: usize = 100;

/// Number of `{{ ins }}` markers repeated in the delayed recipe.
const DELAYED_MARKERS: usize = 4;

/// Distinctive command text that must never appear in a diagnostic.
const DELAYED_COMMAND_MARKER: &str = "s3cr3t-command";

/// Aggregate binding bytes the repeated markers expand to.
const DELAYED_EXPANSION_BYTES: usize = DELAYED_INPUT_BYTES * DELAYED_MARKERS;

/// Bytes the host shell's path encoder adds around each binding.
///
/// PowerShell wraps every path in a single-quoted literal, adding two bytes per
/// marker; POSIX leaves this safe ASCII path bare.
const fn host_quoting_overhead() -> usize {
    if cfg!(windows) {
        2 * DELAYED_MARKERS
    } else {
        0
    }
}

/// Binding bytes the repeated markers expand to under the host shell.
const fn host_expansion_bytes() -> usize {
    DELAYED_EXPANSION_BYTES + host_quoting_overhead()
}

/// Build a manifest whose rendered template is short but whose expansion is not.
fn delayed_expansion_manifest() -> String {
    delayed_expansion_manifest_with("{{ ins }}")
}

/// Build the same manifest with an explicit marker spelling.
///
/// Full rendering produces an internal marker from `{{ ins }}`; manifest-query
/// loading preserves the recipe body verbatim, so the query cases pass the
/// rendered marker itself to reach the same lowering charge.
fn delayed_expansion_manifest_with(marker: &str) -> String {
    let padding = DELAYED_INPUT_BYTES - DELAYED_INPUT_PREFIX.len();
    let input = format!("{DELAYED_INPUT_PREFIX}{}", "a".repeat(padding));
    format!(
        concat!(
            "netsuke_version: 1.0.0\n",
            "targets:\n",
            "  - name: out.txt\n",
            "    sources: {input}\n",
            "    command: 'echo {command_marker} {markers}'\n",
        ),
        input = input,
        command_marker = DELAYED_COMMAND_MARKER,
        markers = std::iter::repeat_n(marker, DELAYED_MARKERS)
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// Build the query manifest with the already-rendered input marker.
fn query_expansion_manifest() -> String {
    delayed_expansion_manifest_with(INS_TOKEN)
}

/// Configure the delayed-expansion ceiling from the flag or environment.
fn configure_budget(command: &mut Command, use_flag: bool, limit: &str) {
    if use_flag {
        command.args(["--manifest-rendered-manifest-bytes", limit]);
    } else {
        command.env("NETSUKE_MANIFEST_RENDERED_MANIFEST_BYTES", limit);
    }
}

/// Assert the JSON diagnostic carries the stable budget code.
fn assert_json_budget_code(stderr: &str) -> Result<()> {
    let document: serde_json::Value =
        serde_json::from_str(stderr).context("delayed-expansion diagnostic must be valid JSON")?;
    ensure!(
        document
            .pointer("/diagnostics/0/code")
            .and_then(serde_json::Value::as_str)
            == Some(BUDGET_CODE),
        "delayed-expansion diagnostic must have a stable code: {stderr}"
    );
    Ok(())
}

/// Assert the diagnostic is localized, names its code, and leaks no data.
fn assert_redacted_diagnostic(stderr: &str, stdout: &str, limit: &str) -> Result<()> {
    ensure!(
        stderr.contains("Manifest resource budget exhausted")
            && stderr.contains("graph_construction")
            && stderr.contains(limit),
        "expected the localized delayed-expansion diagnostic: {stderr}"
    );
    ensure!(
        stderr.contains(BUDGET_CODE),
        "human and JSON output must name the stable diagnostic code: {stderr}"
    );
    ensure!(
        !stderr.contains(DELAYED_COMMAND_MARKER)
            && !stdout.contains(DELAYED_COMMAND_MARKER)
            && !stderr.contains(DELAYED_INPUT_PREFIX)
            && !stdout.contains(DELAYED_INPUT_PREFIX),
        "diagnostic or result output leaked command or path text"
    );
    Ok(())
}

/// Result streams from one graph-validating query invocation.
struct QueryOutput {
    /// Whether the child process exited successfully.
    success: bool,
    /// Normalized localized stderr.
    stderr: String,
    /// Raw stdout, which must stay empty on failure.
    stdout: String,
}

/// One graph-validating query invocation and its budget configuration.
#[derive(Clone, Copy, Debug)]
struct QueryRun<'a> {
    /// Manifest written as the workspace `Netsukefile`.
    manifest: &'a str,
    /// Subcommand and its arguments.
    subcommand: &'a [&'a str],
    /// Whether the ceiling comes from the flag rather than the environment.
    use_flag: bool,
    /// Delayed-expansion ceiling in bytes.
    limit: usize,
    /// Whether to request the JSON output mode.
    json: bool,
}

/// Run one graph-validating query with the delayed-expansion ceiling.
fn run_query(run: QueryRun<'_>) -> Result<QueryOutput> {
    let workspace = tempdir().context("create query workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(workspace.path().join("Netsukefile"), run.manifest)?;
    let limit_text = run.limit.to_string();
    let mut command = cargo_bin_cmd!("netsuke");
    command.current_dir(workspace.path()).env_clear().args([
        "--config",
        "operator.toml",
        "--locale",
        "en-US",
    ]);
    configure_budget(&mut command, run.use_flag, &limit_text);
    if run.json {
        command.arg("--json");
    }
    let output = command
        .args(run.subcommand)
        .output()
        .context("run a graph-validating query")?;
    Ok(QueryOutput {
        success: output.status.success(),
        stderr: normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr)),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
    })
}

/// Assert one query refused its expansion without writing result output.
fn assert_query_budget_failure(outcome: &QueryOutput, limit: usize, json: bool) -> Result<()> {
    ensure!(!outcome.success, "an over-budget query must fail");
    let limit_text = limit.to_string();
    if json {
        assert_json_budget_code(&outcome.stderr)?;
    }
    assert_redacted_diagnostic(&outcome.stderr, &outcome.stdout, &limit_text)?;
    ensure!(
        outcome.stdout.is_empty(),
        "a failed query must write no result output: {}",
        outcome.stdout
    );
    Ok(())
}

/// Delayed path expansion is bounded by the rendered-manifest ceiling.
#[rstest]
#[case::cli_flag_human(true, false)]
#[case::environment_human(false, false)]
#[case::cli_flag_json(true, true)]
#[case::environment_json(false, true)]
fn delayed_path_expansion_is_enforced_before_output(
    #[case] use_flag: bool,
    #[case] json: bool,
) -> Result<()> {
    let workspace = tempdir().context("create delayed-expansion workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        delayed_expansion_manifest(),
    )?;
    let limit = (host_expansion_bytes() - 1).to_string();
    let mut command = cargo_bin_cmd!("netsuke");
    command.current_dir(workspace.path()).env_clear().args([
        "--config",
        "operator.toml",
        "--locale",
        "en-US",
    ]);
    configure_budget(&mut command, use_flag, &limit);
    if json {
        command.arg("--json");
    }
    let output = command
        .args(["generate", "--output", "build.ninja"])
        .output()
        .context("run generate with a delayed-expansion ceiling")?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        !output.status.success(),
        "over-budget delayed expansion must fail"
    );
    if json {
        assert_json_budget_code(&stderr)?;
    }
    assert_redacted_diagnostic(&stderr, &stdout, &limit)?;
    ensure!(
        !workspace.path().join("build.ninja").exists(),
        "delayed-expansion failure must precede generated output"
    );
    Ok(())
}

/// An expansion equal to the ceiling is admitted and generates output.
#[test]
fn delayed_path_expansion_at_the_exact_ceiling_generates_output() -> Result<()> {
    let workspace = tempdir().context("create exact-ceiling workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        delayed_expansion_manifest(),
    )?;
    let output = cargo_bin_cmd!("netsuke")
        .current_dir(workspace.path())
        .env_clear()
        .args([
            "--config",
            "operator.toml",
            "--locale",
            "en-US",
            "--manifest-rendered-manifest-bytes",
            &host_expansion_bytes().to_string(),
            "generate",
            "--output",
            "build.ninja",
        ])
        .output()
        .context("run generate at the exact delayed-expansion ceiling")?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    ensure!(
        output.status.success(),
        "an expansion equal to the ceiling must generate output: {stderr}"
    );
    let ninja = test_fs::read_to_string(workspace.path().join("build.ninja"))
        .context("read the admitted Ninja bundle")?;
    ensure!(
        ninja.contains(DELAYED_INPUT_PREFIX),
        "the admitted recipe must carry its expanded input path: {ninja}"
    );
    Ok(())
}

/// Assert one graph-validating query refuses an over-budget expansion.
fn assert_query_rejects_over_budget(subcommand: &[&str], use_flag: bool, json: bool) -> Result<()> {
    let limit = host_expansion_bytes() - 1;
    let outcome = run_query(QueryRun {
        manifest: &query_expansion_manifest(),
        subcommand,
        use_flag,
        limit,
        json,
    })?;
    assert_query_budget_failure(&outcome, limit, json)
}

/// `help targets` charges delayed expansion from the effective budget.
#[rstest]
#[case::cli_flag_human(true, false)]
#[case::environment_human(false, false)]
#[case::cli_flag_json(true, true)]
#[case::environment_json(false, true)]
fn help_targets_enforces_delayed_expansion_before_listing(
    #[case] use_flag: bool,
    #[case] json: bool,
) -> Result<()> {
    assert_query_rejects_over_budget(&["help", "targets"], use_flag, json)
}

/// `netsuke check` charges delayed expansion from the effective budget.
#[cfg(feature = "lint")]
#[rstest]
#[case::cli_flag_human(true, false)]
#[case::environment_human(false, false)]
#[case::cli_flag_json(true, true)]
#[case::environment_json(false, true)]
fn check_enforces_delayed_expansion_before_analysis(
    #[case] use_flag: bool,
    #[case] json: bool,
) -> Result<()> {
    assert_query_rejects_over_budget(&["check"], use_flag, json)
}

/// `help targets` admits an expansion equal to the ceiling and lists the target.
#[test]
fn help_targets_admits_the_exact_ceiling() -> Result<()> {
    let outcome = run_query(QueryRun {
        manifest: &query_expansion_manifest(),
        subcommand: &["help", "targets"],
        use_flag: true,
        limit: host_expansion_bytes(),
        json: false,
    })?;
    ensure!(
        outcome.success,
        "an expansion equal to the ceiling must list targets: {}",
        outcome.stderr
    );
    ensure!(
        outcome.stdout.contains("out.txt"),
        "the admitted catalogue must list the target: {}",
        outcome.stdout
    );
    Ok(())
}

/// `netsuke check` admits an expansion equal to the ceiling.
#[cfg(feature = "lint")]
#[test]
fn check_admits_the_exact_ceiling() -> Result<()> {
    let outcome = run_query(QueryRun {
        manifest: &query_expansion_manifest(),
        subcommand: &["check"],
        use_flag: true,
        limit: host_expansion_bytes(),
        json: false,
    })?;
    ensure!(
        outcome.success,
        "an expansion equal to the ceiling must pass check: {}",
        outcome.stderr
    );
    Ok(())
}
