//! Behavioural tests for the Kani prewarm summary script.
//!
//! The Make harness proves the recipe survives a real `make`; these tests
//! drive the script directly, with the clock and status command injected.

#![cfg(all(unix, target_os = "linux"))]
mod summary_checks;
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use serde_json::{Value, json};
use test_support::build_tools::Sandbox;

/// The fixed clock used by the tests, in Unix seconds.
const FIXED_NOW: u64 = 1_700_000_000;
/// The `KANI_PREWARM_NOW` spelling of [`FIXED_NOW`].
const FIXED_NOW_TEXT: &str = "1700000000";

/// The repository root, which is the working directory the Make recipe uses.
fn repository_root() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A valid record with finished, successful, compiling fields.
///
/// Tests clone this and replace only the fields whose branch they exercise.
/// The timestamps are fixed so the staleness boundary is deterministic.
fn base_record() -> Value {
    json!({
        "schema": "netsuke.kani-prewarm/2",
        "phase": "finished",
        "outcome": "success",
        "classification": "compiling",
        "pid": 4242,
        "started_unix_seconds": FIXED_NOW - 12,
        "updated_unix_seconds": FIXED_NOW,
        "elapsed_seconds": 12,
        "exit_status": 0,
        "admission_wait_events": 0,
        "admission_waits_without_depth": 0,
        "peak_queue_depth": null,
        "package_cache_lock_waits": 0,
        "compiling_lines": 372,
        "oversized_lines": 0,
        "artefacts_baseline": 0,
        "artefacts_observed": 300,
        "artefacts_completed": 300,
        "seconds_since_last_artefact": 3,
        "artefacts_complete": true,
    })
}

/// Replace one top-level field in a record.
///
/// # Errors
///
/// Returns an error if `record` is not a JSON object.
fn set(record: &mut Value, key: &str, value: Value) -> Result<()> {
    let object = record
        .as_object_mut()
        .context("a fixture record is a JSON object")?;
    object.insert(key.to_owned(), value);
    Ok(())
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

/// A request to summarise one record.
struct SummaryRequest<'a> {
    /// The record value to render into the sandbox.
    record: &'a Value,
    /// Nextest's saved status.
    status: &'a str,
    /// The injected clock, or `None` for the system clock.
    now: Option<&'a str>,
}

/// One script invocation's paths and status.
struct Invocation<'a> {
    /// The record path the script reads.
    record: &'a Utf8Path,
    /// Nextest's saved status.
    status: &'a str,
    /// The injected clock, or `None` for the system clock.
    now: Option<&'a str>,
    /// The injected summary-time command, or `None` for the production probe.
    status_cmd: Option<&'a str>,
}

/// Run the summary script with the sandbox as its entire environment.
///
/// `Invocation::now` sets `KANI_PREWARM_NOW`; `None` leaves the script to read
/// the system clock, which the failed-clock test needs.
fn run_summary(sandbox: &Sandbox, invocation: &Invocation<'_>) -> Result<String> {
    let mut command = std::process::Command::new(sandbox.bin().join("sh"));
    command
        .current_dir(repository_root())
        .env_clear()
        .env("PATH", sandbox.bin().as_std_path())
        .env("HOME", sandbox.home().as_std_path());
    if let Some(now) = invocation.now {
        command.env("KANI_PREWARM_NOW", now);
    }
    if let Some(status_cmd) = invocation.status_cmd {
        command.env("KANI_PREWARM_STATUS_CMD", status_cmd);
    }
    let output = command
        .arg("scripts/kani-prewarm-summary.sh")
        .arg(invocation.record.as_str())
        .arg(invocation.status)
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

/// Run the summary against `request` and return its output.
fn summarise(request: &SummaryRequest<'_>) -> Result<String> {
    let text = serde_json::to_string_pretty(request.record).context("render the fixture record")?;
    let (sandbox, path) = sandbox_with_record(&text)?;
    run_summary(
        &sandbox,
        &Invocation {
            record: &path,
            status: request.status,
            now: request.now,
            status_cmd: None,
        },
    )
}

/// The fixed-clock request helper used by the example tests.
fn fixed<'a>(record: &'a Value, status: &'a str) -> SummaryRequest<'a> {
    SummaryRequest {
        record,
        status,
        now: Some(FIXED_NOW_TEXT),
    }
}

#[test]
fn a_success_record_with_a_failing_status_is_unknown() -> Result<()> {
    let mut record = base_record();
    set(&mut record, "outcome", json!("success"))?;

    let text = summarise(&fixed(&record, "100"))?;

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
fn a_failed_run_that_compiled_names_the_observation() -> Result<()> {
    let mut record = base_record();
    set(&mut record, "outcome", json!("failure"))?;
    set(&mut record, "exit_status", json!(100))?;

    let text = summarise(&fixed(&record, "100"))?;

    ensure!(
        text.contains("classification=compiling"),
        "a failed run with completed artefacts must stay compiling, got: {text}"
    );
    ensure!(
        text.contains("observation=compiling detail=compilation was observed before the run ended"),
        "the summary must report the compilation observed before the run ended, got: {text}"
    );
    Ok(())
}

#[test]
fn a_failure_record_with_a_zero_status_is_unknown() -> Result<()> {
    let mut record = base_record();
    set(&mut record, "outcome", json!("failure"))?;
    set(&mut record, "classification", json!("admission-starved"))?;
    set(&mut record, "compiling_lines", json!(0))?;
    set(&mut record, "artefacts_observed", json!(0))?;
    set(&mut record, "artefacts_completed", json!(0))?;

    let text = summarise(&fixed(&record, "0"))?;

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
    let mut record = base_record();
    set(&mut record, "phase", json!("running"))?;
    set(&mut record, "outcome", Value::Null)?;
    set(&mut record, "classification", json!("admission-starved"))?;
    set(&mut record, "exit_status", Value::Null)?;
    set(&mut record, "compiling_lines", json!(0))?;
    set(&mut record, "artefacts_observed", json!(0))?;
    set(&mut record, "artefacts_completed", json!(0))?;

    let text = summarise(&fixed(&record, "0"))?;

    ensure!(
        text.contains("classification=unknown recorded_classification=admission-starved"),
        "an unfinished record with status 0 must be unknown, got: {text}"
    );
    Ok(())
}

/// A finished record with no progress and one classification.
struct ObservationCase<'a> {
    /// The record's classification.
    classification: &'a str,
    /// The record's outcome when it differs from the base success.
    outcome: Option<&'a str>,
    /// Nextest's saved status.
    status: &'a str,
}

/// Summarise a no-progress finished record built from `case`.
fn observation_for(case: &ObservationCase<'_>) -> Result<String> {
    let mut record = base_record();
    if let Some(outcome) = case.outcome {
        set(&mut record, "outcome", json!(outcome))?;
    }
    set(&mut record, "classification", json!(case.classification))?;
    set(&mut record, "compiling_lines", json!(0))?;
    set(&mut record, "artefacts_observed", json!(300))?;
    set(&mut record, "artefacts_completed", json!(0))?;
    summarise(&fixed(&record, case.status))
}

#[test]
fn a_warm_successful_record_observes_already_warm() -> Result<()> {
    let text = observation_for(&ObservationCase {
        classification: "already-warm",
        outcome: None,
        status: "0",
    })?;

    ensure!(
        text.contains("observation=already-warm"),
        "a successful run with no progress must be already-warm, got: {text}"
    );
    Ok(())
}

#[test]
fn a_failure_without_waits_observes_no_progress() -> Result<()> {
    let text = observation_for(&ObservationCase {
        classification: "no-progress-observed",
        outcome: Some("failure"),
        status: "100",
    })?;

    ensure!(
        text.contains("observation=no-progress-observed"),
        "a failure with no waits must be inconclusive, got: {text}"
    );
    Ok(())
}

#[test]
fn a_missing_record_is_unavailable() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let missing = sandbox.home().join("absent.json");

    let text = run_summary(
        &sandbox,
        &Invocation {
            record: &missing,
            status: "100",
            now: Some(FIXED_NOW_TEXT),
            status_cmd: None,
        },
    )?;

    ensure!(
        text.contains("record=unavailable reason=missing"),
        "a missing record must be unavailable, got: {text}"
    );
    Ok(())
}

#[test]
fn the_staleness_boundary_is_exclusive_at_three_hundred_seconds() -> Result<()> {
    let mut record = base_record();
    set(&mut record, "phase", json!("running"))?;
    set(&mut record, "outcome", Value::Null)?;
    set(&mut record, "classification", json!("no-progress-observed"))?;
    set(&mut record, "exit_status", Value::Null)?;
    set(&mut record, "compiling_lines", json!(0))?;
    set(&mut record, "artefacts_observed", json!(0))?;
    set(&mut record, "artefacts_completed", json!(0))?;
    set(&mut record, "updated_unix_seconds", json!(FIXED_NOW - 300))?;

    let fresh = summarise(&fixed(&record, "100"))?;
    ensure!(
        fresh.contains("record=available"),
        "an age of exactly 300 s is inside the boundary, got: {fresh}"
    );

    let mut stale = record;
    set(&mut stale, "updated_unix_seconds", json!(FIXED_NOW - 301))?;
    let stale_text = summarise(&fixed(&stale, "100"))?;
    ensure!(
        stale_text.contains("record=unavailable reason=stale"),
        "an age of 301 s is stale, got: {stale_text}"
    );
    Ok(())
}

#[test]
fn a_failed_clock_read_is_reported() -> Result<()> {
    let mut record = base_record();
    set(&mut record, "phase", json!("running"))?;
    set(&mut record, "outcome", Value::Null)?;
    set(&mut record, "classification", json!("no-progress-observed"))?;
    set(&mut record, "exit_status", Value::Null)?;
    set(&mut record, "compiling_lines", json!(0))?;
    set(&mut record, "artefacts_observed", json!(0))?;
    set(&mut record, "artefacts_completed", json!(0))?;

    let fixture = serde_json::to_string_pretty(&record).context("render the fixture record")?;
    let (sandbox, path) = sandbox_with_record(&fixture)?;
    sandbox.write_fake(&sandbox.bin(), "date", "exit 1")?;

    let text = run_summary(
        &sandbox,
        &Invocation {
            record: &path,
            status: "100",
            now: None,
            status_cmd: None,
        },
    )?;

    ensure!(
        text.contains("record=unavailable reason=clock"),
        "a failed clock read must be reported, got: {text}"
    );
    Ok(())
}

#[test]
fn an_injected_status_command_supplies_the_snapshot() -> Result<()> {
    let fixture = serde_json::to_string_pretty(&base_record()).context("render fixture")?;
    let (sandbox, path) = sandbox_with_record(&fixture)?;
    sandbox.write_fake(
        &sandbox.bin(),
        "fake-status",
        "printf 'capacity 2, healthy\\n'",
    )?;
    let invocation = Invocation {
        record: &path,
        status: "0",
        now: Some(FIXED_NOW_TEXT),
        status_cmd: Some("fake-status"),
    };
    let text = run_summary(&sandbox, &invocation)?;
    ensure!(
        text.contains("build-limits[summary-time] capacity 2, healthy"),
        "the injected command must supply the snapshot, got: {text}"
    );
    Ok(())
}

#[test]
fn a_long_status_snapshot_is_capped_and_truncated() -> Result<()> {
    let fixture = serde_json::to_string_pretty(&base_record()).context("render fixture")?;
    let (sandbox, path) = sandbox_with_record(&fixture)?;
    sandbox.write_fake(
        &sandbox.bin(),
        "long-status",
        "i=0; while [ \"$i\" -lt 6 ]; do printf '%*s\\n' 220 '' | tr ' ' 'x'; i=$((i+1)); done",
    )?;
    let invocation = Invocation {
        record: &path,
        status: "0",
        now: Some(FIXED_NOW_TEXT),
        status_cmd: Some("long-status"),
    };

    let text = run_summary(&sandbox, &invocation)?;

    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("build-limits[summary-time]"))
        .collect();
    ensure!(
        lines.len() == 5,
        "a long snapshot must be capped at five lines, got {}: {text}",
        lines.len()
    );
    for line in lines {
        let value = line
            .split_once("build-limits[summary-time] ")
            .map_or("", |(_, value)| value);
        ensure!(
            value.chars().count() <= 200,
            "each snapshot value must be truncated to 200 characters, got {} in {line:?}",
            value.chars().count()
        );
    }
    Ok(())
}
