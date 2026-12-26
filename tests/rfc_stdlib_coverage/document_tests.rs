//! Exercise section boundaries and source locations without tracked documents.
use super::*;
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use rstest::rstest;

#[test]
fn sections_skip_fenced_headings_and_stop_at_peer_boundaries() {
    let text = concat!(
        "# Intro\n```\n## Target\n```\n## Target\n",
        "### Child\nbody\n~~~\n# ignored\n~~~\nafter\n## Peer\nend\n"
    );
    let whole = Section::whole(text);
    let section = whole.subsection("## Target").expect("real target exists");
    assert_eq!(section.first_line, 5);
    assert_eq!(section.lines.last(), Some(&"after"));
    assert!(whole.subsection("## Missing").is_none());
    assert!(whole.subsection("## Tar").is_none());
    let child = section.subsection("### Child").expect("child exists");
    assert_eq!(child.first_line, 6);
    let subsections = section.subsections();
    assert_eq!(subsections.len(), 1);
    let first = subsections.first().expect("one subsection");
    assert_eq!(first.line, 6);
    assert_eq!(first.body, ["body", "after"]);
}

#[test]
fn table_recognition_preserves_absolute_lines_and_separate_headers() {
    let text = concat!(
        "# Intro\n## Tables\n### First\n| a | b |\n|---|:---:|\n",
        "| value | other |\n\n| header |\n| second |\n",
        "```\n### Fake\n| h |\n| fake |\n```\n### Empty\n| h |\n"
    );
    let section = Section::whole(text)
        .subsection("## Tables")
        .expect("tables exist");
    let tables = section.tables();
    assert_eq!(tables.len(), 2);
    let first = tables.first().expect("first table");
    let row = first.1.first().expect("first data row");
    assert_eq!(first.0, "First");
    assert_eq!(row.line, 6);
    assert_eq!(row.cell(1, "value").expect("second cell"), "other");
    let second = tables.get(1).expect("second table");
    assert_eq!(second.1.first().expect("second data row").line, 9);
}

#[rstest]
#[case::shallow("## peer")]
#[case::root("# root")]
#[case::same("### peer")]
fn subsection_ends_at_same_or_shallower_heading(#[case] boundary: &str) {
    let text = format!("### target\nbody\n#### nested\nmore\n{boundary}\nafter");
    let section = Section::whole(&text)
        .subsection("### target")
        .expect("target exists");
    assert_eq!(section.lines.last(), Some(&"more"));
}

#[test]
fn missing_raw_cell_reports_column_and_absolute_source_line() {
    let row = RawRow {
        cells: vec!["only".into()],
        line: 42,
    };
    let error = row.cell(1, "resolution").expect_err("missing cell");
    assert_eq!(error.to_string(), "row at line 42 has no resolution column");
}

#[test]
fn tables_share_their_source_heading() {
    let heading = "Long heading ".repeat(256);
    let text = format!("### {heading}\n{}", "| header |\n| value |\n\n".repeat(64));
    let section = Section::whole(&text);
    let tables = section.tables();
    let source = text.strip_prefix("### ").expect("fixture has a heading");
    assert_eq!(tables.len(), 64, "each separate table should survive");
    for (name, _) in tables {
        assert_eq!(name, heading.trim_end(), "heading text should be trimmed");
        assert_eq!(
            name.as_ptr(),
            source.as_ptr(),
            "the table should borrow its source heading"
        );
    }
}

#[test]
fn subsection_scan_visits_each_line_once() {
    let block = "### Child\nbody  \n~~~\n### Hidden\n~~~\n#### Detail\nafter\n";
    let text = block.repeat(256);
    let section = Section::whole(&text);
    let before = super::super::markdown::FENCE_VISITS.get();
    let children = section.subsections();
    let visits = super::super::markdown::FENCE_VISITS.get() - before;
    assert_eq!(
        visits,
        section.lines.len(),
        "each source line needs one fence decision"
    );
    assert_eq!(children.len(), 256, "fenced headings must stay hidden");
    for (index, child) in children.iter().enumerate() {
        assert_eq!(
            child.line,
            1 + index * 7,
            "preserve the absolute heading line"
        );
        assert_eq!(
            child.body,
            ["body", "#### Detail", "after"],
            "preserve unfenced body content"
        );
    }
}

/// Draw a heading's text, the whitespace around it, and its number of tables.
fn heading_with_tables() -> impl Strategy<Value = (String, String, String, usize)> {
    (
        "[ \t]{0,6}",
        "[!-~é]([ -~é]{0,80}[!-~é])?",
        "[ \t]{0,6}",
        0_usize..=128,
    )
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "tests/rfc_stdlib_coverage/document_tests.proptest-regressions",
        ))),
        ..ProptestConfig::default()
    })]

    /// Every table borrows the trimmed text of the heading directly above it.
    #[test]
    fn tables_borrow_the_trimmed_text_of_their_own_heading(
        groups in proptest::collection::vec(heading_with_tables(), 1..=3),
    ) {
        let mut text = String::new();
        let mut expected = Vec::new();
        for (leading, heading, trailing, count) in &groups {
            text.push_str("### ");
            text.push_str(leading);
            let start = text.len();
            text.push_str(heading);
            expected.extend(std::iter::repeat_n(start..text.len(), *count));
            text.push_str(trailing);
            text.push('\n');
            text.push_str(&"| header |\n| value |\n\n".repeat(*count));
        }
        let section = Section::whole(&text);
        let tables = section.tables();
        prop_assert_eq!(tables.len(), expected.len(), "every table should survive");
        for ((name, _), range) in tables.into_iter().zip(expected) {
            let source = text.get(range);
            prop_assert_eq!(Some(name), source, "heading text should be trimmed");
            prop_assert_eq!(
                Some(name.as_ptr()),
                source.map(str::as_ptr),
                "the table should borrow its own heading"
            );
        }
    }
}
