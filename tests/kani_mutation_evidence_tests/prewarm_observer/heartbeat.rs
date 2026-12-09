//! Trace the bounded liveness event that proves the publisher is alive.
//!
//! The heartbeat is observability, not evidence: it carries the same counters
//! the record does and never affects classification. Its cadence is supplied by
//! the caller, and the due decision takes an explicit instant so the cadence
//! can be tested without sleeping.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::capture::Counters;
use super::config::lock;

/// Heartbeat cadence and the time of the last event.
pub(super) struct Heartbeat {
    /// How often an event is due.
    interval: Duration,
    /// When the previous event was emitted.
    last: Instant,
    /// Reads the current monotonic instant.
    monotonic: fn() -> Instant,
}

impl Heartbeat {
    /// Start a cadence at `now`.
    #[must_use]
    pub(super) const fn at(interval: Duration, now: Instant) -> Self {
        Self {
            interval,
            last: now,
            monotonic: Instant::now,
        }
    }

    /// Start a cadence from the injected monotonic clock.
    #[must_use]
    pub(super) fn new(interval: Duration, monotonic: fn() -> Instant) -> Self {
        Self {
            interval,
            last: monotonic(),
            monotonic,
        }
    }

    /// Whether the next event is due at `now`.
    #[must_use]
    pub(super) fn is_due(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) >= self.interval
    }

    /// Emit the counters and restart the cadence at `now`.
    pub(super) fn emit(&mut self, counters: &Mutex<Counters>, now: Instant) {
        self.last = now;
        let observed = *lock(counters);
        tracing::info!(
            admission_wait_events = observed.admission_wait_events,
            peak_queue_depth = ?observed.peak_queue_depth,
            package_cache_lock_waits = observed.package_cache_lock_waits,
            compiling_lines = observed.compiling_lines,
            oversized_lines = observed.oversized_lines,
            "kani prewarm observation heartbeat",
        );
    }

    /// Emit the counters when the cadence is due.
    pub(super) fn maybe_emit(&mut self, counters: &Mutex<Counters>) {
        let now = (self.monotonic)();
        if self.is_due(now) {
            self.emit(counters, now);
        }
    }
}
