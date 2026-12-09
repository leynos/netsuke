//! Fast tests for the scheduler's heartbeat cadence.
//!
//! The due decision takes an explicit instant, so the cadence is tested
//! without sleeping or starting the publication thread.

use std::time::{Duration, Instant};

use anyhow::{Result, ensure};

use super::capture::Counters;
use super::heartbeat::Heartbeat;
use super::record::{ArtefactCounts, Evidence, Phase, Record, RecordContext};

#[test]
fn a_heartbeat_is_due_at_its_interval() -> Result<()> {
    let immediate = Heartbeat::new(Duration::ZERO, Instant::now);
    ensure!(
        immediate.is_due(Instant::now()),
        "a zero interval must be due immediately"
    );
    ensure!(
        immediate.due().is_some(),
        "a due heartbeat must supply the instant to emit at"
    );

    let distant = Heartbeat::new(Duration::from_secs(3_600), Instant::now);
    ensure!(
        !distant.is_due(Instant::now()),
        "an hour interval must not be due immediately"
    );
    ensure!(
        distant.due().is_none(),
        "a heartbeat that is not due must not trigger sampling"
    );
    Ok(())
}

#[test]
fn the_heartbeat_line_names_the_classification() -> Result<()> {
    let context = RecordContext {
        pid: 1,
        started_unix_seconds: 0,
        updated_unix_seconds: 1,
        elapsed_seconds: 1,
        exit_status: None,
    };
    let evidence = Evidence {
        counters: Counters::default(),
        artefacts: ArtefactCounts {
            complete: true,
            ..ArtefactCounts::default()
        },
        output_complete: true,
    };
    let record = Record::new(context, Phase::Running, None, &evidence);
    let mut heartbeat = Heartbeat::new(Duration::ZERO, Instant::now);
    let mut buffer = Vec::new();

    heartbeat.emit_to(&mut buffer, &record, Instant::now());

    let line = String::from_utf8(buffer)?;
    ensure!(
        line.contains("classification=no-progress-observed"),
        "the heartbeat must name the classification, got {line:?}"
    );
    Ok(())
}
