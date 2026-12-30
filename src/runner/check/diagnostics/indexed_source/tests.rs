//! Compare indexed JSON reads with miette's byte-oriented String source.

use anyhow::{Context, Result, ensure};
use miette::{SourceCode, SourceSpan};
use rstest::rstest;

use super::{BLOCK_BYTES, IndexedSource};

/// Compare the exposed window and all coordinates for a read.
fn compare_read(indexed: &IndexedSource, span: SourceSpan, context: usize) -> Result<()> {
    let original = indexed.text.read_span(&span, context, context)?;
    let actual = indexed.read_span(&span, context, context)?;
    ensure!(
        original.data() == actual.data() && original.span() == actual.span(),
        "window differs at {span:?} with context {context}"
    );
    let expected = (original.line(), original.column(), original.line_count());
    let observed = (actual.line(), actual.column(), actual.line_count());
    ensure!(
        observed == expected,
        "coordinates differ at {span:?} with context {context}: {observed:?} vs {expected:?}"
    );
    Ok(())
}

#[rstest]
#[case("")]
#[case("λ𐐀\r\nab\rxy\n")]
#[case("\r\n\n\r\r\n")]
fn match_miette_for_every_byte_range(#[case] text: &str) -> Result<()> {
    let indexed = IndexedSource::new(text.to_owned());
    for start in 0..=text.len() {
        for end in start..=text.len() {
            compare_read(&indexed, (start, end - start).into(), 0)?;
        }
    }
    Ok(())
}

#[rstest]
fn a_split_crlf_keeps_its_original_byte_coordinates() -> Result<()> {
    let text = format!(
        "{}\r\nλ\r{}",
        "x".repeat(BLOCK_BYTES - 1),
        "a".repeat(BLOCK_BYTES)
    );
    let indexed = IndexedSource::new(text);
    compare_read(&indexed, (BLOCK_BYTES, 3).into(), 1)?;
    ensure!(
        indexed.index.get().is_none(),
        "context reads must bypass the index"
    );
    for start in (BLOCK_BYTES - 2)..=(BLOCK_BYTES + 3) {
        compare_read(&indexed, (start, 1).into(), 0)?;
        compare_read(&indexed, (start, BLOCK_BYTES).into(), 0)?;
    }
    compare_read(&indexed, (indexed.text.len(), 0).into(), 0)?;
    ensure!(
        indexed
            .index
            .get()
            .is_some_and(|entries| entries.len() == 3),
        "retain only the origin and two full-block checkpoints"
    );
    Ok(())
}

#[rstest]
#[case(4, 0)]
#[case(0, 4)]
#[case(1, usize::MAX)]
fn reject_invalid_ranges_before_indexing(#[case] start: usize, #[case] length: usize) {
    let indexed = IndexedSource::new("abc".to_owned());
    let span = (start, length).into();
    assert!(
        matches!(
            indexed.read_span(&span, 0, 0),
            Err(miette::MietteError::OutOfBounds)
        ),
        "reject invalid span {span:?}"
    );
    assert!(indexed.index.get().is_none(), "invalid reads need no index");
}

#[rstest]
fn an_unlimited_result_uses_the_reports_shared_index() -> Result<()> {
    use super::super::super::json;
    use super::super::CheckReport;
    use crate::lint::document::Span;
    use crate::lint::{Bounds, FailOn, Finding, Outcome, Severity, registry};

    let text = "$$SRC ".repeat(1024);
    let rule = registry::meta_by_name("manual-ninja-escape").context("missing migration rule")?;
    let findings = text
        .match_indices("$$")
        .map(|(offset, marker)| {
            Finding::spanned(
                rule,
                Severity::Warning,
                "doubled dollar",
                Span::new(offset, offset + marker.len()),
            )
        })
        .collect();
    let report = CheckReport::new(
        "Netsukefile",
        text,
        Outcome {
            findings,
            suppressed: 0,
        },
        Bounds {
            limit: 0,
            threshold: FailOn::Error,
        },
    );
    let source = report.source.inner();
    ensure!(
        source.index.get().is_none(),
        "constructing a report must not scan the source"
    );
    let output = json::render_result(&report)?;
    ensure!(
        output.matches("\"primary_span\"").count() == 1024,
        "render every finding"
    );
    ensure!(
        source.index.get().is_some_and(|entries| entries.len() == 7),
        "the JSON adapter should populate one checkpoint per complete KiB"
    );
    Ok(())
}
