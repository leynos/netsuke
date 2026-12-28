//! Check that each label's metadata and bytes come from one source read.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result, ensure};
use miette::{
    LabeledSpan, MietteDiagnostic, MietteError, NamedSource, SourceCode, SourceSpan, SpanContents,
};
use rstest::rstest;
use serde_json::Value;

use super::render_diagnostic_json;

/// Return an unreadable label, an unnamed label, then a named label.
struct MixedSource {
    /// Count failed as well as successful reads.
    reads: Arc<AtomicUsize>,
    /// Supply a name only for later offsets.
    named: NamedSource<String>,
}

impl SourceCode for MixedSource {
    fn read_span<'a>(
        &'a self,
        span: &SourceSpan,
        before: usize,
        after: usize,
    ) -> Result<Box<dyn SpanContents<'a> + 'a>, MietteError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        match span.offset() {
            0 => Err(MietteError::OutOfBounds),
            1 => self.named.inner().read_span(span, before, after),
            _ => self.named.read_span(span, before, after),
        }
    }
}

#[rstest]
fn read_each_label_once_even_when_the_first_source_is_unnamed() -> Result<()> {
    let reads = Arc::new(AtomicUsize::new(0));
    let source = MixedSource {
        reads: Arc::clone(&reads),
        named: NamedSource::new("later.yml", "abc".to_owned()),
    };
    let labels = (0..3).map(|offset| LabeledSpan::new(None, offset, 1));
    let report = miette::Report::new(MietteDiagnostic::new("mixed sources").with_labels(labels))
        .with_source_code(source);
    let document: Value = serde_json::from_str(&render_diagnostic_json(report.as_ref())?)?;
    let entry = document
        .pointer("/diagnostics/0")
        .context("missing entry")?;
    let spans = entry
        .pointer("/labels")
        .and_then(Value::as_array)
        .context("missing labels")?;
    ensure!(
        spans.len() == 2,
        "only the unreadable label should be omitted"
    );
    ensure!(
        entry.pointer("/source/name") == Some(&Value::from("later.yml"))
            && entry.pointer("/labels/0/snippet") == Some(&Value::from("b"))
            && entry.pointer("/labels/1/snippet") == Some(&Value::from("c")),
        "keep the first available name and both readable labels: {entry}"
    );
    let count = reads.load(Ordering::Relaxed);
    ensure!(
        count == 3,
        "expected one read per label including the failed read, got {count}"
    );
    Ok(())
}

/// Reuse one byte slice at distinct coordinates, then supply different bytes.
#[derive(Default)]
struct MovingSource(AtomicUsize);

impl SourceCode for MovingSource {
    fn read_span<'a>(
        &'a self,
        span: &SourceSpan,
        _before: usize,
        _after: usize,
    ) -> Result<Box<dyn SpanContents<'a> + 'a>, MietteError> {
        let (data, line, column) = match self.0.fetch_add(1, Ordering::Relaxed) {
            0 => (b"abc", 0, 0),
            1 => (b"abc", 1, 0),
            2 => (b"abc", 1, 1),
            _ => (b"xyz", 1, 1),
        };
        Ok(Box::new(miette::MietteSpanContents::new(
            data, *span, line, column, 1,
        )))
    }
}

#[rstest]
fn identical_requested_ranges_can_have_different_source_windows() -> Result<()> {
    let requests = (0..4).map(|_| LabeledSpan::new(None, 0, 3));
    let report = miette::Report::new(MietteDiagnostic::new("custom windows").with_labels(requests))
        .with_source_code(MovingSource::default());
    let document: Value = serde_json::from_str(&render_diagnostic_json(report.as_ref())?)?;
    let labels = document
        .pointer("/diagnostics/0/labels")
        .and_then(Value::as_array)
        .context("missing labels")?;
    let expected = [(1, 1, "abc"), (2, 1, "abc"), (2, 2, "abc"), (2, 2, "xyz")];
    ensure!(
        labels.len() == expected.len(),
        "all four reads must contribute a label"
    );
    for (label, (line, column, snippet)) in labels.iter().zip(expected) {
        ensure!(
            label.get("line") == Some(&Value::from(line))
                && label.get("column") == Some(&Value::from(column))
                && label.get("snippet") == Some(&Value::from(snippet)),
            "stale bytes or coordinates for {line}:{column}: {label}"
        );
    }
    Ok(())
}

#[cfg(feature = "lint")]
#[rstest]
fn repeated_wide_windows_are_measured_once_per_document() -> Result<()> {
    use super::super::{Projection, diagnostic_entry};

    let source = "λ".repeat(4096);
    let length = source.len();
    let label = LabeledSpan::new_primary_with_span(None, (0, length));
    let report = miette::Report::new(MietteDiagnostic::new("wide source").with_labels([label]))
        .with_source_code(source);
    let mut projection = Projection::new();
    for _ in 0..260 {
        let entry = diagnostic_entry(report.as_ref(), &mut projection);
        ensure!(
            entry.labels.len() == 1,
            "keep every label even after exhausting snippets"
        );
    }
    ensure!(
        projection.measured_bytes == length,
        "repeated windows measured {} bytes instead of {length}",
        projection.measured_bytes
    );
    Ok(())
}
