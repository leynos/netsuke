//! Tests for the helpers the recipe rules share.

use std::cell::Cell;
use std::fmt;

use proptest::prelude::*;
use rstest::rstest;

use super::*;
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
