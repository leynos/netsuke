//! End-to-end coverage for localized rejection diagnostics.
//!
//! The French interpolation case drives the real binary in human and JSON
//! modes. It proves the selected locale reaches the nested rejection cause
//! while the rejected command and the resolved environment value stay out of
//! every captured stream. Snapshots pin the exact wording each transport
//! emits; the semantic assertions stay beside them so a churning snapshot
//! cannot hide a lost redaction guarantee.
//!
//! The backtick rejection is decided on the POSIX shell path, so the module is
//! compiled only on Unix hosts.

use super::create_netsuke_command;
use super::runner_diagnostics::{first_json_diagnostic, flatten_localized_text};
use anyhow::{Context, Result, ensure};
use insta::Settings;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::{TempDir, tempdir};
use test_support::fluent::normalize_fluent_isolates;

/// Render an invalid recipe after resolving a permitted secret in a child.
///
/// The caller keeps the returned workspace alive while it normalizes the
/// captured output. All environment changes belong to that child and never
/// affect the test harness.
///
/// # Errors
///
/// Return an error if staging the manifest or executing Netsuke fails.
fn localized_interpolation_rejection(json: bool) -> Result<(TempDir, std::process::Output)> {
    let temp = tempdir().context("create localized interpolation workspace")?;
    let manifest = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: hello\n",
        "    command: \"echo {{ env('NETSUKE_SECRET_VALUE') }} `\"\n",
    );
    fs::write(temp.path().join("Netsukefile"), manifest)
        .context("write localized interpolation manifest")?;
    let mut command = create_netsuke_command(temp.path());
    command
        .env("NETSUKE_SECRET_VALUE", "netsuke-localized-secret-1178")
        .env("NO_COLOR", "1")
        .args([
            "--locale",
            "fr",
            "--color",
            "never",
            "--emoji",
            "never",
            "--progress",
            "never",
        ]);
    if json {
        command.arg("--json");
    }
    let output = command
        .arg("generate")
        .output()
        .context("run French rejection")?;
    Ok((temp, output))
}

/// Replace the temporary workspace path with a stable placeholder.
fn redact_workspace(workspace: &Path, text: &str) -> String {
    text.replace(&workspace.to_string_lossy().into_owned(), "<WORKSPACE>")
}

/// Normalize the human French diagnostic for snapshotting.
///
/// The runner's tracing preface carries a timestamp, so that line is removed
/// rather than redacted; the diagnostic beneath it is the output under test.
fn normalized_human_rejection(workspace: &Path, stderr: &str) -> String {
    let without_log = normalize_fluent_isolates(stderr)
        .lines()
        .filter(|line| !line.contains("ERROR netsuke::human_diagnostics: runner failed"))
        .collect::<Vec<_>>()
        .join("\n");
    redact_workspace(workspace, &without_log)
}

/// Normalize the JSON French diagnostic for snapshotting.
///
/// The generator version changes with every release, so it is replaced with a
/// placeholder; the rest of the document, with any workspace path redacted, is
/// snapshotted as the transport emitted it.
///
/// # Errors
///
/// Return an error if the redacted text is not one JSON document or the
/// document omits the generator version.
fn normalized_json_rejection(workspace: &Path, stderr: &str) -> Result<String> {
    let redacted = redact_workspace(workspace, &normalize_fluent_isolates(stderr));
    let mut document: Value = serde_json::from_str(&redacted)
        .with_context(|| format!("redacted JSON must remain a document: {redacted}"))?;
    *document
        .pointer_mut("/generator/version")
        .context("the JSON rejection must carry the generator version")? =
        Value::String("[version]".to_owned());
    serde_json::to_string_pretty(&document).context("render the normalized French rejection JSON")
}

/// Snapshot `rendered` under the repository's snapshot directory.
fn assert_snapshot(name: &str, rendered: &str) {
    let mut settings = Settings::new();
    settings.set_snapshot_path(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots"));
    settings.bind(|| insta::assert_snapshot!(name, rendered));
}

/// Assert the selected transport names the French rejection cause.
///
/// # Errors
///
/// Return an error when the diagnostic omits the translated cause or does not
/// carry the JSON cause chain.
fn assert_translated_cause(json: bool, stderr: &str) -> Result<()> {
    let expected = "accent grave non apparié";
    if json {
        let diagnostic = first_json_diagnostic(stderr)?;
        let causes = diagnostic
            .get("causes")
            .and_then(Value::as_array)
            .context("the JSON rejection must carry its cause chain")?;
        ensure!(
            causes
                .iter()
                .filter_map(Value::as_str)
                .any(|cause| cause.contains(expected)),
            "the JSON causes must name the French rejection: {stderr}"
        );
    } else {
        ensure!(
            flatten_localized_text(stderr).contains(expected),
            "the human diagnostic must name the French rejection: {stderr}"
        );
    }
    Ok(())
}

/// Assert neither captured stream repeats the recipe, variable, or secret.
///
/// # Errors
///
/// Return an error naming the first forbidden fragment that survives.
fn assert_redacted(stdout: &str, stderr: &str) -> Result<()> {
    for captured in [stdout, stderr] {
        for forbidden in [
            "netsuke-localized-secret-1178",
            "echo netsuke-localized-secret-1178 `",
            "env('NETSUKE_SECRET_VALUE')",
            "NETSUKE_SECRET_VALUE",
            "unmatched backtick",
        ] {
            ensure!(
                !captured.contains(forbidden),
                "captured output must omit {forbidden:?}: {captured}"
            );
        }
    }
    Ok(())
}

/// Translate the cause without disclosing the command or its resolved secret.
///
/// The French catalogue is the evidence that the nested cause uses the outer
/// localizer rather than an English fallback. Both transports are snapshotted
/// after redaction, and neither captured stream may repeat the recipe.
#[rstest::rstest]
#[case::human(false)]
#[case::json(true)]
fn french_interpolation_rejection_translates_the_cause_without_secrets(
    #[case] json: bool,
) -> Result<()> {
    let (workspace, output) = localized_interpolation_rejection(json)?;
    ensure!(
        !output.status.success(),
        "the resolved recipe must fail interpolation: {:?}",
        output.status
    );
    let stderr = String::from_utf8(output.stderr).context("diagnostic stderr is UTF-8")?;
    let stdout = String::from_utf8(output.stdout).context("diagnostic stdout is UTF-8")?;

    assert_translated_cause(json, &stderr)?;
    assert_redacted(&stdout, &stderr)?;

    let (snapshot_name, snapshot) = if json {
        (
            "french_interpolation_rejection_json",
            normalized_json_rejection(workspace.path(), &stderr)?,
        )
    } else {
        (
            "french_interpolation_rejection_human",
            normalized_human_rejection(workspace.path(), &stderr),
        )
    };
    assert_snapshot(snapshot_name, &snapshot);
    Ok(())
}
