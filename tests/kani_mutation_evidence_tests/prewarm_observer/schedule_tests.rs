//! Fast tests for the scheduler's heartbeat cadence.
//!
//! The due decision takes an explicit instant, so the cadence is tested
//! without sleeping or starting the publication thread.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};

use super::capture::{Counters, MAX_LINE_BYTES};
use super::config::lock;
use super::heartbeat::Heartbeat;
use super::readers::StreamState;
use super::schedule::snapshot_inputs_with;

#[test]
fn a_heartbeat_is_due_at_its_interval() -> Result<()> {
    let start = Instant::now();
    let mut heartbeat = Heartbeat::at(Duration::from_secs(60), start);

    ensure!(
        !heartbeat.is_due(start + Duration::from_secs(59)),
        "a heartbeat must not be due before its interval"
    );
    ensure!(
        heartbeat.is_due(start + Duration::from_secs(60)),
        "a heartbeat must be due at its interval"
    );
    let counters = Mutex::new(Counters::default());
    heartbeat.emit(&counters, start + Duration::from_secs(60));
    ensure!(
        !heartbeat.is_due(start + Duration::from_secs(61)),
        "emitting must restart the cadence"
    );
    Ok(())
}

#[test]
fn counters_are_snapshotted_before_stream_health() -> Result<()> {
    let counters = Mutex::new(Counters::default());
    let streams = StreamState::new();

    let (snapshot, complete) = snapshot_inputs_with(&counters, &streams, || {
        lock(&counters).admission_wait_events = 3;
        let oversized = vec![b'x'; MAX_LINE_BYTES.saturating_add(1)];
        lock(&streams.stderr).absorb(&oversized, |_| {});
    });

    ensure!(
        snapshot.admission_wait_events == 0,
        "the counters must be read before the interleaved gap"
    );
    ensure!(
        !complete,
        "the health must be read after the interleaved gap"
    );
    Ok(())
}

/// A stable instant so the injected clock can be exercised deterministically.
fn fixed_instant() -> Instant {
    *FIXED_INSTANT.get_or_init(Instant::now)
}

/// The base instant for [`fixed_instant`].
static FIXED_INSTANT: OnceLock<Instant> = OnceLock::new();

#[test]
fn a_heartbeat_uses_the_injected_clock() -> Result<()> {
    let heartbeat = Heartbeat::new(Duration::from_secs(60), fixed_instant);
    let now = fixed_instant();

    ensure!(
        !heartbeat.is_due(now + Duration::from_secs(59)),
        "the cadence must start from the injected instant"
    );
    ensure!(
        heartbeat.is_due(now + Duration::from_secs(60)),
        "the cadence must become due at the interval"
    );
    Ok(())
}
