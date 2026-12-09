//! Scheduler-level tests that need the publication state's private fields.
//!
//! The heartbeat gate is the scheduler's promise: a non-due tick must not take
//! an artefact sample, and a due tick must emit exactly one line. The clock is
//! a thread-local value so the test advances time without sleeping or sharing
//! mutable state with another test.

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};

use super::super::artefacts::{ArtefactLimits, ArtefactSample};
use super::super::capture::Counters;
use super::super::config::{ObserverConfig, RunIdentity};
use super::super::heartbeat::Heartbeat;
use super::super::publish::RecordPublisher;
use super::super::readers::StreamState;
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

#[test]
fn the_heartbeat_samples_only_when_due() -> Result<()> {
    let sample_count = Arc::new(AtomicUsize::new(0));
    let counter_for_sampler = Arc::clone(&sample_count);
    let record_sampler = Arc::new(move |_: &Utf8Path, _: ArtefactLimits, _: SystemTime| {
        counter_for_sampler.fetch_add(1, Ordering::Relaxed);
        ArtefactSample::default()
    });
    let config = ObserverConfig::for_prewarm(None, Utf8PathBuf::from("unused"));
    let publisher = RecordPublisher::with_sampler(
        &config,
        ArtefactSample::default(),
        RunIdentity {
            pid: 1,
            started_unix_seconds: 1_000,
            started_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
        },
        record_sampler,
    );
    let mut state = PublishState {
        publisher,
        counters: Arc::new(Mutex::new(Counters::default())),
        publish_interval: Duration::from_secs(10),
        heartbeat: Heartbeat::new(Duration::from_secs(60), clock),
        streams: StreamState::new(),
    };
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
