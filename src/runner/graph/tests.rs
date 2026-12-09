//! Unit tests for the bounded graph publication helpers.
//!
//! The helpers and their request type stay in the parent module; these
//! tests pin the refusal and publication boundaries they own.

use std::cell::{Cell, RefCell};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use rstest::rstest;
use test_support::fs as test_fs;

use super::{ArtefactRequest, render_and_publish, render_artefact, render_json_result};
use crate::graph_view::render::ArtifactBudgetError;
use crate::graph_view::{GraphView, NodeKind, NodeView};

/// Return an empty view whose DOT document is a fixed small size.
fn empty_view() -> GraphView {
    GraphView {
        default_targets: Vec::new(),
        nodes: Vec::new(),
        edges: Vec::new(),
        limit: None,
    }
}

/// Return a view whose path needs both DOT and HTML escaping.
fn escaped_view() -> GraphView {
    GraphView {
        default_targets: Vec::new(),
        nodes: vec![NodeView {
            path: Utf8PathBuf::from("src/a<b>&c.c"),
            kind: NodeKind::Source,
            action_id: None,
            description: None,
        }],
        edges: Vec::new(),
        limit: None,
    }
}

/// Assert that `result` is the budget refusal at `limit`.
fn assert_budget_refusal(result: Result<String>, limit: usize) {
    let error = result.expect_err("an undersized ceiling must refuse output");
    let budget = error
        .downcast_ref::<ArtifactBudgetError>()
        .expect("the refusal must retain its budget error");
    assert!(
        matches!(
            budget,
            ArtifactBudgetError::Exceeded { limit: refused, .. } if *refused == limit
        ),
        "the refusal must carry the {limit}-byte ceiling: {budget:?}"
    );
}

/// Render an empty DOT view under `limit` and write it to `path`.
fn publish_to(path: &Path, limit: usize) -> Result<()> {
    render_and_publish(
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit,
        },
        |content| {
            test_fs::write(path, content)?;
            Ok(())
        },
    )
}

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

#[rstest]
#[case::plain(Some("graph"))]
#[case::escaped(Some("line\n\"quoted\""))]
fn render_json_result_refuses_an_undersized_ceiling(#[case] content: Option<&str>) {
    assert_budget_refusal(render_json_result(content, 8), 8);
}

#[rstest]
#[case::absent(false)]
#[case::preexisting(true)]
fn render_and_publish_leaves_the_destination_unchanged(#[case] seed: bool) -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let path = temp.path().join("graph.dot");
    if seed {
        test_fs::write(&path, "original").context("seed the destination")?;
    }
    let result = publish_to(&path, 8);
    ensure!(
        result.is_err(),
        "an eight-byte ceiling must refuse publication"
    );
    if seed {
        ensure!(
            test_fs::read_to_string(&path).context("read the destination")? == "original",
            "a refused artefact must not overwrite the destination"
        );
    } else {
        ensure!(
            !test_fs::exists(&path),
            "a refused artefact must not create the destination"
        );
    }
    Ok(())
}

#[test]
fn render_json_result_admits_an_envelope_within_the_limit() -> Result<()> {
    let json = render_json_result(Some("graph"), 1_048_576)?;
    ensure!(
        json.contains("\"command\": \"graph\""),
        "the admitted envelope must carry the graph command: {json:.80}"
    );
    Ok(())
}

#[test]
fn render_and_publish_does_not_touch_the_destination_on_refusal() {
    let published = Cell::new(false);
    let result = render_and_publish(
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 8,
        },
        |_| {
            published.set(true);
            Ok(())
        },
    );
    assert!(
        result.is_err(),
        "an eight-byte ceiling must refuse publication"
    );
    assert!(
        !published.get(),
        "a refused artefact must not reach the destination"
    );
}

#[test]
fn render_and_publish_publishes_an_admitted_artefact() -> Result<()> {
    let published = RefCell::new(String::new());
    render_and_publish(
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 4096,
        },
        |content| {
            *published.borrow_mut() = content.to_owned();
            Ok(())
        },
    )?;
    ensure!(
        published.borrow().starts_with("digraph netsuke {"),
        "the admitted artefact must reach the destination"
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

#[test]
fn render_json_result_escapes_control_and_quote_content() -> Result<()> {
    let json = render_json_result(Some("line\n\"quoted\""), 1_048_576)?;
    ensure!(
        json.contains("line\\n\\\"quoted\\\""),
        "the envelope must JSON-escape content: {json:.120}"
    );
    Ok(())
}
