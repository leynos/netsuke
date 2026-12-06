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
    let source = crate::files::read_repo_file(manifest)?;
    let workspace = tempfile::tempdir().context("create a diagnostics workspace")?;
    let dir = crate::files::open_dir(workspace.path())?;
    crate::files::write_file(&dir, "Netsukefile", &source)?;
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

/// Assert that a JSON document's diagnostic causes carry `expected`.
///
/// The document is parsed rather than searched as text, and the cause list is
/// checked separately from the snapshot, so exchanging two scenarios' causes
/// fails even after a snapshot is accepted.
fn ensure_cause(json: &str, expected: &str) -> Result<()> {
    let document: serde_json::Value =
        serde_json::from_str(json).context("the JSON diagnostic should parse")?;
    let causes = document
        .get("diagnostics")
        .and_then(|diagnostics| diagnostics.get(0))
        .and_then(|diagnostic| diagnostic.get("causes"))
        .and_then(serde_json::Value::as_array)
        .context("the document should carry a cause list")?;
    let joined = causes
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    ensure!(
        joined.contains(expected),
        "the causes should state {expected:?}: {joined}"
    );
    Ok(())
}

/// Assert that a stream resolves one snapshot, named for the case and form.
///
/// The JSON form binds the shared generator-version redaction, so its
/// `"version"` reads `[version]` and survives a release bump. Every other field
/// stays visible, which is what keeps the snapshot sensitive to a changed
/// document rather than only to a changed version.
macro_rules! assert_case_snapshot {
    ($name:expr, $text:expr) => {
        insta::with_settings!({
            prepend_module_to_snapshot => false,
            snapshot_path => "../snapshots/recipe_characterization",
        }, {
            insta::assert_snapshot!($name, $text);
        });
    };
    (json, $name:expr, $text:expr) => {
        insta::with_settings!({
            prepend_module_to_snapshot => false,
            snapshot_path => "../snapshots/recipe_characterization",
            filters => vec![(
                test_support::generator_version::GENERATOR_VERSION_PATTERN,
                test_support::generator_version::GENERATOR_VERSION_REPLACEMENT,
            )],
        }, {
            insta::assert_snapshot!($name, $text);
        });
    };
}

/// The human and JSON baselines one case must produce.
struct Baseline {
    /// The corpus manifest the baseline describes.
    manifest: &'static str,
    /// The phrase the human rendering must carry.
    human_cause: &'static str,
    /// The phrase the structured causes must carry.
    json_cause: &'static str,
    /// Whether a lowering failure (null code) or a load failure (error
    /// severity) is expected.
    lowers: bool,
    /// The snapshot names for the human and JSON forms.
    snapshots: (&'static str, &'static str),
}

/// Assert one case's baselines and resolve its snapshots.
///
/// Every case differs only in its manifest, its expected cause, and its
/// snapshot names, so they share one body: a case that stopped asserting one
/// of the three contract halves would otherwise pass unnoticed.
fn check_baseline(baseline: &Baseline) -> Result<()> {
    let human = diagnose(baseline.manifest, false)?;
    ensure!(
        human.contains(baseline.human_cause),
        "the human rendering should state {:?}: {human}",
        baseline.human_cause
    );
    assert_case_snapshot!(baseline.snapshots.0, human);
    let json = diagnose(baseline.manifest, true)?;
    if baseline.lowers {
        ensure!(
            json.contains("\"code\": null"),
            "a lowering failure carries a null code: {json}"
        );
    } else {
        ensure!(
            json.contains("\"severity\": \"error\""),
            "the document should carry an error severity: {json}"
        );
    }
    ensure_cause(&json, baseline.json_cause)?;
    assert_case_snapshot!(json, baseline.snapshots.1, json);
    Ok(())
}

/// `sel/empty_list` reports `EmptyRule`, in both forms.
///
/// # Errors
///
/// Returns an error when the semantic cause is not the empty selector.
#[test]
fn empty_rule_diagnostic() -> Result<()> {
    check_baseline(&Baseline {
        manifest: CASES[0].1,
        human_cause: "must reference a rule",
        json_cause: "must reference a rule",
        lowers: true,
        snapshots: ("empty_rule_human", "empty_rule_json"),
    })
}

/// `sel/multiple` reports `MultipleRules` with the sorted names.
///
/// # Errors
///
/// Returns an error when the cause or the reported names disagree.
#[test]
fn multiple_rules_diagnostic() -> Result<()> {
    // The rendered list is `["r", "s"]`; asserting the whole ordered list
    // fails on a missing or transposed name, which two substring checks would
    // not.
    let human = diagnose(CASES[1].1, false)?;
    ensure!(
        human.contains("[\"r\", \"s\"]"),
        "the sorted names should be reported as [\"r\", \"s\"]: {human}"
    );
    check_baseline(&Baseline {
        manifest: CASES[1].1,
        human_cause: "must reference a single rule",
        json_cause: "must reference a single rule",
        lowers: true,
        snapshots: ("multiple_rules_human", "multiple_rules_json"),
    })
}

/// `dep/nothing` fails at load, so its diagnostic names the missing recipe.
///
/// # Errors
///
/// Returns an error when the load cause is not reported.
#[test]
fn missing_recipe_diagnostic() -> Result<()> {
    check_baseline(&Baseline {
        manifest: CASES[2].1,
        human_cause: "missing one of command, script, or rule",
        json_cause: "missing one of command, script, or rule",
        lowers: false,
        snapshots: ("missing_recipe_human", "missing_recipe_json"),
    })
}
