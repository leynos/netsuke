//! Bound the source excerpt that a parser-limit diagnostic can print.
//!
//! A renderer asks for the lines around a span, and a manifest line has no
//! length limit. A limit failure therefore answers with a short window of the
//! failing line alone, keeping the true line and column.

use miette::{MietteError, MietteSpanContents, SourceCode, SourceSpan, SpanContents};
use serde_saphyr::Error as YamlError;
use serde_saphyr::granit_parser::ErrorKind;
use serde_saphyr::localizer::ExternalMessageSource;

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

/// The manifest text behind a YAML diagnostic.
#[derive(Debug)]
pub(super) enum YamlSource {
    /// Show whatever context the renderer asks for.
    Whole(String),
    /// Show only a window of the failing line when context is requested.
    Excerpt(String),
}

impl YamlSource {
    /// Choose the excerpt policy that suits the parser error.
    pub(super) fn for_error(err: &YamlError, text: &str) -> Self {
        if is_parser_limit(err) {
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
    Ok(Box::new(MietteSpanContents::new(
        data.as_bytes(),
        (start, end - start).into(),
        position.line(),
        position.column(),
        1,
    )))
}

/// Find the byte range of up to [`RADIUS`] characters either side of `span`.
///
/// The range never leaves the line the span starts on.
fn window(text: &str, span: &SourceSpan) -> Option<(usize, usize)> {
    let is_line_break = |c: char| c == '\n' || c == '\r';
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
mod tests {
    //! Unit tests for limit classification and the excerpt window.
    use super::{RADIUS, is_parser_limit, window};
    use crate::manifest::ManifestValue;
    use anyhow::{Result, anyhow, ensure};
    use rstest::rstest;

    /// Scanner limits are reported as parser messages, not budget breaches.
    #[rstest]
    #[case::flow_nesting(format!("a: {}0{}\n", "[".repeat(300), "]".repeat(300)), true)]
    #[case::directive_params(format!("%FOO {}\n--- 0\n", "p ".repeat(2_000)), true)]
    #[case::syntax_error(String::from("a: ]\n"), false)]
    fn scanner_limits_are_parser_limits(
        #[case] yaml: String,
        #[case] expected: bool,
    ) -> Result<()> {
        let Err(err) = serde_saphyr::from_str::<ManifestValue>(&yaml) else {
            return Err(anyhow!("expected the parser to reject the input"));
        };
        ensure!(
            is_parser_limit(&err) == expected,
            "limit classification should be {expected} for {err:?}"
        );
        Ok(())
    }

    /// The window keeps to the span's line and cuts on character boundaries.
    #[rstest]
    #[case::short_line("ab\ncde\nfg", 4, "cde")]
    #[case::crlf("ab\r\ncde\r\nfg", 5, "cde")]
    #[case::first_line("abc", 0, "abc")]
    fn window_stays_on_the_failing_line(
        #[case] text: &str,
        #[case] offset: usize,
        #[case] expected: &str,
    ) -> Result<()> {
        let (start, end) = window(text, &(offset, 1).into())
            .ok_or_else(|| anyhow!("the span lies inside the text"))?;
        ensure!(
            text.get(start..end) == Some(expected),
            "unexpected window {start}..{end}"
        );
        Ok(())
    }

    /// A long multibyte line is cut to the radius on both sides of the span.
    #[test]
    fn window_counts_characters_not_bytes() -> Result<()> {
        let side = "é".repeat(RADIUS * 3);
        let text = format!("{side}[{side}");
        let (start, end) = window(&text, &(side.len(), 1).into())
            .ok_or_else(|| anyhow!("the span lies inside the text"))?;
        let kept = format!("{}[{}", "é".repeat(RADIUS), "é".repeat(RADIUS));
        ensure!(
            text.get(start..end) == Some(kept.as_str()),
            "unexpected window {start}..{end}"
        );
        Ok(())
    }
}
