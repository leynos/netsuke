//! Artefact rendering boundaries: escaping, exact limits, and refusal.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use tracing_subscriber::filter::LevelFilter;

use super::super::refusal::{artefact_reason, record_artefact_refusal};
use super::super::{ArtefactRequest, RenderFailure, render_artefact};
use super::{assert_budget_refusal, empty_view, escaped_view};
use crate::graph_view::render::ArtifactBudgetError;
use crate::test_tracing_capture::with_test_subscriber;

/// Which renderer a refusal case drives.
#[derive(Clone, Copy)]
enum RefusalTarget {
    /// Plain DOT output.
    Dot,
    /// HTML output whose embedded DOT needs escaping.
    EscapedHtml,
}

#[rstest]
#[case::dot(RefusalTarget::Dot, 8)]
#[case::escaped_html(RefusalTarget::EscapedHtml, 32)]
fn render_artefact_refuses_an_undersized_ceiling(
    #[case] target: RefusalTarget,
    #[case] limit: usize,
) {
    let empty = empty_view();
    let escaped = escaped_view();
    let request = match target {
        RefusalTarget::Dot => ArtefactRequest {
            view: &empty,
            html: false,
            locale: None,
            limit,
        },
        RefusalTarget::EscapedHtml => ArtefactRequest {
            view: &escaped,
            html: true,
            locale: None,
            limit,
        },
    };
    assert_budget_refusal(render_artefact(request), limit);
}

#[test]
fn render_artefact_escapes_embedded_dot_content() -> Result<()> {
    let html = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: 1_048_576,
    })?;
    ensure!(
        html.contains("src/a&lt;b&gt;&amp;c.c"),
        "the embedded DOT must be HTML-escaped in the page: {html:.120}"
    );
    Ok(())
}

#[test]
fn render_artefact_admits_exactly_its_rendered_length() -> Result<()> {
    let full = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: 1_048_576,
    })?;
    let exact = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: full.len(),
    })?;
    ensure!(
        exact == full,
        "the exact rendered length must be admitted unchanged"
    );
    let below = full.len() - 1;
    assert_budget_refusal(
        render_artefact(ArtefactRequest {
            view: &escaped_view(),
            html: true,
            locale: None,
            limit: below,
        }),
        below,
    );
    Ok(())
}

#[test]
fn render_artefact_refuses_inside_escaped_embedded_dot() -> Result<()> {
    let full = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: 1_048_576,
    })?;
    let dot_start = full
        .find("<pre><code>\n")
        .context("locate the noscript DOT block")?
        + "<pre><code>\n".len();
    let dot_end = full
        .find("</code></pre>")
        .context("locate the noscript DOT terminator")?;
    let dot = full
        .get(dot_start..dot_end)
        .context("slice the DOT block")?;
    ensure!(
        dot.contains("src/a&lt;b&gt;&amp;c.c"),
        "the DOT block must carry the escaped path: {dot:.120}"
    );
    let mid = dot_start.midpoint(dot_end);
    assert_budget_refusal(
        render_artefact(ArtefactRequest {
            view: &escaped_view(),
            html: true,
            locale: None,
            limit: mid,
        }),
        mid,
    );
    Ok(())
}

#[test]
fn render_artefact_admits_a_document_within_the_limit() -> Result<()> {
    let dot = render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 4096,
    })?;
    ensure!(
        dot.starts_with("digraph netsuke {"),
        "the admitted artefact must be the DOT document: {dot:.40}"
    );
    Ok(())
}

#[test]
fn render_artefact_is_byte_identical_across_runs() -> Result<()> {
    let first = render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 4096,
    })?;
    let second = render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 4096,
    })?;
    ensure!(
        first == second,
        "repeated renders must produce byte-identical artefacts"
    );
    Ok(())
}

/// A non-UTF-8 artefact refusal reports the encoding reason, not a budget.
#[test]
fn artefact_reason_maps_not_utf8_to_artefact_encoding() -> Result<()> {
    let bytes = vec![0xff, 0xfe];
    let error = String::from_utf8(bytes).expect_err("invalid UTF-8 bytes must fail conversion");
    let refusal = ArtifactBudgetError::from(error);
    ensure!(
        artefact_reason(&refusal) == "artefact_encoding",
        "a NotUtf8 refusal must map to artefact_encoding: {refusal:?}"
    );
    Ok(())
}

/// An exceeded artefact ceiling reports the byte-budget reason.
#[test]
fn render_failure_records_artefact_byte_budget_reason() -> Result<()> {
    let failure = render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 8,
    })
    .expect_err("an eight-byte ceiling must refuse the DOT artefact");
    ensure!(
        matches!(
            &failure,
            RenderFailure::Budget(error) if artefact_reason(error) == "artefact_byte_budget"
        ),
        "an exceeded ceiling must map to artefact_byte_budget: {failure:?}"
    );
    Ok(())
}

/// Capture the single warning emitted when `error` is recorded for `surface`.
fn capture_refusal_warning(error: &ArtifactBudgetError, surface: &'static str) -> Vec<String> {
    with_test_subscriber(LevelFilter::WARN, |captured| {
        record_artefact_refusal(error, surface);
        captured.snapshot()
    })
}

/// Return the budget refusal produced by an eight-byte DOT ceiling.
fn eight_byte_dot_refusal() -> ArtifactBudgetError {
    match render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 8,
    })
    .expect_err("an eight-byte ceiling must refuse the DOT artefact")
    {
        RenderFailure::Budget(error) => error,
        RenderFailure::Render(other) => {
            panic!("the refused artefact must be a budget failure: {other:?}")
        }
    }
}

/// A byte-budget refusal warns with its reason, surface, and sizes.
#[test]
fn artefact_budget_refusal_warns_with_reason_and_surface() -> Result<()> {
    let events = capture_refusal_warning(&eight_byte_dot_refusal(), "dot_html");
    ensure!(
        events.len() == 1,
        "one artefact budget refusal must emit one warning: {events:?}"
    );
    let event = events
        .first()
        .context("the captured budget warning must exist")?;
    for field in [
        "reason=\"artefact_budget\"",
        "surface=\"dot_html\"",
        "limit=8",
        "required_at_least=",
    ] {
        ensure!(
            event.contains(field),
            "the warning must carry {field}: {event}"
        );
    }
    Ok(())
}

/// An encoding refusal warns with its reason and surface.
#[test]
fn artefact_encoding_refusal_warns_with_reason_and_surface() -> Result<()> {
    let bytes = vec![0xff, 0xfe];
    let encoding = ArtifactBudgetError::from(
        String::from_utf8(bytes).expect_err("invalid UTF-8 bytes must fail conversion"),
    );
    let events = capture_refusal_warning(&encoding, "json_result");
    ensure!(
        events.len() == 1,
        "one encoding refusal must emit one warning: {events:?}"
    );
    let event = events
        .first()
        .context("the captured encoding warning must exist")?;
    ensure!(
        event.contains("reason=\"artefact_encoding\"") && event.contains("surface=\"json_result\""),
        "the warning must carry the encoding reason and surface: {event}"
    );
    Ok(())
}
