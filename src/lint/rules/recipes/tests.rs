//! Tests for the helpers the recipe rules share.

use std::cell::Cell;
use std::fmt;

use rstest::rstest;

use super::*;
use crate::lint::rule::{Category, RuleMeta, Stage};
use crate::lint::severity::{DefaultSeverity, Severity};

/// Metadata for the findings these tests collect.
static META: RuleMeta = RuleMeta {
    name: "shared-reporting",
    category: Category::Portability,
    stage: Stage::Document,
    default_severity: DefaultSeverity::On(Severity::Warning),
    summary: "test rule",
    rationale: "test rule",
    remediation: "test rule",
};

/// Problem text that counts how often it is formatted.
struct Counted<'a>(&'a Cell<usize>);

impl fmt::Display for Counted<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.set(self.0.get() + 1);
        formatter.write_str("repeats")
    }
}

/// A fragment formats its message once however many matches it holds, and not
/// at all when it holds none, while each match still yields a finding.
#[rstest]
#[case::no_match(0, 0)]
#[case::one_match(1, 1)]
#[case::many_matches(3, 1)]
fn the_message_is_formatted_once_per_fragment(
    #[case] match_count: usize,
    #[case] expected_formats: usize,
) {
    let yaml = "targets:\n  - name: out\n    command: \"aaa\"\n";
    let document = Document::parse(yaml.to_owned()).expect("fixture should index");
    let all_parts = parts(&document);
    let part = all_parts.first().expect("fixture should hold a recipe");
    let formats = Cell::new(0);
    let mut findings = Vec::new();

    report_matches(
        part,
        (0..match_count).map(|start| Match::new(start, 1)),
        format_args!("{}", Counted(&formats)),
        &mut FindingSink::new(&META, Severity::Warning, &mut findings),
    );

    assert_eq!(formats.get(), expected_formats, "formatting count");
    let reported: Vec<_> = findings
        .iter()
        .map(|found| (found.message.as_str(), found.span().map(|span| span.start)))
        .collect();
    let expected: Vec<_> = (0..match_count)
        .map(|start| {
            (
                "target `out` `command` repeats",
                Some(part.span.start + start),
            )
        })
        .collect();
    assert_eq!(reported, expected, "one finding and span per match");
}
