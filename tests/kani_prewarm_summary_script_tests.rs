//! Behavioural tests for the Kani prewarm summary script.
//!
//! The Make harness proves the recipe survives a real `make`; these tests
//! drive `scripts/kani-prewarm-summary.sh` directly at its own boundary. They
//! cover the branches the recipe cannot cheaply produce: a record that
//! disagrees with Nextest's status, a running record with a zero status, the
//! `already-warm` and `no-progress-observed` observations, and the parser's
//! schema and JSON-type rejection.

#![cfg(all(unix, target_os = "linux"))]

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use serde_json::{Value, json};
use test_support::build_tools::Sandbox;

/// The repository root, which is the working directory the Make recipe uses.
fn repository_root() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A valid record with finished, successful, compiling fields.
///
/// Tests clone this and replace only the fields whose branch they exercise.
/// The timestamps are current so a running record does not trip the staleness
/// check.
fn base_record() -> Result<Value> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .context("read the clock")?
        .as_secs();
    Ok(json!({
        "schema": "netsuke.kani-prewarm/1",
        "phase": "finished",
        "outcome": "success",
        "classification": "compiling",
        "pid": 4242,
        "started_unix_seconds": now.saturating_sub(12),
        "updated_unix_seconds": now,
        "elapsed_seconds": 12,
        "exit_status": 0,
        "admission_wait_events": 0,
        "peak_queue_depth": null,
        "package_cache_lock_waits": 0,
        "compiling_lines": 372,
        "oversized_lines": 0,
        "artefacts_baseline": 0,
        "artefacts_observed": 300,
        "artefacts_completed": 300,
        "artefacts_complete": true,
    }))
}

/// Replace one top-level field in a record.
fn set(record: &mut Value, key: &str, value: Value) {
    record
        .as_object_mut()
        .expect("a record is a JSON object")
        .insert(key.to_owned(), value);
}

/// Build a sandbox and write `record` into its home.
fn sandbox_with_record(record: &str) -> Result<(Sandbox, Utf8PathBuf)> {
    let sandbox = Sandbox::new()?;
    let directory = Dir::open_ambient_dir(sandbox.home(), ambient_authority())
        .context("open the sandbox home")?;
    directory
        .write("record.json", record)
        .context("write the fixture record")?;
    let path = sandbox.home().join("record.json");
    Ok((sandbox, path))
}

/// Run the summary script with the sandbox as its entire environment.
fn run_summary(sandbox: &Sandbox, record: &Utf8Path, status: &str) -> Result<String> {
    let output = std::process::Command::new(sandbox.bin().join("sh"))
        .current_dir(repository_root())
        .env_clear()
        .env("PATH", sandbox.bin().as_std_path())
        .env("HOME", sandbox.home().as_std_path())
        .arg("scripts/kani-prewarm-summary.sh")
        .arg(record.as_str())
        .arg(status)
        .output()
        .context("run the prewarm summary script")?;
    ensure!(
        output.status.success(),
        "the summary script must always exit zero, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

/// Run the summary against `record` and return its output.
fn summarise(record: &Value, status: &str) -> Result<String> {
    let text = serde_json::to_string_pretty(record).context("render the fixture record")?;
    let (sandbox, path) = sandbox_with_record(&text)?;
    run_summary(&sandbox, &path, status)
}

#[test]
fn a_success_record_with_a_failing_status_is_unknown() -> Result<()> {
    let mut record = base_record()?;
    set(&mut record, "outcome", json!("success"));

    let text = summarise(&record, "100")?;

    ensure!(
        text.contains("classification=unknown recorded_classification=compiling"),
        "a success record with status 100 must be unknown, got: {text}"
    );
    ensure!(
        text.contains("note=record-and-nextest-status-disagree"),
        "the summary must name the disagreement, got: {text}"
    );
    Ok(())
}

#[test]
fn a_failure_record_with_a_zero_status_is_unknown() -> Result<()> {
    let mut record = base_record()?;
    set(&mut record, "outcome", json!("failure"));
    set(&mut record, "classification", json!("admission-starved"));
    set(&mut record, "compiling_lines", json!(0));
    set(&mut record, "artefacts_observed", json!(0));
    set(&mut record, "artefacts_completed", json!(0));

    let text = summarise(&record, "0")?;

    ensure!(
        text.contains("classification=unknown recorded_classification=admission-starved"),
        "a failure record with status 0 must be unknown, got: {text}"
    );
    ensure!(
        text.contains("note=record-and-nextest-status-disagree"),
        "the summary must name the disagreement, got: {text}"
    );
    Ok(())
}

#[test]
fn a_running_record_with_a_zero_status_is_unknown() -> Result<()> {
    let mut record = base_record()?;
    set(&mut record, "phase", json!("running"));
    set(&mut record, "outcome", Value::Null);
    set(&mut record, "classification", json!("admission-starved"));
    set(&mut record, "exit_status", Value::Null);
    set(&mut record, "compiling_lines", json!(0));
    set(&mut record, "artefacts_observed", json!(0));
    set(&mut record, "artefacts_completed", json!(0));

    let text = summarise(&record, "0")?;

    ensure!(
        text.contains("classification=unknown recorded_classification=admission-starved"),
        "an unfinished record with status 0 must be unknown, got: {text}"
    );
    Ok(())
}

#[test]
fn a_warm_successful_record_observes_already_warm() -> Result<()> {
    let mut record = base_record()?;
    set(&mut record, "classification", json!("already-warm"));
    set(&mut record, "compiling_lines", json!(0));
    set(&mut record, "artefacts_observed", json!(300));
    set(&mut record, "artefacts_completed", json!(0));

    let text = summarise(&record, "0")?;

    ensure!(
        text.contains("observation=already-warm"),
        "a successful run with no progress must be already-warm, got: {text}"
    );
    Ok(())
}

#[test]
fn a_failure_without_waits_observes_no_progress() -> Result<()> {
    let mut record = base_record()?;
    set(&mut record, "outcome", json!("failure"));
    set(&mut record, "classification", json!("no-progress-observed"));
    set(&mut record, "compiling_lines", json!(0));
    set(&mut record, "artefacts_observed", json!(300));
    set(&mut record, "artefacts_completed", json!(0));

    let text = summarise(&record, "100")?;

    ensure!(
        text.contains("observation=no-progress-observed"),
        "a failure with no waits must be inconclusive, got: {text}"
    );
    Ok(())
}

/// Require the summary to reject `record` as malformed.
fn assert_malformed(record: &Value) -> Result<()> {
    let text = summarise(record, "100")?;
    ensure!(
        text.contains("record=unavailable reason=malformed"),
        "a record with an invalid field must be malformed, got: {text}"
    );
    Ok(())
}

#[test]
fn a_wrong_schema_is_malformed() -> Result<()> {
    let mut record = base_record()?;
    set(&mut record, "schema", json!("netsuke.kani-prewarm/2"));
    assert_malformed(&record)
}

#[test]
fn a_quoted_number_is_malformed() -> Result<()> {
    let mut record = base_record()?;
    set(&mut record, "compiling_lines", json!("0"));
    assert_malformed(&record)
}

#[test]
fn a_missing_record_is_unavailable() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let missing = sandbox.home().join("absent.json");

    let text = run_summary(&sandbox, &missing, "100")?;

    ensure!(
        text.contains("record=unavailable reason=missing"),
        "a missing record must be unavailable, got: {text}"
    );
    Ok(())
}
