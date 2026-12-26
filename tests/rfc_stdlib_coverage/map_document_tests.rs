//! Coverage-map parsing from a whole document: structure, count and selection.

use super::tests::sections;
use super::*;
use proptest::prelude::*;
use proptest::test_runner::{FileFailurePersistence, TestCaseError};
use rstest::rstest;

/// Write a coverage-map document inside an isolated repository fixture.
fn map_fixture(text: &str) -> Result<(tempfile::TempDir, Repo)> {
    let temp = tempfile::tempdir()?;
    let root = camino::Utf8Path::from_path(temp.path()).context("UTF-8 fixture path")?;
    let repo = Repo::fixture(root)?;
    repo.dir.create_dir_all("docs/rfcs")?;
    repo.dir.write(RFC_0006, text)?;
    Ok((temp, repo))
}

/// Render eight distinct reservations, changing only the final number on request.
fn map_document(duplicate: bool) -> String {
    let rows = (0..8)
        .map(|index| {
            let number = if duplicate && index == 7 {
                13
            } else {
                13 + index
            };
            format!("| `{number:04}` | group | `8.1` | — | 6.2 | unwritten |\n")
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        "### 14.13. Coverage map\n| RFC | Group | Owns | Optioned | Step | Status |\n| --- | --- | --- | --- | --- | --- |\n{rows}"
    )
}

#[rstest]
#[case::missing_heading("## 14. Delivery", "contains no coverage map table")]
#[case::missing_table("### 14.13. Coverage map\nProse only", "subsection contains no table")]
#[case::wrong_count(
    "### 14.13. Coverage map\n| RFC | Group | Owns | Optioned | Step | Status |\n| --- | --- | --- | --- | --- | --- |\n| `0013` | group | `8.1` | — | 6.2 | unwritten |",
    "has 1 rows; expected 8"
)]
fn map_structure_rejects_missing_and_partial_tables(
    #[case] text: &str,
    #[case] expected: &str,
) -> Result<()> {
    let (_temp, repo) = map_fixture(text)?;
    let error = parse(&repo, &sections())
        .err()
        .context("bad map must fail")?;
    ensure!(error.to_string().contains(expected), "{error}");
    Ok(())
}

#[test]
fn duplicate_reservations_fail_before_ownership_is_checked() -> Result<()> {
    let (_temp, repo) = map_fixture(&map_document(true))?;
    let error = parse(&repo, &sections())
        .err()
        .context("duplicate reservation must fail")?;
    ensure!(
        error
            .to_string()
            .contains("reserves RFC 0013 more than once"),
        "{error}"
    );
    Ok(())
}

#[test]
fn eight_distinct_reservations_parse() -> Result<()> {
    let (_temp, repo) = map_fixture(&map_document(false))?;
    {
        let actual = parse(&repo, &sections())?.rows.len();
        let expected_value = 8;
        ensure!(
            actual == expected_value,
            "expected {expected_value:?}, found {actual:?}"
        );
    };
    Ok(())
}

/// Unrelated tables under one deeper heading, placed beside the map.
#[derive(Debug, Clone)]
struct Extras {
    /// The heading's depth, always deeper than the map's own.
    depth: usize,
    /// How many times the heading repeats its text.
    repeats: usize,
    /// How many tables follow the heading.
    tables: usize,
    /// Whether they come between the subsection heading and the map.
    first: bool,
}

/// Check that a map document carrying `extras` still yields the map's rows.
fn ensure_map_is_selected(extras: &Extras) -> Result<()> {
    let block = format!(
        "{} {}\n{}",
        "#".repeat(extras.depth),
        "Long heading ".repeat(extras.repeats),
        "| Note | Detail |\n| --- | --- |\n| extra | row |\n\n".repeat(extras.tables)
    );
    let map = map_document(false);
    let text = if extras.first {
        let rows = map
            .strip_prefix("### 14.13. Coverage map\n")
            .context("fixture starts with the map heading")?;
        format!("### 14.13. Coverage map\n{block}#### 14.13.1. Rows\n{rows}")
    } else {
        format!("{map}\n{block}")
    };
    let numbers = parse_text(&text, &sections())?
        .rows
        .into_iter()
        .map(|row| row.number)
        .collect::<Vec<_>>();
    let expected = (13..21).map(|n| format!("{n:04}")).collect::<Vec<_>>();
    ensure!(
        numbers == expected,
        "expected rows {expected:?}, found {numbers:?}"
    );
    Ok(())
}

/// A long, deeper heading and its extra tables must not displace the map,
/// whether they follow it or come between the subsection heading and it.
#[rstest]
#[case::extra_tables_after_the_map(false)]
#[case::extra_tables_before_the_map(true)]
fn long_deeper_heading_tables_leave_the_map_selected(#[case] first: bool) -> Result<()> {
    ensure_map_is_selected(&Extras {
        depth: 4,
        repeats: 256,
        tables: 64,
        first,
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "tests/rfc_stdlib_coverage/map_document_tests.proptest-regressions",
        ))),
        ..ProptestConfig::default()
    })]

    /// The map's eight rows are found whatever deeper heading and tables sit beside it.
    #[test]
    fn deeper_headings_never_displace_the_map(
        extras in (4_usize..=6, 1_usize..=256, 0_usize..=128, any::<bool>())
            .prop_map(|(depth, repeats, tables, first)| Extras { depth, repeats, tables, first }),
    ) {
        ensure_map_is_selected(&extras)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
    }
}
