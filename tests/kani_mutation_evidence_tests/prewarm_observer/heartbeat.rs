//! Trace the bounded liveness event that proves the publisher is alive.
//!
//! The heartbeat is observability, not evidence: it carries the same counters
//! the record does and never affects classification. Its cadence is supplied by
//! the caller, and the due decision takes an explicit instant so the cadence
//! can be tested without sleeping.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use super::record::Record;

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

    /// Emit a bounded heartbeat line and restart the cadence at `now`.
    pub(super) fn emit_to(&mut self, writer: &mut impl Write, record: &Record, now: Instant) {
        self.last = now;
        let peak = record
            .peak_queue_depth
            .map_or_else(|| "unknown".to_owned(), |depth| depth.to_string());
        let line = format!(
            "prewarm-heartbeat: classification={} admission_waits={} \
             admission_waits_without_depth={} peak_queue_depth={peak} \
             lock_waits={} compiling_lines={} oversized_lines={} \
             artefacts_completed={} artefacts_complete={}",
            record.classification.as_str(),
            record.admission_wait_events,
            record.admission_waits_without_depth,
            record.package_cache_lock_waits,
            record.compiling_lines,
            record.oversized_lines,
            record.artefacts_completed,
            record.artefacts_complete,
        );
        if let Err(error) = writeln!(writer, "{line}").and_then(|()| writer.flush()) {
            tracing::warn!(
                failure_kind = "heartbeat_write",
                error = %error,
                "could not write the prewarm heartbeat"
            );
        }
    }

    /// Emit a heartbeat to standard error.
    pub(super) fn emit(&mut self, record: &Record, now: Instant) {
        self.emit_to(&mut io::stderr().lock(), record, now);
    }

    /// Read the current instant when the next event is due.
    ///
    /// Callers check this before building the record, so an expensive snapshot
    /// is taken only on a due tick rather than on every publication pass.
    #[must_use]
    pub(super) fn due(&self) -> Option<Instant> {
        let now = (self.monotonic)();
        self.is_due(now).then_some(now)
    }
}
