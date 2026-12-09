//! Timing, paths, and small shared primitives for the prewarm observer.
//!
//! The production values are gathered in [`ObserverConfig`] so the observer
//! itself takes no ambient timing decisions. Tests replace the intervals with
//! milliseconds; production uses a 10 s publication interval, well inside the
//! summary's 300 s staleness bound, and a 60 s heartbeat.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use camino::Utf8PathBuf;
use mockable::Env;

use super::artefacts::ArtefactLimits;
use super::record::RECORD_PATH_ENV;

/// Timing, paths, and the clock for one observed prewarm.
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
    /// Reads the current Unix time in whole seconds.
    ///
    /// A function pointer keeps the seam injectable without capturing state;
    /// production installs [`unix_seconds`], and tests install a deterministic
    /// clock so `started`, `updated`, and `elapsed` are checkable.
    pub(super) clock: fn() -> Result<u64>,
    /// Reads the precise wall clock used as the run start.
    ///
    /// Artefact completion compares a file's modification time against this
    /// start, so whole-second precision would count a file written earlier in
    /// the start second. Production installs [`SystemTime::now`].
    pub(super) precise_clock: fn() -> Result<SystemTime>,
    /// Reads the monotonic clock used for the bounded EOF wait.
    ///
    /// Production installs [`Instant::now`]; tests can supply a controlled
    /// source so the wait's deadline is inspectable without sleeping.
    pub(super) monotonic: fn() -> Instant,
}

impl ObserverConfig {
    /// Production settings for the Kani mutation prewarm.
    #[must_use]
    pub(crate) fn for_prewarm(record_path: Option<Utf8PathBuf>, target_dir: Utf8PathBuf) -> Self {
        Self {
            record_path,
            target_dir,
            publish_interval: Duration::from_secs(10),
            heartbeat_interval: Duration::from_secs(60),
            eof_wait: Duration::from_secs(5),
            artefact_limits: ArtefactLimits::DEFAULT,
            clock: unix_seconds,
            precise_clock: PRECISE_START,
            monotonic: Instant::now,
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
    /// Precise start time, used for artefact completion.
    pub(super) started_at: SystemTime,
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
    match env.raw(RECORD_PATH_ENV) {
        Ok(value) if !value.trim().is_empty() => Some(Utf8PathBuf::from(value)),
        Ok(_) => None,
        Err(error) => {
            // A value the injected reader cannot render cannot name a path we
            // can write. Treat it like an absent variable, but keep the reason
            // diagnosable rather than discarding it silently.
            tracing::debug!(
                failure_kind = "record_path_not_read",
                error = %error,
                "ignoring an unreadable prewarm record path"
            );
            None
        }
    }
}

/// The production precise start clock.
const PRECISE_START: fn() -> Result<SystemTime> = || Ok(SystemTime::now());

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
