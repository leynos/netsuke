//! Round-trip tests from a published record to the real summary script.
//!
//! The observer and the parent summary are separate programs joined by the
//! record schema. These tests publish a record with the production writer and
//! run `scripts/kani-prewarm-summary.sh` against it, so a change to either side
//! that breaks the other is caught in the default suite rather than only by a
//! timed-out CI run.

use std::process::Command;
use std::sync::atomic::AtomicU64;

use anyhow::{Context, Result, ensure};
use test_support::build_tools::Sandbox;

use super::persist::publish;
use super::recognise::Counters;
use super::record::{ArtefactCounts, Evidence, Outcome, Phase, Record, RecordContext};

/// The fixed summary clock, in Unix seconds.
const FIXED_NOW: u64 = 1_700_000_000;

/// Build a record context for a run that ended ten seconds ago.
fn context() -> RecordContext {
    RecordContext {
        pid: 7,
        started_unix_seconds: FIXED_NOW - 10,
        updated_unix_seconds: FIXED_NOW,
        elapsed_seconds: 10,
        exit_status: None,
    }
}

/// Publish `record` and run the real summary script against the file.
fn publish_and_summarise(record: &Record, status: &str) -> Result<String> {
    let sandbox = Sandbox::new()?;
    let path = sandbox.home().join("record.json");
    let sequence = AtomicU64::new(0);
    publish(&path, record, &sequence).context("publish the fixture record")?;

    let output = Command::new(sandbox.bin().join("sh"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_clear()
        .env("PATH", sandbox.bin().as_std_path())
        .env("HOME", sandbox.home().as_std_path())
        .env("KANI_PREWARM_NOW", FIXED_NOW.to_string())
        .arg("scripts/kani-prewarm-summary.sh")
        .arg(path.as_str())
        .arg(status)
        .output()
        .context("run the prewarm summary script")?;
    ensure!(
        output.status.success(),
        "the summary script must exit zero, got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

#[test]
fn a_running_record_round_trips_as_not_finalized() -> Result<()> {
    let record = Record::new(
        context(),
        Phase::Running,
        None,
        &Evidence {
            counters: Counters::default(),
            artefacts: ArtefactCounts::default(),
            output_complete: true,
        },
    );

    let text = publish_and_summarise(&record, "100")?;

    ensure!(
        text.contains("record=available"),
        "the published record must parse, got: {text}"
    );
    ensure!(
        text.contains("phase=running"),
        "the summary must report the running phase, got: {text}"
    );
    ensure!(
        text.contains("classification=unknown"),
        "an incomplete running sample must be unknown, got: {text}"
    );
    ensure!(
        text.contains("observation=unknown"),
        "the observation must stay unknown, got: {text}"
    );
    ensure!(
        text.contains("note=record-was-not-finalized"),
        "a running record must be reported as not finalized, got: {text}"
    );
    Ok(())
}

#[test]
fn a_finished_compiling_record_round_trips() -> Result<()> {
    let record = Record::new(
        RecordContext {
            exit_status: Some(0),
            ..context()
        },
        Phase::Finished,
        Some(Outcome::Success),
        &Evidence {
            counters: Counters {
                compiling_lines: 1,
                ..Counters::default()
            },
            artefacts: ArtefactCounts {
                observed: 1,
                completed: 1,
                complete: true,
                ..ArtefactCounts::default()
            },
            output_complete: true,
        },
    );

    let text = publish_and_summarise(&record, "0")?;

    ensure!(
        text.contains("record=available"),
        "the published record must parse, got: {text}"
    );
    ensure!(
        text.contains("phase=finished"),
        "the summary must report the finished phase, got: {text}"
    );
    ensure!(
        text.contains("classification=compiling"),
        "a completed artefact must classify as compiling, got: {text}"
    );
    ensure!(
        text.contains("observation=compiling detail=compilation completed"),
        "the observation must report the completed compilation, got: {text}"
    );
    Ok(())
}
