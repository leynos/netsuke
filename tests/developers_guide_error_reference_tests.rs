//! Contract tying the developers' guide error reference to the enums.
//!
//! The guide tabulates every `NinjaGenError` and `RunnerError` variant so a
//! maintainer can see what each reports. Neither enum is `#[non_exhaustive]`,
//! so a new variant is a breaking addition that must reach the table; this
//! test fails when the source and the reference disagree in either direction.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use std::collections::BTreeSet;
use test_support::fs as test_fs;

/// Collect the variant names an enum source file declares at its top level.
///
/// A variant line is indented exactly four spaces and starts with an
/// upper-case identifier followed by `{`, `(`, or `,`; fields, attributes, and
/// doc comments never match that shape.
fn declared_variants(source: &str, enum_name: &str) -> Result<BTreeSet<String>> {
    let header = format!("pub enum {enum_name} {{");
    let body = source
        .split_once(&header)
        .with_context(|| format!("{enum_name} should be declared"))?
        .1
        .split_once("\n}\n")
        .with_context(|| format!("{enum_name} should have a closing brace"))?
        .0;
    Ok(body
        .lines()
        .filter_map(|line| line.strip_prefix("    "))
        .filter(|line| line.starts_with(|first: char| first.is_ascii_uppercase()))
        .filter_map(|line| line.split([' ', '{', '(', ',']).next())
        .map(str::to_owned)
        .collect())
}

/// Collect the variants a guide table lists in its first column.
fn tabulated_variants(guide: &str, enum_name: &str) -> Result<BTreeSet<String>> {
    let heading = format!("| `{enum_name}` variant");
    let table = guide
        .split_once(&heading)
        .with_context(|| format!("the guide should tabulate {enum_name}"))?
        .1
        .split_once("\n\n")
        .with_context(|| format!("the {enum_name} table should end with a blank line"))?
        .0;
    Ok(table
        .lines()
        .filter_map(|row| row.strip_prefix("| `"))
        .filter_map(|row| row.split('`').next())
        .map(str::to_owned)
        .collect())
}

#[rstest]
#[case::ninja_generation("NinjaGenError", "src/ninja_gen/error.rs")]
#[case::runner("RunnerError", "src/runner/error.rs")]
fn error_reference_lists_exactly_the_declared_variants(
    #[case] enum_name: &str,
    #[case] source_path: &str,
) -> Result<()> {
    let source =
        test_fs::read_to_string(source_path).with_context(|| format!("read {source_path}"))?;
    let guide = test_fs::read_to_string("docs/developers-guide.md")
        .context("read docs/developers-guide.md")?;
    let declared = declared_variants(&source, enum_name)?;
    let tabulated = tabulated_variants(&guide, enum_name)?;
    ensure!(
        declared.len() > 1,
        "{source_path} should declare several {enum_name} variants, found {declared:?}"
    );
    ensure!(
        declared == tabulated,
        "docs/developers-guide.md should tabulate exactly the {enum_name} variants\n\
         missing from the guide: {:?}\nnot in the source: {:?}",
        declared.difference(&tabulated).collect::<Vec<_>>(),
        tabulated.difference(&declared).collect::<Vec<_>>()
    );
    Ok(())
}
