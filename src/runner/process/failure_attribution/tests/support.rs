//! Shared fixtures for the failure-attribution test suites.

use super::super::{MAX_TAIL_BYTES, NinjaFailureOutputTail};
use std::{
    collections::VecDeque,
    io::{self, Write},
};

/// Stable action identity used by valid marker fixtures.
pub(super) const ACTION_IDENTITY: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Retention capacity of the tail under test.
pub(super) const TAIL_CAPACITY: usize = MAX_TAIL_BYTES;

/// Render a valid marker line without its trailing newline.
pub(super) fn marker(entry: usize) -> String {
    format!("netsuke command-list failure: action {ACTION_IDENTITY}, entry {entry}")
}

/// Render a valid LF-terminated marker line.
pub(super) fn marker_line(entry: usize) -> String {
    format!("{}\n", marker(entry))
}

/// Build a tail writer over an owned forwarding sink.
pub(super) const fn tail_writer() -> NinjaFailureOutputTail<Vec<u8>> {
    NinjaFailureOutputTail::new(Vec::new())
}

/// Return the suffix an unbounded input should leave in the ring.
pub(super) fn expected_suffix(bytes: &[u8]) -> Vec<u8> {
    let start = bytes.len().saturating_sub(TAIL_CAPACITY);
    let Some(suffix) = bytes.get(start..) else {
        return Vec::new();
    };
    suffix.to_vec()
}

/// Build a deterministic byte sequence whose positions remain recognisable.
pub(super) fn patterned_bytes(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| u8::try_from(index & 0xff).expect("a masked index always fits a byte"))
        .collect()
}

/// Render the failure the writer recovered, if any.
pub(super) fn attribution(writer: NinjaFailureOutputTail<Vec<u8>>) -> Option<String> {
    writer.into_failure().map(|failure| failure.to_string())
}

/// One write of a multi-chunk attribution scenario.
pub(super) type WriteChunk<'a> = &'a [u8];

/// Run a scenario that writes several chunks and returns the recovered failure.
///
/// A single fixture keeps each scenario declarative: the table states only the
/// bytes written and the expected attribution, while the forwarding and parsing
/// under test proceed exactly as in production.
pub(super) fn recover_after_writes(chunks: &[WriteChunk<'_>]) -> Option<String> {
    let mut writer = tail_writer();
    for chunk in chunks {
        writer
            .write_all(chunk)
            .expect("the vector sink accepts every chunk");
    }
    attribution(writer)
}

/// Run a one-write scenario and return the recovered failure.
pub(super) fn recover_after_write(bytes: &[u8]) -> Option<String> {
    recover_after_writes(&[bytes])
}

/// One scripted response the inner writer gives to a `write` call.
#[derive(Clone, Copy, Debug)]
pub(super) enum ScriptedWrite {
    /// Accept the given prefix length, clamped to the offered bytes.
    AcceptPrefix(usize),
    /// Reject the write with an I/O error.
    Error,
    /// Report one more byte than the caller offered.
    OverReport,
}

/// Writer double that answers each call from a script and records what it saw.
#[derive(Default)]
pub(super) struct ScriptedWriter {
    /// Responses consumed in call order; an exhausted queue accepts everything.
    pub(super) script: VecDeque<ScriptedWrite>,
    /// Bytes accepted by successful prefix writes.
    pub(super) accepted: Vec<u8>,
    /// Number of `write` calls observed.
    pub(super) write_calls: usize,
    /// Number of `flush` calls observed.
    pub(super) flush_calls: usize,
    /// Whether `flush` reports a rejection.
    pub(super) fails_flush: bool,
}

impl ScriptedWriter {
    /// Build a writer whose queue accepts every byte.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Build a writer whose `flush` reports a rejection.
    pub(super) fn failing_flush() -> Self {
        Self {
            fails_flush: true,
            ..Self::default()
        }
    }

    /// Queue one scripted response.
    pub(super) fn respond(&mut self, response: ScriptedWrite) {
        self.script.push_back(response);
    }
}

impl Write for ScriptedWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.write_calls = self.write_calls.saturating_add(1);
        match self
            .script
            .pop_front()
            .unwrap_or(ScriptedWrite::AcceptPrefix(bytes.len()))
        {
            ScriptedWrite::AcceptPrefix(requested) => {
                let count = requested.min(bytes.len());
                let Some(prefix) = bytes.get(..count) else {
                    return Err(io::Error::other("scripted prefix is outside the input"));
                };
                self.accepted.extend_from_slice(prefix);
                Ok(count)
            }
            ScriptedWrite::Error => Err(io::Error::other("scripted write failure")),
            ScriptedWrite::OverReport => Ok(bytes.len().saturating_add(1)),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_calls = self.flush_calls.saturating_add(1);
        if self.fails_flush {
            Err(io::Error::other("scripted flush failure"))
        } else {
            Ok(())
        }
    }
}
