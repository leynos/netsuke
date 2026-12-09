//! Shared fixtures for the observer's fast tests.
//!
//! The observation seam takes a function pointer rather than a captured
//! closure, so the clocks are function pointers too: production installs the
//! system clock, and these install deterministic values. The configuration
//! helper keeps each test's timing, paths, and seams in one place.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;
use camino::Utf8PathBuf;

use super::artefacts::ArtefactLimits;
use super::config::ObserverConfig;

/// A deterministic clock used by the fast tests.
pub(super) const FIXED_CLOCK: fn() -> Result<u64> = || Ok(1_700_000_000);

/// Successive values for the one test that checks elapsed time.
pub(super) static CLOCK_TICKS: AtomicU64 = AtomicU64::new(0);

/// A clock that yields one value per read, so elapsed time is deterministic.
pub(super) const STEPPING_CLOCK: fn() -> Result<u64> =
    || Ok(CLOCK_TICKS.fetch_add(1, Ordering::SeqCst));

/// A fast observer configuration targeting the record's sibling `target`.
pub(super) fn test_config(
    record_path: Option<Utf8PathBuf>,
    clock: fn() -> Result<u64>,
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
        clock,
        monotonic: Instant::now,
    }
}
