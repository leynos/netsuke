//! Bound zero-context source lookups for the JSON projection of check findings.
//!
//! A checkpoint every KiB avoids storing a machine word per newline on dense
//! input. Human renderers asking for surrounding lines keep miette's windowing.

use std::sync::OnceLock;

use memchr::memchr2_iter;
use miette::{MietteError, MietteSpanContents, SourceCode, SourceSpan, SpanContents};

/// Bound the unindexed tail examined for each endpoint.
const BLOCK_BYTES: usize = 1024;

/// State at a byte boundary, before the next byte has been consumed.
#[derive(Clone, Copy, Default)]
struct LineCheckpoint {
    /// Number of complete line terminators in the prefix.
    line: usize,
    /// Absolute byte offset immediately after the last terminator.
    start: usize,
}

impl LineCheckpoint {
    /// Count CR and LF as terminators, charging a CRLF pair only at its LF.
    fn advance(&mut self, bytes: &[u8], base: usize, block: &[u8]) {
        for relative in memchr2_iter(b'\r', b'\n', block) {
            let after = base + relative + 1;
            if !splits_crlf(bytes, after) {
                self.line += 1;
                self.start = after;
            }
        }
    }
}

/// Detect a boundary inside a CRLF pair, including across index blocks.
fn splits_crlf(bytes: &[u8], boundary: usize) -> bool {
    bytes.get(boundary) == Some(&b'\n')
        && boundary.checked_sub(1).and_then(|i| bytes.get(i)) == Some(&b'\r')
}

/// Share one lazy index across all diagnostics of the same check report.
pub(super) struct IndexedSource {
    /// Unmodified source, also used for context requests.
    text: String,
    /// The origin followed by one checkpoint per complete block.
    index: OnceLock<Vec<LineCheckpoint>>,
}

impl IndexedSource {
    /// Take ownership without indexing clean reports.
    pub(super) const fn new(text: String) -> Self {
        Self {
            text,
            index: OnceLock::new(),
        }
    }

    /// Scan the manifest once when a zero-context read first needs a position.
    fn checkpoints(&self) -> Vec<LineCheckpoint> {
        let bytes = self.text.as_bytes();
        let (blocks, _) = bytes.as_chunks::<BLOCK_BYTES>();
        let mut entries = Vec::with_capacity(blocks.len() + 1);
        let mut position = LineCheckpoint::default();
        entries.push(position);
        for (number, block) in blocks.iter().enumerate() {
            position.advance(bytes, number * BLOCK_BYTES, block);
            entries.push(position);
        }
        entries
    }

    /// Resolve a byte offset using the nearest checkpoint and a sub-block tail.
    fn position(&self, offset: usize) -> Option<LineCheckpoint> {
        let number = offset.checked_div(BLOCK_BYTES)?;
        let base = number * BLOCK_BYTES;
        let bytes = self.text.as_bytes();
        let tail = bytes.get(base..offset)?;
        let mut position = *self.index.get_or_init(|| self.checkpoints()).get(number)?;
        position.advance(bytes, base, tail);
        Some(position)
    }

    /// Reproduce miette's zero-context window without walking to the label.
    fn contents(&self, span: &SourceSpan) -> Option<MietteSpanContents<'_>> {
        let bytes = self.text.as_bytes();
        let start = span.offset();
        let requested = start.checked_add(span.len())?;
        // Miette reads the first byte for an empty anchor at the origin,
        // and consumes both bytes if its final byte is a CR followed by LF.
        let minimum = requested.max(usize::from(!bytes.is_empty()));
        let end = minimum + usize::from(splits_crlf(bytes, minimum));
        let data = bytes.get(start..end)?;
        let position = self.position(start)?;
        let column = start - position.start - usize::from(splits_crlf(bytes, start));
        Some(MietteSpanContents::new(
            data,
            (start, data.len()).into(),
            position.line,
            column,
            self.position(end)?.line,
        ))
    }
}

impl SourceCode for IndexedSource {
    fn read_span<'a>(
        &'a self,
        span: &SourceSpan,
        before: usize,
        after: usize,
    ) -> Result<Box<dyn SpanContents<'a> + 'a>, MietteError> {
        if before != 0 || after != 0 {
            return self.text.read_span(span, before, after);
        }
        let contents = self.contents(span).ok_or(MietteError::OutOfBounds)?;
        Ok(Box::new(contents))
    }
}

#[cfg(test)]
mod tests;
