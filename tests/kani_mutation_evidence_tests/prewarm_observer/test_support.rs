//! Shared fixtures for the observer's fast tests.
//!
//! The observation seam takes a function pointer rather than a captured
//! closure, so the clocks are function pointers too: production installs the
//! system clock, and these install deterministic values. The configuration
//! helper keeps each test's timing, paths, and seams in one place.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use camino::Utf8PathBuf;

use super::artefacts::ArtefactLimits;
use super::config::ObserverConfig;

/// A paired whole-second clock and precise start clock.
#[derive(Clone, Copy)]
pub(super) struct TestClocks {
    /// Whole-second wall clock for record timestamps.
    pub(super) seconds: fn() -> Result<u64>,
    /// Precise wall clock for the run start.
    pub(super) precise: fn() -> Result<SystemTime>,
}

/// Deterministic clocks for the fast tests.
pub(super) const FIXED_CLOCKS: TestClocks = TestClocks {
    seconds: || Ok(1_700_000_000),
    precise: || Ok(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
};

/// Successive values for the one test that checks elapsed time.
pub(super) static CLOCK_TICKS: AtomicU64 = AtomicU64::new(0);

/// Clocks that yield one value per read, so elapsed time is deterministic.
pub(super) const STEPPING_CLOCKS: TestClocks = TestClocks {
    seconds: || Ok(CLOCK_TICKS.fetch_add(1, Ordering::SeqCst)),
    precise: || Ok(UNIX_EPOCH + Duration::from_secs(CLOCK_TICKS.load(Ordering::SeqCst))),
};

/// A fast observer configuration targeting the record's sibling `target`.
pub(super) fn test_config(
    record_path: Option<Utf8PathBuf>,
    clocks: TestClocks,
    interval: Duration,
) -> ObserverConfig {
    let target_dir = record_path
        .as_ref()
        .and_then(|path| path.parent())
        .map_or_else(Utf8PathBuf::default, |parent| parent.join("target"));
    ObserverConfig {
        record_path,
        target_dir,
        publish_interval: interval,
        heartbeat_interval: interval,
        eof_wait: Duration::from_secs(5),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: clocks.seconds,
        precise_clock: clocks.precise,
        monotonic: Instant::now,
    }
}
