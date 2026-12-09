//! Fast tests for record persistence and the publication seams.
//!
//! These exercise the publisher against real temporary directories: atomic
//! replacement, the clock that timestamps each record, and the errors the
//! publisher now returns instead of hiding. The Make harness covers the whole
//! recipe; these cover the persistence boundary on its own.

#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::sync::Mutex;
#[cfg(unix)]
use std::sync::atomic::Ordering;
#[cfg(unix)]
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use serde_json::Value;

#[cfg(unix)]
use super::artefacts::{ArtefactLimits, ArtefactSample};
use super::capture::Counters;
#[cfg(unix)]
use super::config::RunIdentity;
#[cfg(unix)]
use super::publish::RecordPublisher;
use super::record::{ArtefactCounts, Evidence, Outcome, Phase, Record, RecordContext, publish};
#[cfg(unix)]
use super::test_support::{CLOCK_TICKS, FIXED_CLOCK, STEPPING_CLOCK};
#[cfg(unix)]
use super::{ObserverConfig, run_observed};

/// Read a published record as JSON through a capability-scoped handle.
fn read_json(path: &Utf8Path) -> Result<Value> {
    let parent = path.parent().context("record path has a parent")?;
    let name = path.file_name().context("record path has a file name")?;
    let directory = Dir::open_ambient_dir(parent, ambient_authority())?;
    let text = directory.read_to_string(name)?;
    serde_json::from_str(&text).context("record is valid JSON")
}

/// Count the entries beside a record, catching leftover temporary files.
fn entry_count(path: &Utf8Path) -> Result<usize> {
    let parent = path.parent().context("record path has a parent")?;
    let directory = Dir::open_ambient_dir(parent, ambient_authority())?;
    Ok(directory.entries()?.count())
}

#[test]
fn records_are_replaced_atomically() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let path = directory.join("record.json");
    let context = RecordContext {
        pid: 1,
        started_unix_seconds: 10,
        updated_unix_seconds: 20,
        elapsed_seconds: 10,
        exit_status: None,
    };
    let evidence = Evidence {
        counters: Counters::default(),
        artefacts: ArtefactCounts {
            baseline: 0,
            observed: 0,
            completed: 0,
            last_modified_seconds: None,
            complete: true,
        },
        output_complete: true,
    };

    let running = Record::new(context, Phase::Running, None, &evidence);
    publish(&path, &running)?;
    let finished = Record::new(
        RecordContext {
            updated_unix_seconds: 30,
            elapsed_seconds: 20,
            ..context
        },
        Phase::Finished,
        Some(Outcome::Success),
        &evidence,
    );
    publish(&path, &finished)?;

    let value = read_json(&path)?;
    ensure!(
        value.get("schema").and_then(Value::as_str) == Some("netsuke.kani-prewarm/2"),
        "the versioned header must be present, got {value}"
    );
    ensure!(
        value.get("phase").and_then(Value::as_str) == Some("finished"),
        "the second publication must replace the first, got {value}"
    );
    ensure!(
        entry_count(&path)? == 1,
        "an atomic publication must leave no temporary file behind"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_running_record_is_published_while_the_child_lives() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let record_path = directory.join("record.json");
    let snapshot_path = directory.join("snapshot.json");
    let script = format!(
        "i=0; while [ ! -f '{record_path}' ] && [ \"$i\" -lt 200 ]; do \
         sleep 0.01; i=$((i+1)); done; cp '{record_path}' '{snapshot_path}'; exit 0"
    );
    let mut command = Command::new("sh");
    command.args(["-c", script.as_str()]);
    let config = ObserverConfig {
        record_path: Some(record_path.clone()),
        target_dir: directory.join("target"),
        publish_interval: Duration::from_millis(10),
        heartbeat_interval: Duration::from_millis(20),
        eof_wait: Duration::from_secs(5),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: FIXED_CLOCK,
        monotonic: Instant::now,
    };

    let observed = run_observed(&mut command, &config)?;

    ensure!(
        observed.failure_text.is_none(),
        "a zero exit must not be reported as a compile failure"
    );
    let snapshot = read_json(&snapshot_path)?;
    ensure!(
        snapshot.get("phase").and_then(Value::as_str) == Some("running"),
        "the child must observe a running record while it is alive, got {snapshot}"
    );
    let finished = read_json(&record_path)?;
    ensure!(
        finished.get("phase").and_then(Value::as_str) == Some("finished"),
        "the final record must be finished, got {finished}"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_running_publication_returns_its_failure() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let config = ObserverConfig {
        record_path: Some(directory.join("absent/record.json")),
        target_dir: directory.join("target"),
        publish_interval: Duration::from_secs(3_600),
        heartbeat_interval: Duration::from_secs(3_600),
        eof_wait: Duration::from_secs(5),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: FIXED_CLOCK,
        monotonic: Instant::now,
    };
    let counters = Mutex::new(Counters::default());
    let baseline = ArtefactSample {
        files: 0,
        completed: 0,
        last_modified: None,
        complete: true,
    };
    let identity = RunIdentity {
        pid: 1,
        started_unix_seconds: 1,
    };
    let publisher = RecordPublisher::new(&config, baseline, identity);

    ensure!(
        publisher.publish_running(&counters, true).is_err(),
        "a record path whose parent is absent must return the publication error"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_failed_final_publication_is_returned() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let mut command = Command::new("sh");
    command.args(["-c", "exit 0"]);
    let config = ObserverConfig {
        record_path: Some(directory.join("absent/record.json")),
        target_dir: directory.join("target"),
        publish_interval: Duration::from_secs(3_600),
        heartbeat_interval: Duration::from_secs(3_600),
        eof_wait: Duration::from_secs(5),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: FIXED_CLOCK,
        monotonic: Instant::now,
    };

    let observed = run_observed(&mut command, &config)?;

    ensure!(
        observed.publication_error.is_some(),
        "the caller must see that the final publication failed"
    );
    ensure!(
        observed.failure_text.is_none(),
        "a publication failure must not read as a compile failure"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn an_injected_clock_sets_the_record_times() -> Result<()> {
    CLOCK_TICKS.store(1_000, Ordering::SeqCst);
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let record_path = directory.join("record.json");
    let mut command = Command::new("sh");
    command.args(["-c", "exit 0"]);
    let config = ObserverConfig {
        record_path: Some(record_path),
        target_dir: directory.join("target"),
        publish_interval: Duration::from_secs(3_600),
        heartbeat_interval: Duration::from_secs(3_600),
        eof_wait: Duration::from_secs(5),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: STEPPING_CLOCK,
        monotonic: Instant::now,
    };

    let observed = run_observed(&mut command, &config)?;

    ensure!(
        observed.record.started_unix_seconds == 1_000,
        "the first clock read must set the start, got {}",
        observed.record.started_unix_seconds
    );
    ensure!(
        observed.record.updated_unix_seconds == 1_001,
        "the second clock read must set the update, got {}",
        observed.record.updated_unix_seconds
    );
    ensure!(
        observed.record.elapsed_seconds == 1,
        "elapsed seconds must follow the injected clock, got {}",
        observed.record.elapsed_seconds
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn an_overlong_line_marks_a_running_record_unknown() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let record_path = directory.join("record.json");
    let snapshot_path = directory.join("snapshot.json");
    let script = format!(
        "awk 'BEGIN {{ for (i = 0; i < 9000; i++) printf \"x\" }}'; \
         sleep 0.5; cp '{record_path}' '{snapshot_path}'; exit 0"
    );
    let mut command = Command::new("sh");
    command.args(["-c", script.as_str()]);
    let config = ObserverConfig {
        record_path: Some(record_path.clone()),
        target_dir: directory.join("target"),
        publish_interval: Duration::from_millis(10),
        heartbeat_interval: Duration::from_millis(20),
        eof_wait: Duration::from_secs(5),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: FIXED_CLOCK,
        monotonic: Instant::now,
    };

    let observed = run_observed(&mut command, &config)?;

    ensure!(
        observed.failure_text.is_none(),
        "a zero exit must not be reported as a compile failure"
    );
    let snapshot = read_json(&snapshot_path)?;
    ensure!(
        snapshot.get("phase").and_then(Value::as_str) == Some("running"),
        "the snapshot must catch a running record, got {snapshot}"
    );
    ensure!(
        snapshot.get("classification").and_then(Value::as_str) == Some("unknown"),
        "an overlong discarded line must make the running record unknown, got {snapshot}"
    );
    Ok(())
}
