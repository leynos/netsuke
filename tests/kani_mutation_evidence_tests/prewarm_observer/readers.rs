//! Drain the observed child's two output streams.
//!
//! This unit owns the reader threads, their completion channel, and the
//! bounded EOF wait. It also owns the shared stream health a running record
//! consults: a read error or an overlong discarded line means output may be
//! missing, so a running record must not read the absence of progress as
//! evidence.
//!
//! The EOF deadline takes an injected monotonic clock. Production installs
//! `Instant::now`; tests can supply a controlled source without sleeping.

use std::io;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::assemble::StreamCapture;
use super::config::lock;
use super::drain::{DrainTargets, StreamOutcome, drain_stream};
use super::recognise::Counters;

/// The observer's shared stream state.
#[derive(Clone)]
pub(super) struct StreamState {
    /// The stdout capture.
    pub(super) stdout: Arc<Mutex<StreamCapture>>,
    /// The stderr capture.
    pub(super) stderr: Arc<Mutex<StreamCapture>>,
    /// Whether either reader failed.
    pub(super) read_error: Arc<AtomicBool>,
}

impl StreamState {
    /// Start empty captures with no read failure.
    pub(super) fn new() -> Self {
        Self {
            stdout: Arc::new(Mutex::new(StreamCapture::new())),
            stderr: Arc::new(Mutex::new(StreamCapture::new())),
            read_error: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Whether a running record can trust the output seen so far.
    ///
    /// A read error or an overlong discarded line means output may be
    /// missing, so the absence of progress cannot be evidence while either
    /// holds.
    pub(super) fn is_complete(&self) -> bool {
        !self.read_error.load(Ordering::Relaxed)
            && !lock(&self.stdout).is_compromised()
            && !lock(&self.stderr).is_compromised()
    }
}

/// Handles for the two stream readers and their completion channel.
pub(super) struct Readers {
    /// The stdout reader.
    stdout: thread::JoinHandle<()>,
    /// The stderr reader.
    stderr: thread::JoinHandle<()>,
    /// One outcome per reader.
    done: Receiver<StreamOutcome>,
}

impl Readers {
    /// Wait for both readers within `budget`, or detach them.
    ///
    /// Returns whether both streams reached EOF without a read error. A false
    /// result means output could be missing, so a classifier must not read
    /// the absence of progress as evidence.
    pub(super) fn finish(self, budget: Duration, monotonic: fn() -> Instant) -> bool {
        let complete = wait_for_eof(&self.done, budget, monotonic);
        if complete {
            join_reader(self.stdout);
            join_reader(self.stderr);
        } else {
            // A grandchild may be holding a pipe open. Detaching the readers
            // keeps the observer from hanging on it; the process exits after
            // this test.
            drop(self.stdout);
            drop(self.stderr);
        }
        complete
    }
}

/// The inputs one reader thread needs.
struct ReaderInputs {
    /// The capture this reader fills.
    capture: Arc<Mutex<StreamCapture>>,
    /// The counters shared with the other reader.
    counters: Arc<Mutex<Counters>>,
    /// Set when this reader fails.
    read_error: Arc<AtomicBool>,
    /// Reports this reader's completion.
    done: mpsc::Sender<StreamOutcome>,
}

/// Spawn both stream readers over the child's piped output.
///
/// # Errors
///
/// Returns an error if either pipe was not piped by the caller.
pub(super) fn spawn_readers(
    child: &mut Child,
    counters: &Arc<Mutex<Counters>>,
    streams: &StreamState,
) -> Result<Readers> {
    let stdout_pipe = child
        .stdout
        .take()
        .context("the observed child's stdout was not piped")?;
    let stderr_pipe = child
        .stderr
        .take()
        .context("the observed child's stderr was not piped")?;
    let (done_tx, done) = mpsc::channel();
    let stdout = spawn_reader(
        stdout_pipe,
        ReaderInputs {
            capture: Arc::clone(&streams.stdout),
            counters: Arc::clone(counters),
            read_error: Arc::clone(&streams.read_error),
            done: done_tx.clone(),
        },
    );
    let stderr = spawn_reader(
        stderr_pipe,
        ReaderInputs {
            capture: Arc::clone(&streams.stderr),
            counters: Arc::clone(counters),
            read_error: Arc::clone(&streams.read_error),
            done: done_tx,
        },
    );
    Ok(Readers {
        stdout,
        stderr,
        done,
    })
}

/// Spawn one stream reader that reports completion on its channel.
#[must_use]
fn spawn_reader(
    reader: impl io::Read + Send + 'static,
    inputs: ReaderInputs,
) -> thread::JoinHandle<()> {
    let ReaderInputs {
        capture,
        counters,
        read_error,
        done,
    } = inputs;
    thread::spawn(move || {
        drain_stream(
            reader,
            &DrainTargets {
                capture: &capture,
                counters: &counters,
                read_error: &read_error,
                done: &done,
            },
        );
    })
}

/// Wait for both readers to report a clean EOF, or for the budget to expire.
///
/// A read error or a timeout returns `false`, because either means a stream's
/// output may be incomplete. The deadline uses the injected monotonic clock.
#[must_use]
pub(super) fn wait_for_eof(
    done: &Receiver<StreamOutcome>,
    budget: Duration,
    monotonic: fn() -> Instant,
) -> bool {
    let deadline = (monotonic)() + budget;
    let mut clean = 0_u8;
    while clean < 2 {
        let remaining = deadline.saturating_duration_since((monotonic)());
        if remaining.is_zero() {
            return false;
        }
        match done.recv_timeout(remaining) {
            Ok(StreamOutcome::Eof) => clean = clean.saturating_add(1),
            Ok(StreamOutcome::ReadError) | Err(_) => return false,
        }
    }
    true
}

/// Join a finished reader, warning rather than propagating a panic.
fn join_reader(handle: thread::JoinHandle<()>) {
    if handle.join().is_err() {
        super::warn::warn_message("reader_panicked", "a prewarm output reader panicked");
    }
}
