//! Assemble bounded lines from one stream's byte chunks.
//!
//! The assembler owns the line cap and the retained diagnostic prefix. It
//! emits [`CapturedLine`] values and leaves recognition and counting to
//! `recognise`, and the read loop to `drain`.

use std::borrow::Cow;

/// Longest line kept for recognition; longer lines are discarded and counted.
pub(super) const MAX_LINE_BYTES: usize = 8 * 1024;

/// Bytes of each stream retained for failure diagnostics.
pub(super) const RETAINED_BYTES: usize = 16 * 1024 * 1024;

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
