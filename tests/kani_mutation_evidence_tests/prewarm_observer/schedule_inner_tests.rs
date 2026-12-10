//! Scheduler-level tests that need the publication state's private fields.
//!
//! The heartbeat gate is the scheduler's promise: a non-due tick must not take
//! an artefact sample, a due tick must emit exactly one line, and a sampling
//! error must still produce an incomplete record with a warning. The clock is
//! a thread-local value so the test advances time without sleeping or sharing
//! mutable state with another test.

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};

use super::super::artefacts::{ArtefactLimits, ArtefactSample};
use super::super::config::{ObserverConfig, RunIdentity};
use super::super::heartbeat::Heartbeat;
use super::super::publish::RecordPublisher;
use super::super::readers::StreamState;
use super::super::recognise::Counters;
use super::super::sampling::Sampler;
use super::PublishState;

thread_local! {
    static NOW: Cell<Instant> = Cell::new(Instant::now());
}

/// Read the test's monotonic clock.
fn clock() -> Instant {
    NOW.with(Cell::get)
}

/// Advance the test's monotonic clock.
fn advance(by: Duration) {
    NOW.with(|now| now.set(now.get() + by));
}

/// Build a publication state with the supplied sampler and heartbeat interval.
fn state_with(sampler: Sampler, heartbeat_interval: Duration) -> PublishState {
    let config = ObserverConfig::for_prewarm(None, Utf8PathBuf::from("unused"));
    PublishState {
        publisher: RecordPublisher::with_sampler(
            &config,
            ArtefactSample::default(),
            RunIdentity {
                pid: 1,
                started_unix_seconds: 1_000,
                started_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
            },
            sampler,
        ),
        counters: Arc::new(Mutex::new(Counters::default())),
        publish_interval: Duration::from_secs(10),
        heartbeat: Heartbeat::new(heartbeat_interval, clock),
        streams: StreamState::new(),
    }
}

#[test]
fn the_heartbeat_samples_only_when_due() -> Result<()> {
    let sample_count = Arc::new(AtomicUsize::new(0));
    let counter_for_sampler = Arc::clone(&sample_count);
    let record_sampler = Arc::new(move |_: &Utf8Path, _: ArtefactLimits, _: SystemTime| {
        counter_for_sampler.fetch_add(1, Ordering::Relaxed);
        Ok(ArtefactSample::default())
    });
    let mut state = state_with(record_sampler, Duration::from_secs(60));
    let mut buffer = Vec::new();

    state.heartbeat_with(&mut buffer);

    ensure!(
        buffer.is_empty(),
        "a heartbeat before its interval must write nothing, got {buffer:?}"
    );
    ensure!(
        sample_count.load(Ordering::Relaxed) == 0,
        "a heartbeat before its interval must not take an artefact sample"
    );

    advance(Duration::from_secs(61));
    state.heartbeat_with(&mut buffer);

    let text = String::from_utf8(buffer)?;
    ensure!(
        text.lines().count() == 1,
        "exactly one heartbeat line must be emitted, got {text:?}"
    );
    ensure!(
        sample_count.load(Ordering::Relaxed) == 1,
        "the due heartbeat must take exactly one artefact sample, got {}",
        sample_count.load(Ordering::Relaxed)
    );
    Ok(())
}

#[test]
fn publishing_without_a_record_path_skips_sampling() -> Result<()> {
    let sample_count = Arc::new(AtomicUsize::new(0));
    let counter_for_sampler = Arc::clone(&sample_count);
    let record_sampler = Arc::new(move |_: &Utf8Path, _: ArtefactLimits, _: SystemTime| {
        counter_for_sampler.fetch_add(1, Ordering::Relaxed);
        Ok(ArtefactSample::default())
    });
    let mut state = state_with(record_sampler, Duration::from_secs(60));

    state.publish_running();

    ensure!(
        sample_count.load(Ordering::Relaxed) == 0,
        "a disabled record path must not take an artefact sample"
    );
    Ok(())
}

#[test]
fn a_sampling_error_yields_an_incomplete_heartbeat() -> Result<()> {
    let failing = Arc::new(|_: &Utf8Path, _: ArtefactLimits, _: SystemTime| {
        Err(anyhow::anyhow!("the target cannot be opened"))
    });
    let mut state = state_with(failing, Duration::ZERO);
    let mut buffer = Vec::new();

    state.heartbeat_with(&mut buffer);

    let text = String::from_utf8(buffer)?;
    ensure!(
        text.contains("classification=unknown"),
        "an incomplete sample must classify as unknown, got {text:?}"
    );
    ensure!(
        text.contains("artefacts_complete=false"),
        "the fallback record must mark the sample incomplete, got {text:?}"
    );
    Ok(())
}
