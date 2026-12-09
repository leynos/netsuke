//! Drain one child stream into its capture and the shared counters.
//!
//! Both child streams run [`drain_stream`] on their own thread so neither pipe
//! can fill and stall the child while the other is read. The completion
//! message lets the observer bound its wait for EOF without joining a thread
//! that a grandchild's inherited pipe may hold open.

use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};

use super::assemble::StreamCapture;
use super::config::lock;
use super::recognise::Counters;

/// How one stream reader ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StreamOutcome {
    /// The reader reached end of stream.
    Eof,
    /// The reader failed before end of stream, so output may be missing.
    ReadError,
}

/// The shared state one stream reader drains into.
#[derive(Clone, Copy)]
pub(super) struct DrainTargets<'a> {
    /// The capture this reader fills.
    pub(super) capture: &'a Mutex<StreamCapture>,
    /// The counters shared with the other reader.
    pub(super) counters: &'a Mutex<Counters>,
    /// Set when this reader fails.
    pub(super) read_error: &'a AtomicBool,
    /// Reports this reader's completion.
    pub(super) done: &'a mpsc::Sender<StreamOutcome>,
}

/// Drain `reader` to end of stream, updating shared counters and capture.
///
/// A read error is reported as [`StreamOutcome::ReadError`] rather than as
/// EOF: output that could have shown progress may be missing, so an absent
/// progress signal from this stream cannot support a starvation verdict.
pub(super) fn drain_stream(mut reader: impl Read, targets: &DrainTargets<'_>) {
    let DrainTargets {
        capture,
        counters,
        read_error,
        done,
    } = *targets;
    let mut chunk = [0_u8; 8 * 1024];
    let mut outcome = StreamOutcome::Eof;
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                let Some(bytes) = chunk.get(..read) else {
                    read_error.store(true, Ordering::Relaxed);
                    outcome = StreamOutcome::ReadError;
                    break;
                };
                let mut capture_guard = lock(capture);
                capture_guard.absorb(bytes, |line| {
                    lock(counters).observe_captured(&line);
                });
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => {
                read_error.store(true, Ordering::Relaxed);
                outcome = StreamOutcome::ReadError;
                break;
            }
        }
    }
    let mut capture_guard = lock(capture);
    capture_guard.finish(|line| lock(counters).observe_captured(&line));
    drop(capture_guard);
    if done.send(outcome).is_err() {
        // The observer stopped waiting, which happens only when it decided the
        // EOF wait had expired. The counts already published are unaffected.
        tracing::debug!(
            failure_kind = "observer_stopped_waiting",
            "the observer stopped waiting before a stream reader finished"
        );
    }
}
