//! Bounded extraction of command-list failure attribution from Ninja output.

use crate::ninja_gen::command_list::COMMAND_LIST_FAILURE_PREFIX;
use circular_buffer::CircularBuffer;
use std::io::{self, Write};

use super::streaming::{ForwardRoute, ForwardStats, forward_child_output};

/// Maximum number of trailing output bytes retained for a failure report.
const MAX_TAIL_BYTES: usize = 512;

/// Forward stderr while retaining only the bounded command-list failure marker.
pub(super) fn forward_stderr_with_attribution<R, W>(
    reader: R,
    output: W,
    route: ForwardRoute<'_>,
) -> (ForwardStats, Option<CommandListFailure>)
where
    R: io::Read,
    W: Write,
{
    let mut attribution_writer = FailureAttributionWriter::new(output);
    let stats = forward_child_output(reader, &mut attribution_writer, route);
    (stats, attribution_writer.into_failure())
}

/// Retain only Ninja's trailing output, where it relays failed subcommand
/// diagnostics after the command itself has completed.
///
/// Ninja merges a subcommand's stderr into its own stdout. Retaining a small
/// tail lets the process boundary recover the generated failure marker after a
/// non-zero exit without examining or line-buffering ordinary command output.
/// The tail is a fixed [`CircularBuffer`] of the bytes the wrapped writer
/// accepted, so its capacity is a type parameter rather than a property of a
/// draining algorithm. The marker check is syntactic: it recognizes the
/// marker's shape and does not authenticate where those bytes came from.
/// Issue #1018 owns that trust boundary.
pub(super) struct NinjaFailureOutputTail<W> {
    /// Wrapped writer receiving the full forwarded output.
    inner: W,
    /// Fixed-size ring of accepted trailing output bytes, oldest first.
    tail: CircularBuffer<MAX_TAIL_BYTES, u8>,
}

impl<W> NinjaFailureOutputTail<W> {
    /// Wrap `inner`, retaining an initially empty output tail.
    pub(super) const fn new(inner: W) -> Self {
        Self {
            inner,
            tail: CircularBuffer::new(),
        }
    }

    /// Extract a bounded marker only after Ninja has reported a failure.
    pub(super) fn into_failure(self) -> Option<CommandListFailure> {
        let (retained, retained_len) = self.retained_bytes();
        let (filled, _) = retained.split_at(retained_len);
        filled
            .split(|byte| *byte == b'\n')
            .filter_map(parse_marker)
            .next_back()
    }

    /// Copy the ring's logical contents into a bounded stack buffer.
    ///
    /// `as_slices` yields the ring's contents in logical order as two pieces,
    /// split where the ring wrapped. The copy keeps marker parsing on one
    /// contiguous borrow without joining the pieces on the heap.
    fn retained_bytes(&self) -> ([u8; MAX_TAIL_BYTES], usize) {
        let (front, back) = self.tail.as_slices();
        let mut retained = [0_u8; MAX_TAIL_BYTES];
        let (front_slot, remaining) = retained.split_at_mut(front.len());
        front_slot.copy_from_slice(front);
        let (back_slot, _) = remaining.split_at_mut(back.len());
        back_slot.copy_from_slice(back);
        (retained, front.len() + back.len())
    }

    /// Report how many bytes the ring currently retains.
    #[cfg(test)]
    const fn tail_len(&self) -> usize {
        self.tail.len()
    }

    /// Return the retained bytes in logical order as an owned buffer.
    #[cfg(test)]
    fn retained(&self) -> Vec<u8> {
        let (front, back) = self.tail.as_slices();
        front.iter().chain(back).copied().collect()
    }
}

impl<W: Write> Write for NinjaFailureOutputTail<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.inner.write(bytes)?;
        let Some(written) = bytes.get(..count) else {
            return Err(io::Error::other("writer reported an invalid byte count"));
        };
        self.tail.extend_from_slice(written);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Writer forwarding bytes while observing bounded command-list failure markers.
pub(super) struct FailureAttributionWriter<W> {
    /// Wrapped writer receiving the full forwarded output.
    inner: W,
    /// Bytes of the current line, capped at `MAX_LINE_BYTES`.
    pending: Vec<u8>,
    /// Last attributed failure marker observed, if any.
    failure: Option<CommandListFailure>,
}

/// Safe, fixed-shape failure details emitted by command-list lowering.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CommandListFailure {
    /// Stable hashed action identity, never the manifest command content.
    action_identity: String,
    /// One-based command-list entry position.
    entry_index: usize,
}

impl CommandListFailure {
    /// Stable hashed action identity, never the manifest command content.
    pub(super) fn action_identity(&self) -> &str {
        &self.action_identity
    }

    /// One-based command-list entry position.
    pub(super) const fn entry_index(&self) -> usize {
        self.entry_index
    }
}

impl std::fmt::Display for CommandListFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{COMMAND_LIST_FAILURE_PREFIX}{}, entry {}",
            self.action_identity, self.entry_index
        )
    }
}

impl<W> FailureAttributionWriter<W> {
    /// Maximum length of one retained snippet line, in bytes.
    const MAX_LINE_BYTES: usize = 128;

    /// Wrap `inner` with no attribution observed yet.
    pub(super) const fn new(inner: W) -> Self {
        Self {
            inner,
            pending: Vec::new(),
            failure: None,
        }
    }

    /// Consume the writer and return the last attributed failure marker.
    pub(super) fn into_failure(self) -> Option<CommandListFailure> {
        self.failure
    }

    /// Split `bytes` into lines, recording each completed line.
    fn observe(&mut self, bytes: &[u8]) {
        for segment in super::newline::segments(bytes) {
            let complete = segment.strip_suffix(b"\n");
            let fragment = complete.unwrap_or(segment);
            let available = Self::MAX_LINE_BYTES - self.pending.len();
            self.pending
                .extend_from_slice(fragment.split_at(available.min(fragment.len())).0);
            if complete.is_some() {
                self.record_line();
                self.pending.clear();
            }
        }
    }

    /// Record the pending line as an attribution when it carries a marker.
    fn record_line(&mut self) {
        if let Some(failure) = parse_marker(&self.pending) {
            self.failure = Some(failure);
        }
    }
}

/// Parse a bounded command-list failure marker from one line of bytes.
fn parse_marker(bytes: &[u8]) -> Option<CommandListFailure> {
    let line = std::str::from_utf8(bytes).ok()?;
    let (action, entry_text) = line
        .strip_prefix(COMMAND_LIST_FAILURE_PREFIX)?
        .split_once(", entry ")?;
    let entry = entry_text.parse::<usize>().ok()?;
    if is_action_identity(action) && entry > 0 {
        Some(CommandListFailure {
            action_identity: action.to_owned(),
            entry_index: entry,
        })
    } else {
        None
    }
}

/// Return whether `value` has the fixed 64-hex-digit action identity shape.
fn is_action_identity(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl<W: Write> Write for FailureAttributionWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.inner.write(bytes)?;
        let Some(written) = bytes.get(..count) else {
            return Err(io::Error::other("writer reported an invalid byte count"));
        };
        self.observe(written);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests;
