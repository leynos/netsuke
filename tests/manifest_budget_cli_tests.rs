//! Exercise operator manifest budgets through the real command-line binary.

use anyhow::{Context, Result, ensure};
use assert_cmd::cargo::cargo_bin_cmd;
use rstest::rstest;
use tempfile::tempdir;
use test_support::{fluent::normalize_fluent_isolates, fs as test_fs};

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
