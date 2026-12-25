//! Bound the source excerpt that a parser-limit diagnostic can print.
//!
//! A renderer asks for the lines around a span, and a manifest line has no
//! length limit. A limit failure therefore answers with a short window of the
//! failing line alone, keeping the true line and column.

use miette::{MietteError, MietteSpanContents, SourceCode, SourceSpan, SpanContents};
use serde_saphyr::Error as YamlError;
use serde_saphyr::granit_parser::ErrorKind;
use serde_saphyr::localizer::ExternalMessageSource;

use crate::manifest::yaml_policy::SIMPLE_KEY_LOOKAHEAD;

/// Characters of the failing line kept on each side of a requested span.
const RADIUS: usize = 40;

/// Report whether the parser stopped because a resource limit was reached.
///
/// A breach found while replaying an alias arrives as `AliasError`, which keeps
/// only the original message, so every `AliasError` counts.
pub(super) fn is_parser_limit(err: &YamlError) -> bool {
    match err.without_snippet() {
        YamlError::Budget { .. }
        | YamlError::AliasReplayCounterOverflow { .. }
        | YamlError::AliasReplayLimitExceeded { .. }
        | YamlError::AliasExpansionLimitExceeded { .. }
        | YamlError::AliasReplayStackDepthExceeded { .. }
        | YamlError::AliasError { .. } => true,
        YamlError::ExternalMessage { source, .. } => matches!(
            &**source,
            ExternalMessageSource::Parser(scan) if matches!(
                scan.kind(),
                ErrorKind::RecursionLimitExceeded
                    | ErrorKind::TooManyComments
                    | ErrorKind::DirectiveByteLimitExceeded { .. }
                    | ErrorKind::TooManyReservedDirectiveParams { .. }
            )
        ),
        _ => false,
    }
}

/// Report whether the scanner rejected syntax on a line too long for a key.
///
/// A key longer than the lookahead limit has no error of its own. Its position
/// decides whether the scanner reports a missing `:`, a misplaced mapping
/// value or an unfinished flow collection, all of which ordinary mistakes also
/// produce. The length of the line is what tells them apart.
fn may_exceed_key_lookahead(err: &YamlError, text: &str, span: &SourceSpan) -> bool {
    let is_syntax_error = matches!(
        err.without_snippet(),
        YamlError::ExternalMessage { source, .. }
            if matches!(&**source, ExternalMessageSource::Parser(_))
    );
    is_syntax_error && line_exceeds(text, span, SIMPLE_KEY_LOOKAHEAD)
}

/// Report whether the line holding the start of `span` is over `limit`
/// characters long, reading no further than it needs to.
fn line_exceeds(text: &str, span: &SourceSpan, limit: usize) -> bool {
    let (Some(before), Some(after)) = (text.get(..span.offset()), text.get(span.offset()..)) else {
        return false;
    };
    before
        .chars()
        .rev()
        .take_while(|&c| !is_line_break(c))
        .chain(after.chars().take_while(|&c| !is_line_break(c)))
        .nth(limit)
        .is_some()
}

/// Report whether `c` ends a YAML line.
const fn is_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r')
}

/// The manifest text behind a YAML diagnostic.
#[derive(Debug)]
pub(super) enum YamlSource {
    /// Show whatever context the renderer asks for.
    Whole(String),
    /// Show only a window of the failing line when context is requested.
    Excerpt(String),
}

impl YamlSource {
    /// Choose the excerpt policy that suits the parser error at `span`.
    pub(super) fn for_error(err: &YamlError, text: &str, span: Option<&SourceSpan>) -> Self {
        if is_parser_limit(err)
            || span.is_some_and(|failing| may_exceed_key_lookahead(err, text, failing))
        {
            Self::Excerpt(text.to_owned())
        } else {
            Self::Whole(text.to_owned())
        }
    }
}

impl SourceCode for YamlSource {
    fn read_span<'a>(
        &'a self,
        span: &SourceSpan,
        context_lines_before: usize,
        context_lines_after: usize,
    ) -> Result<Box<dyn SpanContents<'a> + 'a>, MietteError> {
        match self {
            Self::Whole(text) => text.read_span(span, context_lines_before, context_lines_after),
            // A request without context already returns the span alone, which
            // is what the JSON document reads.
            Self::Excerpt(text) if context_lines_before == 0 && context_lines_after == 0 => {
                text.read_span(span, 0, 0)
            }
            Self::Excerpt(text) => excerpt(text, span),
        }
    }
}

/// Return the window of the span's line, positioned as it is in the manifest.
fn excerpt<'a>(
    text: &'a str,
    span: &SourceSpan,
) -> Result<Box<dyn SpanContents<'a> + 'a>, MietteError> {
    let position = text.read_span(span, 0, 0)?;
    let (start, end) = window(text, span).ok_or(MietteError::OutOfBounds)?;
    let data = text.get(start..end).ok_or(MietteError::OutOfBounds)?;
    // `column` describes the first byte of the data, which may be mid-line.
    // Miette counts columns in bytes.
    let column = position.column().saturating_sub(span.offset() - start);
    Ok(Box::new(MietteSpanContents::new(
        data.as_bytes(),
        (start, end - start).into(),
        position.line(),
        column,
        1,
    )))
}

/// Find the byte range of up to [`RADIUS`] characters either side of `span`.
///
/// The range never leaves the line the span starts on, so a span that crosses
/// a line break is cut there. A span reaching past the end of the text is cut
/// at the end; one that starts past it has no window.
fn window(text: &str, span: &SourceSpan) -> Option<(usize, usize)> {
    let before = text.get(..span.offset())?;
    let after = text.get(span.offset()..)?;
    let start = before
        .char_indices()
        .rev()
        .take_while(|&(_, c)| !is_line_break(c))
        .take(RADIUS)
        .last()
        .map_or_else(|| span.offset(), |(index, _)| index);
    let end = after
        .char_indices()
        .take_while(|&(_, c)| !is_line_break(c))
        .take(span.len().saturating_add(RADIUS))
        .last()
        .map_or_else(
            || span.offset(),
            |(index, c)| span.offset() + index + c.len_utf8(),
        );
    Some((start, end))
}

#[cfg(test)]
mod tests;
