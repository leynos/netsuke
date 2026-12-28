//! Private helpers for [`super`]'s JSON diagnostic document.
//!
//! The span extraction, cause collection, and fallback-payload machinery keeps
//! `diagnostic_json/mod.rs` within the repository's 400-line cap. Nothing here is
//! reachable from outside the diagnostic document module.

use std::error::Error as StdError;

use super::Projection;
use miette::{Diagnostic, Severity};
use serde::Serialize;

use crate::json_envelope::{GeneratorInfo, SCHEMA_VERSION};

/// The named source file a diagnostic's primary span points into.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(super) struct DiagnosticSource {
    /// The source file's display name.
    pub(super) name: String,
}

/// One labelled span within the diagnostic source, ready for serialization.
#[derive(Debug, Serialize, PartialEq, Eq, Clone)]
pub(super) struct DiagnosticSpan {
    /// The label rendered beside the span, when the diagnostic provides one.
    pub(super) label: Option<String>,
    /// Byte offset of the span's start within the source.
    pub(super) offset: usize,
    /// Length of the span in bytes.
    pub(super) length: usize,
    /// One-based line of the span's start.
    pub(super) line: u32,
    /// One-based column of the span's start.
    pub(super) column: u32,
    /// One-based line of the span's end.
    pub(super) end_line: u32,
    /// One-based column of the span's end.
    pub(super) end_column: u32,
    /// First line of the span's text, when it can be decoded.
    pub(super) snippet: Option<std::rc::Rc<str>>,
}

/// Map a miette severity to the schema's JSON severity name.
pub(super) fn severity_name(severity: Option<Severity>) -> &'static str {
    match severity.unwrap_or(Severity::Error) {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Advice => "advice",
    }
}

/// Collect the diagnostic-source chain of a miette diagnostic as strings.
pub(super) fn collect_diagnostic_causes(diagnostic: &dyn Diagnostic) -> Vec<String> {
    if let Some(source) = diagnostic.diagnostic_source() {
        return collect_diagnostic_chain(source);
    }
    collect_error_causes_from_option(diagnostic.source())
}

/// Collect the full miette diagnostic-source chain as strings.
fn collect_diagnostic_chain(diagnostic: &dyn Diagnostic) -> Vec<String> {
    let mut causes = vec![diagnostic.to_string()];
    if let Some(source) = diagnostic.diagnostic_source() {
        causes.extend(collect_diagnostic_chain(source));
    } else {
        causes.extend(collect_error_causes_from_option(diagnostic.source()));
    }
    causes
}

/// Collect a standard-error source chain as strings.
pub(super) fn collect_error_causes(error: &(dyn StdError + 'static)) -> Vec<String> {
    collect_error_causes_from_option(error.source())
}

/// Collect every remaining link in a standard-error source chain.
fn collect_error_causes_from_option(mut current: Option<&(dyn StdError + 'static)>) -> Vec<String> {
    let mut causes = Vec::new();
    while let Some(error) = current {
        causes.push(error.to_string());
        current = error.source();
    }
    causes
}

/// Return the source name, primary span, and labelled spans of a diagnostic.
///
/// The search climbs the diagnostic-source chain when the outermost diagnostic
/// carries no labels, matching how miette itself locates the rendered error.
pub(super) fn extract_source_and_labels<'a>(
    diagnostic: &'a dyn Diagnostic,
    projection: &mut Projection<'a>,
) -> (
    Option<DiagnosticSource>,
    Option<DiagnosticSpan>,
    Vec<DiagnosticSpan>,
) {
    let Some(labelled_diagnostic) = diagnostic_with_labels(diagnostic) else {
        return (None, None, Vec::new());
    };
    let Some(source_code) = labelled_diagnostic.source_code() else {
        return (None, None, Vec::new());
    };
    let Some(labels) = labelled_diagnostic.labels() else {
        return (None, None, Vec::new());
    };

    let mut source = None;
    let mut primary_span = None;
    let spans = labels
        .filter_map(|label| {
            let contents = source_code.read_span(label.inner(), 0, 0).ok()?;
            if source.is_none() {
                source = contents.name().map(|name| DiagnosticSource {
                    name: name.to_owned(),
                });
            }
            let span = projection.build_span(&label, contents.as_ref(), primary_span.as_ref());
            if label.primary() {
                primary_span = Some(span.clone());
            }
            Some(span)
        })
        .collect();
    (source, primary_span, spans)
}

/// Build the minimal schema-compatible payload emitted when serialization fails.
///
/// The stderr diagnostic must remain valid JSON even when the document render
/// itself errors, so the fallback hard-codes a `diagnostics` array and only
/// interpolates the generator identity and the serialization error text.
pub(super) fn fallback_payload(error: &serde_json::Error) -> String {
    let document = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "generator": GeneratorInfo::current(),
        "diagnostics": [{
            "message": "Failed to serialize diagnostics JSON.",
            "code": null,
            "severity": "error",
            "help": null,
            "url": null,
            "causes": [error.to_string()],
            "source": null,
            "primary_span": null,
            "labels": [],
            "related": [],
        }],
    });
    serde_json::to_string_pretty(&document).unwrap_or_else(|_| {
        format!(
            concat!(
                "{{\"schema_version\":{},",
                "\"generator\":{{\"name\":\"{}\",\"version\":\"{}\"}},",
                "\"diagnostics\":[]}}"
            ),
            SCHEMA_VERSION,
            GeneratorInfo::current().name,
            GeneratorInfo::current().version,
        )
    })
}

/// Return the diagnostic's own help text, or the nearest source's.
pub(super) fn diagnostic_help(diagnostic: &dyn Diagnostic) -> Option<String> {
    diagnostic
        .help()
        .map(|value| value.to_string())
        .or_else(|| diagnostic.diagnostic_source().and_then(diagnostic_help))
}

/// Return the diagnostic's own URL, or the nearest source's.
pub(super) fn diagnostic_url(diagnostic: &dyn Diagnostic) -> Option<String> {
    diagnostic
        .url()
        .map(|value| value.to_string())
        .or_else(|| diagnostic.diagnostic_source().and_then(diagnostic_url))
}

/// Find the outermost diagnostic in the chain that still carries labels.
fn diagnostic_with_labels(diagnostic: &dyn Diagnostic) -> Option<&dyn Diagnostic> {
    if diagnostic.source_code().is_some() && diagnostic.labels().is_some() {
        Some(diagnostic)
    } else {
        diagnostic
            .diagnostic_source()
            .and_then(diagnostic_with_labels)
    }
}
