//! Tests for directive scanning and scoping.

use rstest::rstest;

use super::{Scope, collect};
use crate::lint::document::Document;

/// Parse `text` and collect its directives.
macro_rules! directives {
    ($text:expr) => {
        collect(&Document::parse($text.to_owned()).expect("fixture should index"))
    };
}

/// Collect a fixture's directives and take the first one.
macro_rules! first {
    ($text:expr) => {
        directives!($text)
            .into_iter()
            .next()
            .expect("the fixture should carry a directive")
    };
}

#[test]
fn a_directive_records_its_rules_and_reason() {
    const TEXT: &str = "a: 1  # netsuke-lint: allow one, two -- because\n";
    assert_eq!(directives!(TEXT).len(), 1);
    let directive = first!(TEXT);
    assert_eq!(directive.rules, vec!["one".to_owned(), "two".to_owned()]);
    assert_eq!(directive.reason.as_deref(), Some("because"));
}

#[rstest]
#[case("a: 1  # netsuke-lint: allow one\n", None)]
#[case("a: 1  # netsuke-lint: allow one --\n", None)]
#[case("a: 1  # netsuke-lint: allow one --   \n", None)]
#[case("a: 1  # netsuke-lint: allow one -- why\n", Some("why"))]
fn a_reason_is_recorded_only_when_stated(#[case] text: &str, #[case] expected: Option<&str>) {
    assert_eq!(first!(text).reason.as_deref(), expected);
}

/// A directive with no named rule cannot suppress every rule by accident.
#[rstest]
#[case("a: 1  # netsuke-lint: allow -- no rule named\n")]
#[case("a: 1  # netsuke-lint: allow --\n")]
fn an_empty_rule_list_never_names_a_rule(#[case] text: &str) {
    let directive = first!(text);
    assert_eq!(directive.rules, Vec::<String>::new());
    assert!(!directive.names("one"));
}

/// A `#` inside a scalar is content, not a comment. Without this the shell
/// comments in a `script:` block would disable rules.
#[rstest]
#[case("a: \"# netsuke-lint: allow one -- quoted\"\n")]
#[case("a: |\n  # netsuke-lint: allow one -- shell comment\n  echo hi\n")]
#[case("a: 'x#netsuke-lint: allow one -- joined'\n")]
fn a_hash_inside_a_scalar_is_not_a_directive(#[case] text: &str) {
    assert_eq!(
        directives!(text).len(),
        0,
        "a scalar's contents should not be scanned for directives"
    );
}

#[test]
fn an_ordinary_comment_is_not_a_directive() {
    assert_eq!(directives!("# just a note\na: 1\n").len(), 0);
}

/// A directive above a list item governs the whole item, including every line
/// indented beneath it.
#[test]
fn a_leading_directive_scopes_to_the_block_beneath_it() {
    let text = concat!(
        "targets:\n",
        "  # netsuke-lint: allow one -- because\n",
        "  - name: first\n",
        "    command: \"a\"\n",
        "  - name: second\n",
    );
    let doc = Document::parse(text.to_owned()).expect("fixture should index");
    let directive = first!(text);
    let Scope::Node(span) = directive.scope else {
        panic!(
            "the directive should scope to a block, got {:?}",
            directive.scope
        );
    };
    let covered = doc.slice(span);
    assert!(covered.contains("first"), "the block should cover its item");
    assert!(
        covered.contains("command"),
        "the block should cover the item's indented lines"
    );
    assert!(
        !covered.contains("second"),
        "the block should stop before the next item, got {covered:?}"
    );
}

/// A run of comments above one declaration all govern that declaration.
#[test]
fn consecutive_directives_share_one_block() {
    let text = concat!(
        "targets:\n",
        "  # netsuke-lint: allow one -- first\n",
        "  # netsuke-lint: allow two -- second\n",
        "  - name: first\n",
        "    command: \"a\"\n",
    );
    let scopes: Vec<Scope> = directives!(text)
        .iter()
        .map(|directive| directive.scope)
        .collect();
    assert_eq!(scopes.len(), 2);
    assert_eq!(
        scopes.first(),
        scopes.last(),
        "both directives should govern the same declaration"
    );
}

#[test]
fn a_trailing_directive_scopes_to_its_own_line() {
    let text = concat!(
        "targets:\n",
        "  - name: first\n",
        "    command: \"a\"  # netsuke-lint: allow one -- because\n",
        "  - name: second\n",
    );
    let doc = Document::parse(text.to_owned()).expect("fixture should index");
    let directive = first!(text);
    let Scope::Node(span) = directive.scope else {
        panic!("the directive should scope to a block");
    };
    let covered = doc.slice(span);
    assert!(covered.contains("command"));
    assert!(!covered.contains("second"));
}

#[test]
fn a_file_directive_covers_everything() {
    let directive = first!("# netsuke-lint-file: allow one -- everywhere\na: 1\n");
    assert_eq!(directive.scope, Scope::File);
    assert!(
        directive.covers(None),
        "a file directive covers spanless findings"
    );
}

#[test]
fn a_directive_names_only_the_rules_it_lists() {
    let directive = first!("a: 1  # netsuke-lint: allow one -- because\n");
    assert!(directive.names("one"));
    assert!(!directive.names("two"));
}

proptest::proptest! {
    #[test]
    fn forward_membership_matches_full_scan(
        ranges in proptest::collection::vec((0usize..32, 0usize..32), 0..40),
        mut offsets in proptest::collection::vec(0usize..33, 1..64),
    ) {
        use crate::lint::document::Span;

        // The scanner only guarantees start ordering. Ends may nest or coincide.
        let mut spans: Vec<_> = ranges
            .into_iter()
            .map(|(a, b)| Span::new(a.min(b), a.max(b)))
            .collect();
        spans.sort_unstable_by_key(|span| span.start);
        offsets.sort_unstable();
        let mut remaining = spans.as_slice();
        for offset in offsets {
            let expected = spans.iter().any(|span| span.contains_offset(offset));
            proptest::prop_assert_eq!(
                super::inside_scalar(&mut remaining, offset),
                expected,
                "cursor disagrees with a full scan at byte {} in {:?}",
                offset, spans
            );
        }
    }

    /// A `#` inside a block scalar is never a directive, whatever follows it.
    ///
    /// This is the invariant the span-aware scanner exists to hold: a `script`
    /// block is shell text, and a shell comment in it must not be able to
    /// disable a lint rule. The example cases pin specific shapes; this covers
    /// arbitrary comment bodies inside the block.
    #[test]
    fn a_hash_inside_a_script_block_never_yields_a_directive(
        body in proptest::collection::vec(
            proptest::sample::select(vec![
                "# netsuke-lint: allow background-job -- inside a script",
                "# netsuke-lint-file: allow bashism -- inside a script",
                "echo hi  # netsuke-lint: allow unused-var -- trailing",
                "echo plain",
                "# ordinary comment",
            ]),
            1..4,
        ),
    ) {
        let mut indented = String::new();
        for line in &body {
            indented.push_str("      ");
            indented.push_str(line);
            indented.push('\n');
        }
        let yaml = format!(
            concat!(
                "netsuke_version: \"1.0.0\"\n",
                "targets:\n",
                "  - name: out\n",
                "    script: |\n",
                "{}",
            ),
            indented
        );
        let doc = Document::parse(yaml.clone()).expect("fixture should index");
        proptest::prop_assert_eq!(
            collect(&doc).len(),
            0,
            "a script block's contents are shell text, not directives: {}",
            yaml
        );
    }
}

/// A directive trailing a block scalar's `|` header is a YAML comment, not
/// body text, so it is collected and suppresses the finding in that body.
#[test]
fn a_directive_on_a_block_scalar_header_suppresses_its_body() {
    const TEXT: &str = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: out\n",
        "    script: | # netsuke-lint: allow background-job -- the viewer must outlive the build\n",
        "      feh preview &\n",
    );
    let directive = first!(TEXT);
    assert!(directive.names("background-job"));
    let outcome = crate::lint_fixture!(TEXT);
    assert_eq!(
        outcome.suppressed, 1,
        "the header directive should suppress"
    );
    assert!(
        !outcome
            .findings
            .iter()
            .any(|finding| finding.meta.name == "background-job"),
        "the suppressed finding should not be reported"
    );
}

#[rstest]
#[case::only_scalar_content(false)]
#[case::real_directive(true)]
fn dense_scalar_hashes_bound_span_visits(#[case] with_directive: bool) {
    use std::fmt::Write as _;

    let mut text = String::new();
    for index in 0..512 {
        writeln!(text, "key{index}: value").expect("writing to a String cannot fail");
    }
    text.push_str("script: |\n");
    text.push_str(&"  # netsuke-lint: allow hidden -- scalar content\n".repeat(512));
    if with_directive {
        text.push_str("tail: value # netsuke-lint: allow visible -- real comment\n");
    }
    let doc = Document::parse(text).expect("dense scalar fixture should index");
    let spans = super::scalar_spans(&doc).len();
    let hashes = doc.text().matches('#').count();
    super::SPAN_VISITS.set(0);
    let found = collect(&doc);
    let visits = super::SPAN_VISITS.replace(0);
    assert!(
        spans >= 512 && hashes >= 512,
        "fixture must exercise both dimensions"
    );
    assert!(
        (hashes..=spans + hashes).contains(&visits),
        "{visits} inspections for {spans} spans and {hashes} hashes"
    );
    if !with_directive {
        assert!(found.is_empty(), "scalar text must stay hidden");
        return;
    }
    assert_eq!(found.len(), 1, "only the real comment should survive");
    assert_eq!(
        found.first().map(|directive| directive.rules.as_slice()),
        Some(["visible".to_owned()].as_slice()),
        "the real comment must follow the block scalar"
    );
}

#[test]
fn a_forward_scan_retires_expired_spans_across_lines() {
    use crate::lint::document::Span;

    let spans = [
        Span::new(0, 3),
        Span::new(1, 2),
        Span::new(3, 3),
        Span::new(5, 9),
    ];
    let mut remaining = spans.as_slice();
    for (start, expected, retained) in [(0, false, 4), (3, true, 1), (5, false, 1), (9, true, 0)] {
        let comment = super::find_comment("#", start, &mut remaining);
        assert_eq!(
            comment.is_some(),
            expected,
            "wrong membership at byte {start}"
        );
        assert_eq!(
            remaining.len(),
            retained,
            "wrong cursor position at byte {start}"
        );
    }
}
