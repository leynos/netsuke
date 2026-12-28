//! Tests for the runner-owned lint diagnostic adapter.

use miette::Diagnostic;

use super::super::documentation::rule_documentation_url;
use super::{CheckReport, FindingDiagnostic};
use crate::lint::document::Span;
use crate::lint::registry;
use crate::lint::{Bounds, FailOn, Finding, Outcome, Severity};

/// Borrow a registered rule to attach findings to each test case.
macro_rules! meta {
    () => {
        registry::meta_by_name("background-job").expect("the rule should be registered")
    };
}

/// Build one source-backed report for the supplied findings.
fn report(findings: Vec<Finding>) -> CheckReport {
    CheckReport::new(
        "Netsukefile",
        "abcdefghij".to_owned(),
        Outcome {
            findings,
            suppressed: 0,
        },
        Bounds {
            limit: 0,
            threshold: FailOn::Error,
        },
    )
}

/// Preserve rule metadata and source labels in the miette adapter.
#[test]
fn a_spanned_finding_carries_the_rule_metadata() {
    let meta = meta!();
    let report = report(vec![Finding::spanned(
        meta,
        Severity::Warning,
        "detached",
        Span::new(2, 5),
    )]);
    let diagnostics = report.diagnostics();
    let diagnostic: &FindingDiagnostic = diagnostics
        .first()
        .expect("the report should produce one diagnostic");
    assert_eq!(
        diagnostic.code().map(|code| code.to_string()),
        Some(meta.code())
    );
    assert_eq!(diagnostic.severity(), Some(miette::Severity::Warning));
    assert_eq!(
        diagnostic.help().map(|help| help.to_string()),
        Some(meta.remediation.to_owned())
    );
    assert_eq!(
        diagnostic.url().map(|url| url.to_string()),
        Some(rule_documentation_url(meta.name))
    );
    assert!(diagnostic.source_code().is_some());
    let labels: Vec<_> = diagnostic
        .labels()
        .map_or_else(Default::default, Iterator::collect::<Vec<_>>);
    let label = labels
        .first()
        .expect("the diagnostic should carry one label");
    assert_eq!(labels.len(), 1);
    assert!(label.primary(), "the span should be the primary label");
}

/// A manifest-wide finding gets help for the degraded analysis, not the
/// rule's path-specific remediation.
#[test]
fn a_global_finding_carries_incomplete_analysis_help() {
    let meta = meta!();
    let report = report(vec![Finding::global(
        meta,
        Severity::Warning,
        "analysis stopped",
        Span::new(0, 0),
    )]);
    let diagnostics = report.diagnostics();
    let diagnostic = diagnostics
        .first()
        .expect("the report should produce one diagnostic");
    assert_eq!(
        diagnostic.help().map(|help| help.to_string()),
        Some(super::MANIFEST_WIDE_HELP.to_owned()),
        "the notice names no path, so the path remediation would mislead"
    );
    assert!(
        diagnostic.source_code().is_some(),
        "the notice still carries its document-start anchor"
    );
}

/// Avoid claiming source code for a finding without a resolved span.
#[test]
fn a_detached_finding_carries_no_source() {
    let report = report(vec![Finding::detached(
        meta!(),
        Severity::Advice,
        "detached",
        "target `out`",
    )]);
    let diagnostics = report.diagnostics();
    let diagnostic = diagnostics
        .first()
        .expect("the report should produce one diagnostic");
    assert!(diagnostic.source_code().is_none());
    assert!(diagnostic.labels().is_none());
}

#[rstest::rstest]
#[case("a\u{1b}b", r"a\u{1b}b")]
#[case("a\nb", r"a\nb")]
#[case("café", "café")]
fn human_projection_preserves_the_json_message(#[case] raw: &str, #[case] visible: &str) {
    let check = report(vec![Finding::spanned(
        meta!(),
        Severity::Warning,
        raw,
        Span::new(2, 5),
    )]);
    let human = check.human_diagnostics();
    let json = check.diagnostics();
    for projection in [&human, &json] {
        assert_eq!(
            projection.first().and_then(|diagnostic| diagnostic.span),
            Some(miette::SourceSpan::new(2.into(), 3)),
            "message escaping must preserve the original source coordinates"
        );
    }
    assert_eq!(
        human.first().map(|d| d.message.as_str()),
        Some(visible),
        "wrong human escaping"
    );
    assert_eq!(
        json.first().map(|d| d.message.as_str()),
        Some(raw),
        "JSON message changed"
    );
}
