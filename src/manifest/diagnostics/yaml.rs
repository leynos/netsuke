//! YAML parsing diagnostics and helper utilities.
//!
//! This module converts `serde_saphyr` parse errors into [`miette`]
//! diagnostics with source spans and contextual hints for common YAML
//! mistakes such as tab indentation. The public entry point is
//! [`map_yaml_error`], which accepts a manifest name and source buffer to
//! generate actionable error messages for callers.

// Module-level suppression for version-dependent lint false positives from
// miette/thiserror derive macros. The unused_assignments lint fires in some
// Rust versions but not others. Since `#[expect]` fails when the lint doesn't
// fire, and `unfulfilled_lint_expectations` cannot be expected, we must use
// `#[allow]` here. FIXME: remove once upstream is fixed.
#![allow(
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    unused_assignments
)]

use super::excerpt::YamlSource;
use super::{ManifestName, ManifestSource};
use crate::localization::{self, LocalizedMessage, keys};
use crate::manifest::hints::YAML_HINTS;
use miette::{Diagnostic, NamedSource, SourceSpan};
use serde_saphyr::{Error as YamlError, Location, SnippetMode};
use thiserror::Error;

/// Netsuke-owned summary of a `serde_saphyr` parse error.
///
/// A `serde_saphyr::Error` renders its `Display` output with an annotated
/// source snippet embedded. Netsuke already carries structured source, span,
/// and label fields, so serialising the raw error would duplicate the excerpt
/// and tie the diagnostic JSON payload to an upstream presentation detail.
/// This wrapper stores only the normalized, snippet-free summary, and holds no
/// reference to the original error so it cannot re-enter the source chain.
#[derive(Debug, Error)]
#[error("{message}")]
struct YamlErrorSummary {
    /// Normalized parse summary without source excerpts.
    message: String,
}

/// Render a `serde_saphyr` error without its annotated source snippet.
///
/// The default `Display` implementation embeds a source excerpt whose exact
/// shape is an upstream presentation choice. Rendering through
/// [`SnippetMode::Off`] yields a plain, location-suffixed summary that is
/// stable across `serde-saphyr` releases.
fn render_yaml_error_summary(err: &YamlError) -> String {
    let formatter = serde_saphyr::DefaultMessageFormatter;
    let options = serde_saphyr::render_options! {
        formatter: &formatter,
        snippets: SnippetMode::Off,
    };
    err.render_with_options(options)
}

/// Convert a `serde_saphyr` location to a byte index within the source.
fn location_to_index(src: &ManifestSource, loc: Location) -> usize {
    byte_index(src, loc)
}

/// Resolve a `serde_saphyr` line and column location to a byte offset.
fn byte_index(src: &ManifestSource, loc: Location) -> usize {
    byte_index_components(src.as_ref(), loc.line(), loc.column())
}

/// Reconstruct the byte offset for a `serde_saphyr::Location`.
///
/// `serde_saphyr` exposes only line and column accessors, so we derive the
/// byte index by iterating over the manifest source directly. The logic clamps
/// offsets that exceed the current line and tolerates both Unix (`\n`) and
/// Windows (`\r\n`) newlines.
fn byte_index_components(src: &str, line: u64, column: u64) -> usize {
    let target_line = usize::try_from(line.saturating_sub(1)).unwrap_or(usize::MAX);
    let target_column = usize::try_from(column.saturating_sub(1)).unwrap_or(usize::MAX);
    let mut offset = 0usize;
    for (idx, segment) in src.split_inclusive('\n').enumerate() {
        if idx == target_line {
            let without_newline = segment.strip_suffix('\n').unwrap_or(segment);
            let cleaned_line = without_newline
                .strip_suffix('\r')
                .unwrap_or(without_newline);
            let column_offset = cleaned_line
                .char_indices()
                .nth(target_column)
                .map_or(cleaned_line.len(), |(byte_idx, _)| byte_idx);
            return offset + column_offset;
        }
        offset += segment.len();
    }
    src.len()
}

/// Build the `SourceSpan` covering the character at a location.
fn to_span(src: &ManifestSource, loc: Location) -> SourceSpan {
    let at = location_to_index(src, loc);
    let bytes = src.as_ref().as_bytes();
    let is_line_break = |b: u8| b == b'\n' || b == b'\r';
    let (start, end) = match bytes.get(at) {
        Some(&b) if !is_line_break(b) => (at, at + 1),
        _ => {
            let start = if at > 0 && bytes.get(at - 1).is_some_and(|p| !is_line_break(*p)) {
                at - 1
            } else {
                at
            };
            (start, at)
        }
    };
    let len = end.saturating_sub(start);
    #[expect(clippy::useless_conversion, reason = "future-proof span length type")]
    SourceSpan::new(start.into(), len.into())
}

/// Diagnostic for a `serde_saphyr` YAML parse error.
#[derive(Debug, Error, Diagnostic)]
#[error("{message}")]
#[diagnostic(code(netsuke::yaml::parse))]
struct YamlDiagnostic {
    /// Manifest source text labelled with the manifest name.
    #[source_code]
    src: NamedSource<YamlSource>,
    /// Byte span of the offending location, when reported.
    #[label("{label}")]
    span: Option<SourceSpan>,
    /// Localized span label.
    label: LocalizedMessage,
    /// Optional localized hint, such as the tab-indentation suggestion.
    #[help]
    help: Option<LocalizedMessage>,
    /// Normalized summary of the underlying `serde_saphyr` error.
    #[source]
    source: YamlErrorSummary,
    /// Localized parse summary.
    message: LocalizedMessage,
}

/// Report whether the error's line begins with tab whitespace.
fn has_tab_indent(src: &ManifestSource, location: Option<Location>) -> bool {
    let Some(actual_loc) = location else {
        return false;
    };
    let line_idx = usize::try_from(actual_loc.line().saturating_sub(1)).unwrap_or(usize::MAX);
    let line = src.as_ref().lines().nth(line_idx).unwrap_or("");
    line.chars()
        .take_while(|c| c.is_whitespace())
        .any(|c| c == '\t')
}

/// Return a localized hint for a normalized parser summary, preferring the
/// tab-indent suggestion.
///
/// The inbound summary is the snippet-free rendering, which carries the same
/// parser prose the hint needles are matched against.
fn hint_for(
    err_str: &str,
    src: &ManifestSource,
    loc: Option<Location>,
) -> Option<LocalizedMessage> {
    if has_tab_indent(src, loc) {
        return Some(localization::message(keys::MANIFEST_YAML_HINT_TABS));
    }
    let lower = err_str.to_lowercase();
    YAML_HINTS
        .iter()
        .find(|(needle, _)| lower.contains(*needle))
        .map(|(_, key)| localization::message(key))
}

/// Map a `serde_saphyr` YAML parse error into a [`miette`] diagnostic.
///
/// The diagnostic includes the offending span when `serde_saphyr` reports byte
/// offsets, and attempts to attach contextual hints for common mistakes such as
/// tab indentation.
///
/// The parser's own summary is normalized through the snippet-free renderer so
/// that Netsuke's diagnostic JSON stays a function of its structured fields
/// rather than of an upstream rendering format. Only the location and the
/// summary are carried into the diagnostic; the raw error is not retained, so
/// the caller keeps ownership of it.
#[must_use]
pub fn map_yaml_error(
    err: &YamlError,
    src: &ManifestSource,
    name: &ManifestName,
) -> Box<dyn Diagnostic + Send + Sync + 'static> {
    let loc = err.location();
    let (line, col, span) = loc.map_or((1, 1, None), |l| {
        (l.line(), l.column(), Some(to_span(src, l)))
    });
    let summary = render_yaml_error_summary(err);
    let hint = hint_for(&summary, src, loc);
    let message = localization::message(keys::MANIFEST_YAML_PARSE)
        .with_arg("line", line)
        .with_arg("column", col)
        .with_arg("details", &summary);

    Box::new(YamlDiagnostic {
        src: NamedSource::new(
            name.as_ref(),
            YamlSource::for_error(err, src.as_ref(), span.as_ref()),
        ),
        span,
        label: localization::message(keys::MANIFEST_YAML_LABEL),
        help: hint,
        source: YamlErrorSummary { message: summary },
        message,
    })
}

#[cfg(test)]
fn expected_offset(src: &str, column: u64) -> usize {
    src.chars()
        .take(usize::try_from(column.saturating_sub(1)).unwrap_or(usize::MAX))
        .map(char::len_utf8)
        .sum()
}

#[cfg(test)]
mod tests {
    //! Unit tests for YAML error mapping and diagnostic hints.
    use super::*;
    use anyhow::{Context, Result, anyhow, ensure};
    use std::error::Error as StdError;

    #[test]
    fn map_yaml_error_includes_tab_hint() -> Result<()> {
        let src = ManifestSource::from("\tkey: \"unterminated");
        let Err(err) = serde_saphyr::from_str::<crate::manifest::ManifestValue>(src.as_ref())
        else {
            return Err(anyhow!(
                "expected YAML parse error for source {:?}",
                src.as_str()
            ));
        };
        let name = ManifestName::from("test");
        let diag = map_yaml_error(&err, &src, &name);
        let yaml_diag = (&*diag as &(dyn StdError + 'static))
            .downcast_ref::<YamlDiagnostic>()
            .ok_or_else(|| anyhow!("expected YAML diagnostic"))?;
        let expected = localization::message(keys::MANIFEST_YAML_HINT_TABS).to_string();
        let help = yaml_diag
            .help
            .as_ref()
            .map_or_else(Default::default, |m: &LocalizedMessage| m.to_string());
        ensure!(help == expected, "message missing tab hint: {help}");
        Ok(())
    }

    #[test]
    fn map_yaml_error_defaults_location_when_missing() -> Result<()> {
        let src = ManifestSource::from("foo: [1");
        let err = serde_saphyr::Error::Eof {
            location: serde_saphyr::Location::UNKNOWN,
        };
        let details = render_yaml_error_summary(&err);
        let name = ManifestName::from("test");
        let diag = map_yaml_error(&err, &src, &name);
        let expected = localization::message(keys::MANIFEST_YAML_PARSE)
            .with_arg("line", 1)
            .with_arg("column", 1)
            .with_arg("details", &details)
            .to_string();
        ensure!(
            diag.to_string() == expected,
            "diagnostic should default to line 1 column 1"
        );
        Ok(())
    }

    /// Regression test: an upstream `serde-saphyr` formatter change must not
    /// leak an annotated source excerpt into Netsuke's parser summary.
    ///
    /// `serde-saphyr` 1.2.0 renders `Display` with an embedded snippet. The
    /// diagnostic must use the normalized, snippet-free summary instead, so
    /// that the JSON `causes` field stays a compact parser reason and does not
    /// duplicate the source excerpt Netsuke already reports structurally.
    #[test]
    fn map_yaml_error_summary_omits_source_snippet() -> Result<()> {
        let src = ManifestSource::from("targets:\n\t- name: test\n");
        let Err(err) = serde_saphyr::from_str::<crate::manifest::ManifestValue>(src.as_ref())
        else {
            return Err(anyhow!(
                "expected YAML parse error for source {:?}",
                src.as_str()
            ));
        };
        let name = ManifestName::from("test");
        let diag = map_yaml_error(&err, &src, &name);
        let yaml_diag = (&*diag as &(dyn StdError + 'static))
            .downcast_ref::<YamlDiagnostic>()
            .ok_or_else(|| anyhow!("expected YAML diagnostic"))?;
        let summary = yaml_diag.source.to_string();

        ensure!(
            summary.contains("tabs disallowed within this context"),
            "summary should retain the parser reason: {summary}"
        );
        for forbidden in ["\n -->", "<input>:", "\t- name: test"] {
            ensure!(
                !summary.contains(forbidden),
                "summary should omit {forbidden:?}: {summary}"
            );
        }
        ensure!(
            !summary.contains('\n'),
            "summary should be a single line: {summary}"
        );
        Ok(())
    }

    #[test]
    fn map_yaml_error_span_skips_carriage_return() -> Result<()> {
        let src = ManifestSource::from("targets:\r\n  - name: hi\r\n    command echo\r\n");
        let Err(err) = serde_saphyr::from_str::<crate::manifest::ManifestValue>(src.as_ref())
        else {
            return Err(anyhow!("expected parse error for carriage-return input"));
        };
        let name = ManifestName::from("test");
        let diag = map_yaml_error(&err, &src, &name);
        let yaml_diag = (&*diag as &(dyn StdError + 'static))
            .downcast_ref::<YamlDiagnostic>()
            .ok_or_else(|| anyhow!("expected YAML diagnostic"))?;
        let span = yaml_diag.span.context("span present")?;
        let offset = span.offset();
        if let Some(byte) = src.as_ref().as_bytes().get(offset) {
            ensure!(*byte != b'\r', "span should skip carriage returns");
        }
        Ok(())
    }

    #[test]
    fn location_to_index_handles_utf8() -> Result<()> {
        // café: 'é' is multi-byte
        let src = ManifestSource::from("café: [\n");
        let Err(err) = serde_saphyr::from_str::<crate::manifest::ManifestValue>(src.as_ref())
        else {
            return Err(anyhow!("expected parse error for UTF-8 test"));
        };
        let loc = err.location().context("location present")?;
        let idx = location_to_index(&src, loc);
        ensure!(
            src.as_ref().is_char_boundary(idx),
            "index {idx} should align to char boundary"
        );
        let e_idx = src
            .as_ref()
            .find('é')
            .ok_or_else(|| anyhow!("source should contain 'é'"))?;
        ensure!(idx > e_idx, "index {idx} must follow é at {e_idx}");
        ensure!(
            idx <= src.as_ref().len(),
            "index {idx} should fall within source length {}",
            src.as_ref().len()
        );
        Ok(())
    }
}

#[cfg(test)]
mod byte_index_tests {
    //! Unit tests for byte-index calculation over multibyte lines.
    use super::{byte_index_components, expected_offset};

    #[test]
    fn byte_index_accounts_for_multibyte_characters() {
        let line = "emoji: 😀value";
        let column = 9; // just after the emoji, before the 'v'.
        let offset = byte_index_components(line, 1, column);
        assert_eq!(offset, expected_offset(line, column));
    }

    #[test]
    fn byte_index_clamps_past_line_end() {
        let line = "short";
        let column = 42;
        let offset = byte_index_components(line, 1, column);
        assert_eq!(offset, line.len());
    }

    #[test]
    fn byte_index_advances_over_previous_lines() {
        let src = "one\ntwo\nthree";
        let column = 3; // 'r' in "three"
        let offset = byte_index_components(src, 3, column);
        let expected = "one\ntwo\n".len() + expected_offset("three", column);
        assert_eq!(offset, expected);
    }

    #[test]
    fn byte_index_handles_crlf_lines() {
        let src = "one\r\ntwo\r\nthree";
        let column = 2; // 'w' in "two"
        let offset = byte_index_components(src, 2, column);
        let expected = "one\r\n".len() + expected_offset("two", column);
        assert_eq!(offset, expected);
    }
}
