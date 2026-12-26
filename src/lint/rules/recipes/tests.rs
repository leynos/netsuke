//! Tests for the helpers the recipe rules share.

use std::cell::Cell;
use std::fmt;

use proptest::prelude::*;
use rstest::rstest;

use super::*;
use crate::lint::collection::Budget;
use crate::lint::document::{Entry, NodeKind};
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

/// Once the allowance is refused, no further match is read or formatted.
#[rstest]
#[case::exhausted_beforehand(0, 0, 1)]
#[case::exhausted_midway(2, 1, 4)]
fn an_exhausted_sink_stops_the_match_scan(
    #[case] allowance: usize,
    #[case] expected_formats: usize,
    #[case] expected_reads: usize,
) {
    let yaml = "targets:\n  - name: out\n    command: \"aaaaaaaa\"\n";
    let document = Document::parse(yaml.to_owned()).expect("fixture should index");
    let all_parts = parts(&document);
    let part = all_parts.first().expect("fixture should hold a recipe");
    let (formats, reads) = (Cell::new(0), Cell::new(0));
    let mut budget = Budget::with_limits(allowance, 1024);
    let mut findings = Vec::new();
    let mut sink =
        FindingSink::new(&META, Severity::Warning, &mut findings).with_budget(Some(&mut budget));
    if allowance == 0 {
        sink.at(part.span, "refused");
    }

    report_matches(
        part,
        (0..8)
            .map(|start| Match::new(start, 1))
            .inspect(|_| reads.set(reads.get() + 1)),
        format_args!("{}", Counted(&formats)),
        &mut sink,
    );

    assert_eq!(formats.get(), expected_formats, "formatting count");
    // The refused match and the one that observes the refusal are both read.
    assert_eq!(reads.get(), expected_reads, "matches read");
    assert_eq!(findings.len(), allowance, "retained findings");
}

/// A refusal in one fragment leaves the later fragments unscanned.
#[rstest]
#[case::exhausted_by_the_first(0, 1)]
#[case::exhausted_by_the_second(1, 2)]
#[case::never_exhausted(3, 3)]
fn an_exhausted_sink_stops_the_fragment_scan(
    #[case] allowance: usize,
    #[case] expected_visits: usize,
) {
    let yaml = concat!(
        "targets:\n",
        "  - name: out\n",
        "    command: [\"one\", \"two\", \"three\"]\n",
    );
    let document = Document::parse(yaml.to_owned()).expect("fixture should index");
    let mut budget = Budget::with_limits(allowance, 1024);
    let mut findings = Vec::new();
    let mut visits = 0;

    visit_parts(
        &document,
        &mut FindingSink::new(&META, Severity::Warning, &mut findings)
            .with_budget(Some(&mut budget)),
        |part, sink| {
            visits += 1;
            sink.at(part.span, "found");
        },
    );

    assert_eq!(visits, expected_visits, "fragments visited");
    assert_eq!(findings.len(), allowance, "retained findings");
}

/// Build a document node around `kind`; labels never read its span.
fn node(kind: NodeKind) -> Node {
    Node {
        span: Span::new(0, 0),
        kind,
    }
}

/// Build a plain scalar node holding `value`.
fn scalar(value: &str) -> Node {
    node(NodeKind::Scalar {
        value: value.to_owned(),
        style: ScalarStyle::Plain,
    })
}

/// Generate names whose characters take one to four UTF-8 bytes each.
fn mixed_width_name() -> impl Strategy<Value = String> {
    let character = prop_oneof![
        prop::char::range('\u{0}', '\u{7f}'),
        prop::char::range('\u{80}', '\u{7ff}'),
        prop::char::range('\u{800}', '\u{ffff}'),
        prop::char::range('\u{10000}', '\u{10ffff}'),
    ];
    prop::collection::vec(character, 0..80).prop_map(String::from_iter)
}

proptest! {
    /// A label keeps a fitting name whole, and otherwise keeps the longest
    /// prefix that fits 64 bytes together with the ellipsis.
    #[test]
    fn a_label_bounds_the_name_in_bytes(name in mixed_width_name()) {
        let entry = Entry {
            key: scalar("name"),
            value: scalar(&name),
        };
        let mapping = node(NodeKind::Mapping(vec![entry]));
        let item = Item {
            section: Section::Targets,
            index: 0,
            node: &mapping,
        };

        let label = item.label();
        let shown = label
            .strip_prefix("target `")
            .and_then(|rest| rest.strip_suffix('`'))
            .expect("a named item should be quoted");

        prop_assert!(shown.len() <= 64, "name portion of {} bytes", shown.len());
        if name.len() <= 64 {
            prop_assert_eq!(shown, name.as_str(), "a fitting name");
        } else {
            let prefix = shown.strip_suffix('…').expect("an ellipsis marks the cut");
            let rest = name.strip_prefix(prefix).expect("the label keeps a prefix");
            let next = rest.chars().next().map_or(0, char::len_utf8);
            prop_assert!(
                prefix.len() + next + '…'.len_utf8() > 64,
                "a longer prefix would fit"
            );
        }
    }
}
