//! Project labelled windows with one snippet allowance per JSON document.
//!
//! Check findings are ordered by source offset. Several rules report many
//! findings on the same directive or target. Retain just the previous window
//! so those findings do not each decode and walk the entire labelled text.

use std::iter::Peekable;
use std::str::Chars;

use miette::{LabeledSpan, SourceSpan, SpanContents};

use super::DiagnosticSpan;

/// Carry one borrowed window and the remaining publication budget.
pub(crate) struct Projection<'a> {
    /// UTF-8 bytes still available before JSON escaping.
    remaining: usize,
    /// Derived values only. Each new label still reads its own source metadata.
    previous: Option<Window<'a>>,
    /// Instrument actual cache misses without timing or global counters.
    #[cfg(test)]
    pub(super) measured_bytes: usize,
}

/// Reuse only the computations that depend on these immutable input bytes.
struct Window<'a> {
    /// The provider lends this slice for the lifetime of the diagnostic.
    bytes: &'a [u8],
    /// The requested range can differ from the window provided.
    requested: SourceSpan,
    /// The provider's zero-based position for the first byte.
    origin: (usize, usize),
    /// First line, before applying this label's available allowance.
    first_line: Option<&'a str>,
    /// One-based start and end coordinates.
    coordinates: (u32, u32, u32, u32),
}

impl<'a> Window<'a> {
    /// Decode and measure a new window once, borrowing even wide spans.
    fn measure(bytes: &'a [u8], requested: SourceSpan, origin: (usize, usize)) -> Self {
        let text = std::str::from_utf8(bytes).ok();
        Self {
            bytes,
            requested,
            origin,
            first_line: text
                .and_then(|value| value.lines().next())
                .map(|line| line.trim_end_matches('\r')),
            coordinates: span_position(text, origin, &requested),
        }
    }

    /// Match both slice identity and length without comparing the full text.
    fn matches(&self, bytes: &[u8], requested: SourceSpan, origin: (usize, usize)) -> bool {
        std::ptr::eq(self.bytes, bytes) && self.requested == requested && self.origin == origin
    }
}

impl<'a> Projection<'a> {
    /// Start a fresh document without carrying any prior source or charge.
    pub(crate) const fn new() -> Self {
        Self {
            remaining: 256 * 1024,
            previous: None,
            #[cfg(test)]
            measured_bytes: 0,
        }
    }

    /// Build a serializable span using the same read that supplied the source name.
    pub(super) fn build_span(
        &mut self,
        label: &LabeledSpan,
        contents: &dyn SpanContents<'a>,
        previous_primary: Option<&DiagnosticSpan>,
    ) -> DiagnosticSpan {
        let bytes = contents.data();
        let origin = (contents.line(), contents.column());
        let requested = *label.inner();
        let window = match self.previous.as_ref() {
            Some(previous) if previous.matches(bytes, requested, origin) => previous,
            _ => {
                #[cfg(test)]
                {
                    self.measured_bytes += bytes.len();
                }
                self.previous
                    .insert(Window::measure(bytes, requested, origin))
            }
        };
        // Only a readable primary replaces the duplicate. Its predecessor still
        // appears once in labels, so return only the second occurrence's charge.
        if label.primary()
            && let Some(previous) = previous_primary.and_then(|span| span.snippet.as_deref())
        {
            self.remaining += previous.len();
        }
        let snippet = span_snippet(window.first_line, label.primary(), &mut self.remaining);
        let (line, column, end_line, end_column) = window.coordinates;
        DiagnosticSpan {
            label: label.label().map(ToOwned::to_owned),
            offset: label.offset(),
            length: label.len(),
            line,
            column,
            end_line,
            end_column,
            snippet,
        }
    }
}

/// Charge the emitted copies even when the same label was just rendered.
fn span_snippet(
    line: Option<&str>,
    primary: bool,
    remaining: &mut usize,
) -> Option<std::rc::Rc<str>> {
    // Serde writes a primary snippet twice even though its allocation is shared.
    let copies = if primary { 2 } else { 1 };
    let allowance = remaining.checked_div(copies)?.min(1024);
    if allowance == 0 {
        return None;
    }
    let first_line = line?;
    let end = first_line.floor_char_boundary(allowance);
    *remaining -= end * copies;
    first_line.get(..end).map(std::rc::Rc::from)
}

/// Return the 1-based (start line, column) and (end line, column) positions.
fn span_position(
    text: Option<&str>,
    (start_line, start_column): (usize, usize),
    span: &SourceSpan,
) -> (u32, u32, u32, u32) {
    let line = to_u32(start_line + 1);
    let column = to_u32(start_column + 1);

    let Some(exact_span) = exact_span_text(text, start_column, span) else {
        return (line, column, line, column);
    };
    let (end_line, end_column) = end_position(start_line, start_column, exact_span);
    (line, column, end_line, end_column)
}

/// Return the exact text a span covers within the contents.
fn exact_span_text<'a>(text: Option<&'a str>, column: usize, span: &SourceSpan) -> Option<&'a str> {
    let data = text?;
    let start = byte_index_for_column(data, column)?;
    let end = start.checked_add(span.len())?;
    data.get(start..end)
}

/// Return the byte index of a column within a one-line text.
fn byte_index_for_column(text: &str, column: usize) -> Option<usize> {
    let line_end = text.find('\n').unwrap_or(text.len());
    let line = text.get(..line_end)?;
    Some(
        line.char_indices()
            .nth(column)
            .map_or(line.len(), |(index, _)| index),
    )
}

/// Return whether `current` starts a CRLF pair, peeking without consuming.
fn should_skip_crlf(current: char, chars: &mut Peekable<Chars<'_>>) -> bool {
    current == '\r' && chars.peek().is_some_and(|next| *next == '\n')
}

/// Advance the walking position over `text`, counting lines and columns.
fn end_position(start_line: usize, start_column: usize, text: &str) -> (u32, u32) {
    let mut line = start_line;
    let mut column = start_column;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if should_skip_crlf(ch, &mut chars) {
            continue;
        }
        if ch == '\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }

    (to_u32(line + 1), to_u32(column + 1))
}

/// Convert a `usize` to `u32`, saturating at the maximum value.
fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
