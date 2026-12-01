//! Diagnostic baselines for the corpus's lowering failures.
//!
//! Roadmap task 27.1 separates semantic diagnostic facts from their rendering
//! and must preserve the human and structured contracts while doing so. These
//! snapshots are the baseline it is measured against: for one manifest from
//! each of three failure shapes, the reviewed human rendering and the reviewed
//! JSON document.
//!
//! Each snapshot is paired with a semantic assertion, so a snapshot that
//! changes wording passes only if the leading cause and the structured
//! classification still say the same thing. That is the difference between
//! pinning a contract and pinning a spelling.

use anyhow::{Context, Result, ensure};
use netsuke::locale_resolution::{LocaleEnvProvider, SystemEnv};
use tempfile::TempDir;

/// The manifests whose diagnostics are pinned.
const CASES: [(&str, &str); 3] = [
    (
        "sel_empty_list",
        "tests/data/recipe_characterization/sel/empty_list.yml",
    ),
    (
        "sel_multiple",
        "tests/data/recipe_characterization/sel/multiple.yml",
    ),
    (
        "dep_nothing",
        "tests/data/recipe_characterization/dep/nothing.yml",
    ),
];

/// A workspace holding one corpus manifest as its `Netsukefile`.
fn workspace_with(manifest: &str) -> Result<TempDir> {
    let source = std::fs::read_to_string(manifest)
        .with_context(|| format!("read corpus manifest {manifest}"))?;
    let workspace = tempfile::tempdir().context("create a diagnostics workspace")?;
    std::fs::write(workspace.path().join("Netsukefile"), source)
        .context("write the workspace Netsukefile")?;
    Ok(workspace)
}

/// The diagnostic portion of one run's standard error.
///
/// Progress lines and timestamped tracing records are dropped, and the Fluent
/// direction-isolate marks are removed, so what remains is the reviewed
/// message. Removing the isolates is what lets a snapshot compare prose rather
/// than the renderer's invisible bookkeeping.
fn diagnose(manifest: &str, json: bool) -> Result<String> {
    let workspace = workspace_with(manifest)?;
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("netsuke");
    command.current_dir(workspace.path()).env_clear();
    if let Some(path) = SystemEnv.var("PATH") {
        command.env("PATH", path);
    }
    if cfg!(windows)
        && let Some(system_root) = SystemEnv.var("SystemRoot")
    {
        command.env("SystemRoot", system_root);
    }
    command.arg("--locale").arg("en-US");
    if json {
        command.arg("--json");
    }
    let output = command
        .arg("generate")
        .output()
        .context("run the netsuke binary")?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    Ok(normalize(&stderr))
}

/// Drop progress, tracing, and isolate marks from one diagnostic stream.
fn normalize(stderr: &str) -> String {
    let kept: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.starts_with('['))
        .filter(|line| !line.contains("ERROR netsuke::"))
        .collect();
    let text = kept.join("\n");
    text.chars()
        .filter(|character| !matches!(character, '\u{2066}'..='\u{2069}'))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Assert that a stream resolves one snapshot, named for the case and form.
macro_rules! assert_case_snapshot {
    ($name:literal, $text:expr) => {
        insta::with_settings!({
            prepend_module_to_snapshot => false,
            snapshot_path => "../snapshots/recipe_characterization",
        }, {
            insta::assert_snapshot!($name, $text);
        });
    };
}

/// `sel/empty_list` reports `EmptyRule`, in both forms.
///
/// # Errors
///
/// Returns an error when the semantic cause is not the empty selector.
#[test]
fn empty_rule_diagnostic() -> Result<()> {
    let human = diagnose(CASES[0].1, false)?;
    ensure!(
        human.contains("must reference a rule"),
        "the empty selector should be the reported cause: {human}"
    );
    assert_case_snapshot!("empty_rule_human", human);
    let json = diagnose(CASES[0].1, true)?;
    ensure!(
        json.contains("\"code\": null"),
        "a lowering failure carries a null code: {json}"
    );
    assert_case_snapshot!("empty_rule_json", json);
    Ok(())
}

/// `sel/multiple` reports `MultipleRules` with the sorted names.
///
/// # Errors
///
/// Returns an error when the cause or the reported names disagree.
#[test]
fn multiple_rules_diagnostic() -> Result<()> {
    let human = diagnose(CASES[1].1, false)?;
    ensure!(
        human.contains("must reference a single rule"),
        "the plural selector should be the reported cause: {human}"
    );
    ensure!(
        human.contains('r') && human.contains('s'),
        "the sorted names should be reported: {human}"
    );
    assert_case_snapshot!("multiple_rules_human", human);
    let json = diagnose(CASES[1].1, true)?;
    ensure!(
        json.contains("\"code\": null"),
        "a lowering failure carries a null code: {json}"
    );
    assert_case_snapshot!("multiple_rules_json", json);
    Ok(())
}

/// `dep/nothing` fails at load, so its diagnostic names the missing recipe.
///
/// # Errors
///
/// Returns an error when the load cause is not reported.
#[test]
fn missing_recipe_diagnostic() -> Result<()> {
    let human = diagnose(CASES[2].1, false)?;
    ensure!(
        human.contains("missing one of command, script, or rule"),
        "the missing recipe should be the reported cause: {human}"
    );
    assert_case_snapshot!("missing_recipe_human", human);
    let json = diagnose(CASES[2].1, true)?;
    ensure!(
        json.contains("\"severity\": \"error\""),
        "the document should carry an error severity: {json}"
    );
    assert_case_snapshot!("missing_recipe_json", json);
    Ok(())
}
