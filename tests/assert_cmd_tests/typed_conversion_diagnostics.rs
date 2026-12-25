//! End-to-end bounds and localization for typed manifest conversion failures.
//!
//! Each case drives the real binary, so the manifest passes through the
//! production loader and both diagnostic renderers. Serde quotes an unknown
//! field name in its own message, which makes that key hostile input to the
//! structure message and to the cause chain alike.

use super::create_netsuke_command;
use super::runner_diagnostics::{first_json_diagnostic, flatten_localized_text};
use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_json::Value;
use std::fs;
use tempfile::tempdir;
use test_support::fluent::normalize_fluent_isolates;

/// Text only the French empty-command-list message carries.
const FRENCH_EMPTY_LIST: &str = "ne doit pas être vide";

/// Run `generate` on `body` and return the failing run's stderr.
///
/// # Errors
///
/// Return an error if the run cannot be staged or started, or if it succeeds.
fn rejected_stderr(body: &str, locale: &str, json: bool) -> Result<String> {
    let workspace = tempdir().context("create typed-conversion workspace")?;
    let manifest = format!("netsuke_version: \"1.0.0\"\n{body}\n");
    fs::write(workspace.path().join("Netsukefile"), manifest)
        .context("write typed-conversion manifest")?;
    let mut command = create_netsuke_command(workspace.path());
    command.args(["--locale", locale, "--color", "never", "--emoji", "never"]);
    command.args(["--progress", "never"]);
    if json {
        command.arg("--json");
    }
    let output = command
        .arg("generate")
        .output()
        .context("run generate on a rejected manifest")?;
    ensure!(!output.status.success(), "the manifest must be rejected");
    let stderr = String::from_utf8(output.stderr).context("stderr should be UTF-8")?;
    Ok(normalize_fluent_isolates(&stderr))
}

/// Return every text a reader is shown: the message and causes, or all stderr.
///
/// # Errors
///
/// Return an error when the JSON document lacks its cause chain.
fn visible_texts(stderr: &str, json: bool) -> Result<Vec<String>> {
    if !json {
        // Drop the cause-chain gutter so wrapped sentences read as one.
        let unwrapped: Vec<&str> = stderr
            .lines()
            .map(|line| line.trim_start_matches([' ', '|', '│']))
            .collect();
        return Ok(vec![flatten_localized_text(&unwrapped.join("\n"))]);
    }
    let diagnostic = first_json_diagnostic(stderr)?;
    let causes = diagnostic
        .get("causes")
        .and_then(Value::as_array)
        .context("the rejection must carry its cause chain")?;
    Ok(causes
        .iter()
        .chain(diagnostic.get("message"))
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect())
}

/// Bound an unknown field name everywhere it would be quoted.
///
/// The key ends in a sentinel that only an unbounded rendering can reach.
#[rstest]
#[case::top_level_human("", false)]
#[case::top_level_json("", true)]
#[case::target_human("targets:\n  - name: hello\n    command: echo\n    ", false)]
#[case::target_json("targets:\n  - name: hello\n    command: echo\n    ", true)]
fn long_unknown_key_is_bounded(#[case] prefix: &str, #[case] json: bool) -> Result<()> {
    let key = format!("{}SENTINEL", "k".repeat(600));
    let suffix = if prefix.is_empty() {
        "\ntargets: []"
    } else {
        ""
    };
    let stderr = rejected_stderr(&format!("{prefix}{key}: 1{suffix}"), "en-US", json)?;
    for text in visible_texts(&stderr, json)? {
        let joined: String = text.chars().filter(char::is_ascii_alphanumeric).collect();
        ensure!(!joined.contains("SENTINEL"), "unbounded key in {text}");
        ensure!(
            !joined.contains(&"k".repeat(300)),
            "unbounded key in {text}"
        );
    }
    ensure!(stderr.contains('…'), "truncation is unmarked: {stderr}");
    Ok(())
}

/// Show terminal controls in an unknown field name as visible escapes.
#[rstest]
#[case::human(false)]
#[case::json(true)]
fn unknown_key_controls_are_escaped(#[case] json: bool) -> Result<()> {
    let body = "targets: []\n\"a\\eb\\u202Ec\\nd\": 1";
    let stderr = rejected_stderr(body, "en-US", json)?;
    let texts = visible_texts(&stderr, json)?;
    for text in &texts {
        ensure!(
            !text.contains(['\u{1b}', '\u{202e}']) && !text.contains("c\nd"),
            "raw terminal control in {text:?}"
        );
    }
    ensure!(
        !stderr.contains(['\u{1b}', '\u{202e}']),
        "raw control: {stderr:?}"
    );
    ensure!(
        texts
            .iter()
            .any(|text| text.contains(r"a\u{1b}b\u{202e}c\nd")),
        "the escaped key must be shown: {texts:?}"
    );
    Ok(())
}

/// Show a localized recipe cause without the English schema text beside it.
#[rstest]
#[case::human(false)]
#[case::json(true)]
fn french_recipe_cause_has_no_english_duplicate(#[case] json: bool) -> Result<()> {
    let body = "targets:\n  - name: hello\n    command: []";
    let stderr = rejected_stderr(body, "fr", json)?;
    let texts = visible_texts(&stderr, json)?;
    ensure!(
        texts
            .iter()
            .all(|text| !text.contains("command list must not be empty")),
        "untranslated cause in {texts:?}"
    );
    // Once in the structure message and once as its cause.
    let translated: usize = texts
        .iter()
        .map(|text| text.matches(FRENCH_EMPTY_LIST).count())
        .sum();
    ensure!(
        translated == 2,
        "expected the translated cause in {texts:?}"
    );
    Ok(())
}
