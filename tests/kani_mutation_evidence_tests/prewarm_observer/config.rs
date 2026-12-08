//! Timing, paths, and small shared primitives for the prewarm observer.
//!
//! The production values are gathered in [`ObserverConfig`] so the observer
//! itself takes no ambient timing decisions. Tests replace the intervals with
//! milliseconds; production uses a 10 s publication interval, well inside the
//! summary's 300 s staleness bound, and a 60 s heartbeat.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use camino::Utf8PathBuf;
use mockable::Env;

use super::artefacts::ArtefactLimits;
use super::record::RECORD_PATH_ENV;

/// Timing and paths for one observed prewarm.
pub(crate) struct ObserverConfig {
    /// Where to publish the record, or `None` to only report on stderr.
    pub(super) record_path: Option<Utf8PathBuf>,
    /// The shared target whose `deps` directories are sampled.
    pub(super) target_dir: Utf8PathBuf,
    /// How often a running record is published.
    pub(super) publish_interval: Duration,
    /// How often a structured heartbeat is traced.
    pub(super) heartbeat_interval: Duration,
    /// How long to wait for both stream readers after the child exits.
    pub(super) eof_wait: Duration,
    /// Limits for one artefact sample.
    pub(super) artefact_limits: ArtefactLimits,
}

impl ObserverConfig {
    /// Production settings for the Kani mutation prewarm.
    #[must_use]
    pub(crate) const fn for_prewarm(
        record_path: Option<Utf8PathBuf>,
        target_dir: Utf8PathBuf,
    ) -> Self {
        Self {
            record_path,
            target_dir,
            publish_interval: Duration::from_secs(10),
            heartbeat_interval: Duration::from_secs(60),
            eof_wait: Duration::from_secs(5),
            artefact_limits: ArtefactLimits::DEFAULT,
        }
    }
}

/// Identity of one observed run, fixed when the child is started.
#[derive(Debug, Clone, Copy)]
pub(super) struct RunIdentity {
    /// Process id of the observed child.
    pub(super) pid: u32,
    /// Unix seconds when the observer started.
    pub(super) started_unix_seconds: u64,
}

/// Read the optional record path from an injected environment.
///
/// An unset variable, a non-Unicode value, an empty value, or a
/// whitespace-only value means "do not publish". Only a direct `cargo test`
/// run reaches that state; the Make recipe always sets the variable for the
/// first invocation.
///
/// A non-empty path is preserved verbatim: a path may legitimately begin or
/// end with a space, and trimming it would make the observer write somewhere
/// the caller did not ask for.
#[must_use]
pub(crate) fn record_path_from_env(env: &impl Env) -> Option<Utf8PathBuf> {
    env.raw(RECORD_PATH_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(Utf8PathBuf::from)
}

/// Read the current Unix time in whole seconds.
pub(super) fn unix_seconds() -> Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("read the system clock relative to the Unix epoch")
        .map(|duration| duration.as_secs())
}

/// Recover a poisoned mutex instead of propagating the panic.
///
/// The observation state is a bag of counters: if a reader panicked midway,
/// the counts already recorded are still the best evidence available, and the
/// publisher must keep writing them. Recovering keeps a reader panic from
/// turning into a second panic in the publisher.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
