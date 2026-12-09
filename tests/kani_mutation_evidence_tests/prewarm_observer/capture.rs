//! Parse the Kani child's output into bounded counters.
//!
//! The observer must not retain arbitrary child output in the record: crate
//! names and paths are high-cardinality and would turn an evidence file into a
//! log. This module recognizes exactly three line shapes - an admission wait
//! with an optional queue depth, a package-cache lock wait, and Cargo's
//! `Compiling` launch line - and keeps only counts. Both streams share the
//! counter state.
//!
//! Lines are assembled with a per-stream cap. A line longer than the cap is
//! discarded and counted rather than buffered, so a runaway diagnostic cannot
//! make the observer's memory follow the child's output.

use std::borrow::Cow;
use std::io::{self, Read};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use super::config::lock;

/// Longest line the observer parses; longer lines are discarded and counted.
pub(super) const MAX_LINE_BYTES: usize = 8 * 1024;

/// Bytes retained from one stream for failure diagnostics.
///
/// This is far above the observed output of the mutation gate (hundreds of
/// kilobytes for the whole dependency graph), and bounded so a child that
/// emits without limit cannot exhaust the test process's memory.
pub(super) const RETAINED_BYTES: usize = 16 * 1024 * 1024;

/// A prefix of an admission-wait line printed by the build-limits adapter.
const ADMISSION_MARKER: &str = "[build-limits]";

/// The admission-wait phrase, after which the queue depth may appear.
const ADMISSION_WAIT_PHRASE: &str = "waiting for a compile slot";

/// A Cargo line announcing one compilation unit.
const COMPILING_PREFIX: &str = "Compiling ";

/// A Cargo line reporting that it cannot take a file lock.
const LOCK_WAIT_PHRASE: &str = "waiting for file lock on";

/// Counters observed from the child's two output streams.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Counters {
    /// Admission-wait lines seen, whether or not they carried a depth.
    pub(super) admission_wait_events: u64,
    /// Admission-wait lines that named no queue depth.
    pub(super) admission_waits_without_depth: u64,
    /// Deepest `(N ahead, ...)` queue depth seen.
    pub(super) peak_queue_depth: Option<u64>,
    /// Package-cache or build-directory lock waits seen.
    pub(super) package_cache_lock_waits: u64,
    /// Cargo `Compiling` lines seen.
    pub(super) compiling_lines: u64,
    /// Lines discarded for exceeding [`MAX_LINE_BYTES`].
    pub(super) oversized_lines: u64,
}

impl Counters {
    /// Record one complete line, whichever stream it arrived on.
    pub(super) fn observe(&mut self, line: &str) {
        if let Some(wait) = parse_admission_wait(line) {
            self.admission_wait_events = self.admission_wait_events.saturating_add(1);
            match wait {
                AdmissionWait::WithDepth(depth) => {
                    self.peak_queue_depth =
                        Some(self.peak_queue_depth.map_or(depth, |peak| peak.max(depth)));
                }
                AdmissionWait::WithoutDepth => {
                    self.admission_waits_without_depth =
                        self.admission_waits_without_depth.saturating_add(1);
                }
            }
            return;
        }
        if line.contains(LOCK_WAIT_PHRASE) {
            self.package_cache_lock_waits = self.package_cache_lock_waits.saturating_add(1);
        }
        if line.trim_start().starts_with(COMPILING_PREFIX) {
            self.compiling_lines = self.compiling_lines.saturating_add(1);
        }
    }
}

/// An admission-wait line's optional queue depth.
///
/// The depth is optional because the adapter's exact wording is
/// host-dependent, and a line without one must still count as an admission
/// wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AdmissionWait {
    /// The line is an admission wait that named no depth.
    WithoutDepth,
    /// The line is an admission wait that named this depth.
    WithDepth(u64),
}

/// Recognize an admission-wait line and its optional queue depth.
#[must_use]
pub(super) fn parse_admission_wait(line: &str) -> Option<AdmissionWait> {
    if !line.contains(ADMISSION_MARKER) || !line.contains(ADMISSION_WAIT_PHRASE) {
        return None;
    }
    Some(parse_queue_depth(line).map_or(AdmissionWait::WithoutDepth, AdmissionWait::WithDepth))
}

/// Read the leading integer of the first parenthesized suffix, if any.
#[must_use]
fn parse_queue_depth(line: &str) -> Option<u64> {
    let after_phrase = line.split_once(ADMISSION_WAIT_PHRASE)?.1;
    let inside = after_phrase.split_once('(')?.1;
    let token = inside.split_once(' ').map_or(inside, |(head, _)| head);
    token.parse().ok()
}

/// One line emitted by a capped stream.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum CapturedLine<'a> {
    /// A complete or final unterminated line, decoded lossily.
    Line(&'a str),
    /// A line that exceeded the cap and was discarded.
    Oversized,
}

/// Bounded line assembler plus the retained prefix of one stream.
pub(super) struct StreamCapture {
    /// Bytes of the line currently being assembled.
    partial: Vec<u8>,
    /// Whether the current line already exceeded the cap.
    discarding: bool,
    /// Whether any line exceeded the cap at any point in the stream.
    compromised: bool,
    /// The bounded prefix retained for failure diagnostics.
    retained: Vec<u8>,
    /// Whether bytes were dropped from the retained prefix.
    retained_truncated: bool,
}

impl StreamCapture {
    /// Start an empty capture.
    #[must_use]
    pub(super) const fn new() -> Self {
        Self {
            partial: Vec::new(),
            discarding: false,
            compromised: false,
            retained: Vec::new(),
            retained_truncated: false,
        }
    }

    /// Feed one chunk, emitting every line it completes.
    ///
    /// Bytes are retained first, so diagnostics keep the start of the stream
    /// even when the child later emits far more than the cap.
    pub(super) fn absorb(&mut self, chunk: &[u8], mut emit: impl FnMut(CapturedLine<'_>)) {
        self.retain(chunk);
        for &byte in chunk {
            self.absorb_byte(byte, &mut emit);
        }
    }

    /// Feed one byte: complete a line, or extend/discard the current one.
    fn absorb_byte(&mut self, byte: u8, emit: &mut impl FnMut(CapturedLine<'_>)) {
        if byte == b'\n' {
            self.flush_line(false, emit);
        } else if !self.discarding {
            self.push_byte(byte);
        }
    }

    /// Append one byte, or start discarding an overlong line.
    fn push_byte(&mut self, byte: u8) {
        if self.partial.len() >= MAX_LINE_BYTES {
            self.discarding = true;
            self.compromised = true;
            self.partial.clear();
        } else {
            self.partial.push(byte);
        }
    }

    /// Whether this stream ever discarded an overlong line.
    ///
    /// The flag is sticky: once a line exceeded the cap, the stream may have
    /// hidden a `Compiling` line, so a running record must not read the
    /// absence of progress as evidence.
    #[must_use]
    pub(super) const fn is_compromised(&self) -> bool {
        self.compromised
    }

    /// Emit the final unterminated line, if any, at end of stream.
    pub(super) fn finish(&mut self, mut emit: impl FnMut(CapturedLine<'_>)) {
        self.flush_line(true, &mut emit);
    }

    /// The retained prefix of the stream.
    #[must_use]
    pub(super) fn retained(&self) -> &[u8] {
        &self.retained
    }

    /// Whether the retained prefix dropped any bytes.
    #[must_use]
    pub(super) const fn retained_truncated(&self) -> bool {
        self.retained_truncated
    }

    /// Emit the buffered line, or its oversized marker.
    ///
    /// At end of stream an empty buffer emits nothing; a newline with an empty
    /// buffer is a real empty line. Keeping both cases here avoids a second
    /// copy of the discarding logic.
    fn flush_line(&mut self, is_eof: bool, emit: &mut impl FnMut(CapturedLine<'_>)) {
        if self.discarding {
            self.discarding = false;
            self.partial.clear();
            emit(CapturedLine::Oversized);
            return;
        }
        if self.partial.is_empty() && is_eof {
            return;
        }
        let line = decode(&self.partial).into_owned();
        self.partial.clear();
        emit(CapturedLine::Line(&line));
    }

    /// Append `chunk` to the retained prefix, up to the cap.
    fn retain(&mut self, chunk: &[u8]) {
        let keep = RETAINED_BYTES
            .saturating_sub(self.retained.len())
            .min(chunk.len());
        if let Some(prefix) = chunk.get(..keep) {
            self.retained.extend_from_slice(prefix);
        }
        if keep < chunk.len() {
            self.retained_truncated = true;
        }
    }
}

/// Decode bytes lossily, matching ASCII markers even through invalid UTF-8.
fn decode(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// How one stream reader ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StreamOutcome {
    /// The reader reached end of stream.
    Eof,
    /// The reader failed before end of stream, so output may be missing.
    ReadError,
}

/// Drain `reader` to end of stream, updating shared counters and capture.
///
/// Both child streams run this on their own thread so neither pipe can fill
/// and stall the child while the other is being read. The completion message
/// lets the observer bound its wait for EOF without joining a thread that a
/// grandchild's inherited pipe may be holding open.
///
/// A read error is reported as [`StreamOutcome::ReadError`] rather than as
/// EOF: output that could have shown progress may be missing, so an absent
/// progress signal from this stream cannot support a starvation verdict.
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
                capture_guard.absorb(bytes, |line| observe_line(counters, &line));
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
    capture_guard.finish(|line| observe_line(counters, &line));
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

/// Apply one captured line to the shared counters.
fn observe_line(counters: &Mutex<Counters>, line: &CapturedLine<'_>) {
    let mut guard = lock(counters);
    match line {
        CapturedLine::Line(text) => guard.observe(text),
        CapturedLine::Oversized => {
            guard.oversized_lines = guard.oversized_lines.saturating_add(1);
        }
    }
}
