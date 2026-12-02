//! Exercise operator manifest budgets through the real command-line binary.

use anyhow::{Context, Result, ensure};
use assert_cmd::cargo::cargo_bin_cmd;
use rstest::rstest;
use tempfile::tempdir;
use test_support::{fluent::normalize_fluent_isolates, fs as test_fs};

/// Path prefix used to make delayed expansion much larger than its marker.
const DELAYED_INPUT_PREFIX: &str = "secret-input-";

/// Exact byte length of the delayed-expansion input path.
const DELAYED_INPUT_BYTES: usize = 100;

/// Number of `{{ ins }}` markers repeated in the delayed recipe.
const DELAYED_MARKERS: usize = 4;

/// Aggregate binding bytes the repeated markers expand to.
const DELAYED_EXPANSION_BYTES: usize = DELAYED_INPUT_BYTES * DELAYED_MARKERS;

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
            "    command: 'echo {markers}'\n",
        ),
        input = input,
        markers = std::iter::repeat_n(marker, DELAYED_MARKERS)
            .collect::<Vec<_>>()
            .join(" "),
    )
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
    let limit = (DELAYED_EXPANSION_BYTES - 1).to_string();
    let mut command = cargo_bin_cmd!("netsuke");
    command.current_dir(workspace.path()).env_clear().args([
        "--config",
        "operator.toml",
        "--locale",
        "en-US",
    ]);
    if use_flag {
        command.args(["--manifest-rendered-manifest-bytes", &limit]);
    } else {
        command.env("NETSUKE_MANIFEST_RENDERED_MANIFEST_BYTES", &limit);
    }
    if json {
        command.arg("--json");
    }
    let output = command
        .args(["generate", "--output", "build.ninja"])
        .output()
        .context("run generate with a delayed-expansion ceiling")?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    ensure!(
        !output.status.success(),
        "over-budget delayed expansion must fail"
    );
    if json {
        let document: serde_json::Value = serde_json::from_str(&stderr)
            .context("delayed-expansion diagnostic must be valid JSON")?;
        ensure!(
            document
                .pointer("/diagnostics/0/code")
                .and_then(serde_json::Value::as_str)
                == Some("netsuke::runner::manifest_budget_exceeded"),
            "delayed-expansion diagnostic must have a stable code: {stderr}"
        );
    }
    ensure!(
        stderr.contains("Manifest resource budget exhausted")
            && stderr.contains("graph_construction")
            && stderr.contains(&limit),
        "expected the localized delayed-expansion diagnostic: {stderr}"
    );
    ensure!(
        !stderr.contains(DELAYED_INPUT_PREFIX),
        "diagnostic leaked a path binding"
    );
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
            &DELAYED_EXPANSION_BYTES.to_string(),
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

#[rstest]
#[case::cli_flag_human(true, false)]
#[case::environment_human(false, false)]
#[case::cli_flag_json(true, true)]
#[case::environment_json(false, true)]
fn generate_enforces_operator_budget_before_writing_output(
    #[case] use_flag: bool,
    #[case] json: bool,
) -> Result<()> {
    let workspace = tempdir().context("create budget CLI workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        concat!(
            "netsuke_version: 1.0.0\n",
            "targets:\n",
            "  - name: limited\n",
            "    command: '{{ \"s3cr3t\" * 3 }}'\n",
        ),
    )?;
    let mut command = cargo_bin_cmd!("netsuke");
    command.current_dir(workspace.path()).env_clear().args([
        "--config",
        "operator.toml",
        "--locale",
        "en-US",
    ]);
    if use_flag {
        command.args(["--manifest-rendered-value-bytes", "16"]);
    } else {
        command.env("NETSUKE_MANIFEST_RENDERED_VALUE_BYTES", "16");
    }
    if json {
        command.arg("--json");
    }
    let output = command
        .args(["generate", "--output", "build.ninja"])
        .output()
        .context("run generate with a small operator budget")?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    ensure!(!output.status.success(), "over-budget generation must fail");
    if json {
        let document: serde_json::Value =
            serde_json::from_str(&stderr).context("budget diagnostic must be valid JSON")?;
        ensure!(
            document
                .pointer("/diagnostics/0/code")
                .and_then(serde_json::Value::as_str)
                == Some("netsuke::runner::manifest_budget_exceeded"),
            "budget diagnostic must have a stable code: {stderr}"
        );
    }
    ensure!(
        stderr.contains("Manifest resource budget exhausted")
            && stderr.contains("render")
            && stderr.contains("16"),
        "expected localized resource-limit diagnostic: {stderr}"
    );
    ensure!(
        !stderr.contains("s3cr3t"),
        "diagnostic leaked a template value"
    );
    ensure!(
        !workspace.path().join("build.ninja").exists(),
        "budget failure must precede generated output"
    );
    Ok(())
}

#[rstest]
#[case::generate(&["generate", "--output", "build.ninja"], Some("build.ninja"))]
#[case::help_targets(&["help", "targets"], None)]
fn expansion_byte_budget_is_enforced_before_output(
    #[case] command_args: &[&str],
    #[case] generated: Option<&str>,
) -> Result<()> {
    let workspace = tempdir().context("create expansion-budget CLI workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        format!(
            concat!(
                "netsuke_version: 1.0.0\n",
                "targets:\n",
                "  - name: 'limited-{{{{ item }}}}'\n",
                "    foreach: [one, two]\n",
                "    command: 'echo s3cr3t {}'\n",
            ),
            "x".repeat(4_096)
        ),
    )?;
    let output = cargo_bin_cmd!("netsuke")
        .current_dir(workspace.path())
        .env_clear()
        .args([
            "--config",
            "operator.toml",
            "--locale",
            "en-US",
            "--manifest-expanded-bytes",
            "1024",
            "--json",
        ])
        .args(command_args)
        .output()
        .context("run a command with a small expansion-byte budget")?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        !output.status.success(),
        "over-budget expansion must fail for {command_args:?}"
    );
    let document: serde_json::Value =
        serde_json::from_str(&stderr).context("expansion budget diagnostic must be valid JSON")?;
    ensure!(
        document
            .pointer("/diagnostics/0/code")
            .and_then(serde_json::Value::as_str)
            == Some("netsuke::runner::manifest_budget_exceeded"),
        "expansion budget diagnostic must have a stable code: {stderr}"
    );
    ensure!(
        stderr.contains("Manifest resource budget exhausted")
            && stderr.contains("expansion_aggregate")
            && stderr.contains("1024"),
        "expected the localized expansion diagnostic: {stderr}"
    );
    ensure!(
        !stderr.contains("s3cr3t") && !stdout.contains("s3cr3t"),
        "output leaked a recipe value"
    );
    if let Some(path) = generated {
        ensure!(
            !workspace.path().join(path).exists(),
            "budget failure must precede generated output"
        );
    }
    Ok(())
}

#[test]
fn one_entry_fits_the_allowance_that_refuses_repeated_entries() -> Result<()> {
    let workspace = tempdir().context("create single-entry workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        format!(
            concat!(
                "netsuke_version: 1.0.0\n",
                "targets:\n",
                "  - name: 'single-{{{{ item }}}}'\n",
                "    foreach: [1]\n",
                "    command: 'echo s3cr3t {}'\n",
            ),
            "x".repeat(300)
        ),
    )?;
    let output = cargo_bin_cmd!("netsuke")
        .current_dir(workspace.path())
        .env_clear()
        .args([
            "--config",
            "operator.toml",
            "--locale",
            "en-US",
            "--manifest-expanded-bytes",
            "2000",
            "--json",
            "generate",
            "--output",
            "build.ninja",
        ])
        .output()
        .context("run generate with one entry inside the allowance")?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    ensure!(
        output.status.success(),
        "one entry must fit the allowance that refuses eight: {stderr}"
    );
    ensure!(
        workspace.path().join("build.ninja").is_file(),
        "the admitted entry must generate output"
    );
    Ok(())
}

#[test]
fn aggregate_expansion_bytes_are_enforced_across_repeated_entries() -> Result<()> {
    let workspace = tempdir().context("create aggregate expansion workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        format!(
            concat!(
                "netsuke_version: 1.0.0\n",
                "targets:\n",
                "  - name: 'repeated-{{{{ item }}}}'\n",
                "    foreach: [1, 2, 3, 4, 5, 6, 7, 8]\n",
                "    command: 'echo s3cr3t {}'\n",
            ),
            "x".repeat(300)
        ),
    )?;
    let output = cargo_bin_cmd!("netsuke")
        .current_dir(workspace.path())
        .env_clear()
        .args([
            "--config",
            "operator.toml",
            "--locale",
            "en-US",
            "--manifest-expanded-bytes",
            "2000",
            "--json",
            "generate",
            "--output",
            "build.ninja",
        ])
        .output()
        .context("run generate with an allowance for only a few entries")?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        !output.status.success(),
        "the aggregate allowance must refuse repeated entries"
    );
    let document: serde_json::Value =
        serde_json::from_str(&stderr).context("aggregate budget diagnostic must be valid JSON")?;
    ensure!(
        document
            .pointer("/diagnostics/0/code")
            .and_then(serde_json::Value::as_str)
            == Some("netsuke::runner::manifest_budget_exceeded"),
        "aggregate budget diagnostic must have a stable code: {stderr}"
    );
    ensure!(
        stderr.contains("Manifest resource budget exhausted")
            && stderr.contains("expansion_aggregate")
            && stderr.contains("2000"),
        "expected the localized aggregate diagnostic: {stderr}"
    );
    ensure!(
        !stderr.contains("s3cr3t") && !stdout.contains("s3cr3t"),
        "output leaked a recipe value"
    );
    ensure!(
        !workspace.path().join("build.ninja").exists(),
        "aggregate budget failure must precede generated output"
    );
    Ok(())
}
