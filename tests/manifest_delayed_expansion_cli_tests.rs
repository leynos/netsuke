//! Exercise delayed path-placeholder expansion through the real binary.

use anyhow::{Context, Result, ensure};
use assert_cmd::{Command, cargo::cargo_bin_cmd};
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
    let padding = DELAYED_INPUT_BYTES - DELAYED_INPUT_PREFIX.len();
    let input = format!("{DELAYED_INPUT_PREFIX}{}", "a".repeat(padding));
    let marker = "{{ ins }}";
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
