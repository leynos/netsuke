//! Strict incremental UTF-8 validation for bounded reads.
//!
//! `linecount` must prove that a stream is UTF-8 text while it counts, without
//! retaining the input. [`StrictUtf8Decoder`] wraps `encoding_rs`'s streaming
//! UTF-8 decoder in its no-replacement mode and writes decoded characters into
//! a fixed, caller-owned scratch buffer that the counter discards. The decoder
//! retains only the bytes of a split scalar, so the retained state is constant
//! and no buffer grows with the length of a line.

use camino::Utf8Path;
use encoding_rs::{Decoder, DecoderResult, UTF_8};
use minijinja::Error;

use super::invalid_utf8_error;
use crate::localization::{self, keys};

/// Smallest scratch buffer that can accept one four-byte UTF-8 scalar.
///
/// `encoding_rs` documents that a UTF-8 destination must hold at least four
/// bytes; a smaller slice can make it report `OutputFull` without consuming
/// input, the infinite loop the crate's own documentation warns about.
pub(super) const MIN_SCRATCH_BYTES: usize = 4;

/// Scratch bytes the production caller reserves for discarded decoded output.
///
/// The value is fixed, so retained state cannot grow with the input. It is
/// large enough to amortize decoder calls over many scalars instead of paying
/// the four-byte minimum's call per character.
pub(super) const PRODUCTION_SCRATCH_BYTES: usize = 1024;

/// Consecutive `OutputFull` steps that may write output without reading input.
///
/// `encoding_rs` guarantees that a UTF-8 destination of at least four bytes
/// lets the decoder consume input whenever it produces output, so a healthy
/// decoder resets this count on every step that reads. The bound turns a
/// hypothetical regression into a localized diagnostic instead of an endless
/// loop.
pub(super) const MAX_OUTPUT_ONLY_STEPS: usize = 8;

// A production scratch smaller than one scalar could stall the decoder, so
// refuse the configuration at build time rather than relying on the runtime
// diagnostic for a value this crate chooses. `tests/ui/` holds the compile-fail
// fixture that trips the same assertion.
const _: () = assert!(
    PRODUCTION_SCRATCH_BYTES >= MIN_SCRATCH_BYTES,
    "the production UTF-8 scratch must hold at least one four-byte scalar"
);

/// How far one `OutputFull` decode step moved the decoder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OutputFullProgress {
    /// The step consumed at least one input byte.
    Consumed,
    /// The step wrote output but consumed no input.
    OutputOnly,
    /// The step neither consumed input nor wrote output.
    Stalled,
}

/// Classify one `OutputFull` step and carry its output-only run length.
///
/// `output_only_steps` is the number of consecutive previous steps that wrote
/// output without reading input. A step that reads resets it; one that only
/// writes extends it; one that does neither, or extends a run past
/// [`MAX_OUTPUT_ONLY_STEPS`], is a stall. Keeping the rule pure lets both
/// stall conditions be tested without provoking them in the decoder.
#[must_use]
pub(super) const fn classify_output_full(
    read: usize,
    written: usize,
    output_only_steps: usize,
) -> (OutputFullProgress, usize) {
    match (read, written) {
        (0, 0) => (OutputFullProgress::Stalled, output_only_steps),
        (0, _) if output_only_steps >= MAX_OUTPUT_ONLY_STEPS => {
            (OutputFullProgress::Stalled, output_only_steps)
        }
        (0, _) => (OutputFullProgress::OutputOnly, output_only_steps + 1),
        _ => (OutputFullProgress::Consumed, 0),
    }
}

/// The fixed inputs to one decode call beyond the buffers themselves.
///
/// Both fields are `Copy`, so the context is passed by value without moving
/// anything the caller still needs.
#[derive(Clone, Copy)]
struct DecodeContext<'a> {
    /// Whether `encoding_rs` should finalize the stream after this input.
    last: bool,
    /// Path quoted by any diagnostic this call raises.
    path: &'a Utf8Path,
}

/// Advance the retry state after an `OutputFull` result.
///
/// Returns the next output-only run length, or the stall diagnostic when the
/// step cannot make progress.
fn retry_after_output_full(
    read: usize,
    written: usize,
    output_only_steps: usize,
    path: &Utf8Path,
) -> Result<usize, Error> {
    let (progress, next_steps) = classify_output_full(read, written, output_only_steps);
    if progress == OutputFullProgress::Stalled {
        return Err(decoder_stalled_error(path));
    }
    Ok(next_steps)
}

/// Incremental strict UTF-8 validator with constant retained state.
///
/// The decoder is created without BOM handling, so a leading UTF-8 byte-order
/// mark is decoded as the content character U+FEFF and is never stripped or
/// reinterpreted. Malformed input is fatal: no replacement character is
/// produced, and an incomplete sequence still pending when the stream ends is
/// rejected by [`Self::finish`].
pub(super) struct StrictUtf8Decoder {
    /// The underlying streaming decoder.
    decoder: Decoder,
    /// Decode steps taken so far, recorded only for termination assertions.
    #[cfg(test)]
    steps: usize,
}

impl StrictUtf8Decoder {
    /// Create a decoder that treats a byte-order mark as content.
    #[must_use]
    pub(super) fn new() -> Self {
        Self {
            decoder: UTF_8.new_decoder_without_bom_handling(),
            #[cfg(test)]
            steps: 0,
        }
    }

    /// Validate `chunk`, discarding its decoded characters into `scratch`.
    ///
    /// An empty chunk is accepted and leaves the decoder's pending state
    /// untouched, so a caller may pass whatever a read returned.
    ///
    /// # Errors
    ///
    /// Returns the invalid-UTF-8 diagnostic when `chunk` is malformed or
    /// completes a sequence an earlier chunk left split. Returns the
    /// decoder-stalled diagnostic when `scratch` is smaller than
    /// [`MIN_SCRATCH_BYTES`] or when the decoder stops making progress.
    pub(super) fn push(
        &mut self,
        chunk: &[u8],
        scratch: &mut [u8],
        path: &Utf8Path,
    ) -> Result<(), Error> {
        self.decode(chunk, scratch, DecodeContext { last: false, path })
    }

    /// Finish the stream, rejecting a trailing incomplete sequence.
    ///
    /// Consumes the decoder because `encoding_rs` forbids using one again once
    /// a `last = true` call has returned.
    ///
    /// # Errors
    ///
    /// Returns the invalid-UTF-8 diagnostic when the stream ends inside a
    /// multi-byte sequence, or the decoder-stalled diagnostic under the same
    /// conditions as [`Self::push`].
    pub(super) fn finish(mut self, scratch: &mut [u8], path: &Utf8Path) -> Result<(), Error> {
        self.decode(&[], scratch, DecodeContext { last: true, path })
    }

    /// Feed `input` to the decoder until it is consumed or fails.
    ///
    /// `OutputFull` leaves the unread suffix unconsumed, which the documented
    /// `encoding_rs` contract requires the caller to resubmit. Correctness
    /// rests only on that contract and the four-byte destination minimum, not
    /// on the crate's internal buffer arithmetic.
    fn decode(
        &mut self,
        mut input: &[u8],
        scratch: &mut [u8],
        context: DecodeContext<'_>,
    ) -> Result<(), Error> {
        if scratch.len() < MIN_SCRATCH_BYTES {
            return Err(decoder_stalled_error(context.path));
        }
        let mut output_only_steps = 0_usize;
        loop {
            let (result, read, written) =
                self.decoder
                    .decode_to_utf8_without_replacement(input, scratch, context.last);
            match result {
                DecoderResult::InputEmpty => return Ok(()),
                DecoderResult::Malformed(_, _) => {
                    return Err(invalid_utf8_error(context.path));
                }
                DecoderResult::OutputFull => {
                    output_only_steps =
                        retry_after_output_full(read, written, output_only_steps, context.path)?;
                }
            }
            input = input.get(read..).unwrap_or(&[]);
            #[cfg(test)]
            {
                self.steps += 1;
            }
        }
    }

    /// Number of decode steps taken so far, for termination assertions.
    #[cfg(test)]
    pub(super) const fn steps(&self) -> usize {
        self.steps
    }
}

/// Build the localized diagnostic for a decoder that cannot make progress.
fn decoder_stalled_error(path: &Utf8Path) -> Error {
    Error::new(
        minijinja::ErrorKind::InvalidOperation,
        localization::message(keys::STDLIB_PATH_CONTENTS_UTF8_DECODER_STALLED)
            .with_arg("path", path.as_str())
            .to_string(),
    )
}
