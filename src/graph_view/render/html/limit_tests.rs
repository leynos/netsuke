//! Boundary tests for the layout ceilings of the public HTML renderer.
//!
//! The ceilings are stated here as literals so that a change to the shared
//! projection policy is noticed where it alters the public renderer.

use std::io;

use anyhow::{Context, Result, bail, ensure};
use camino::Utf8PathBuf;
use rstest::rstest;

use crate::graph_view::budget::GraphViewError;
use crate::graph_view::render::{GraphRenderError, GraphRenderer};
use crate::graph_view::{EdgeClass, EdgeView, GraphView, NodeKind, NodeView};

use super::HtmlRenderer;

/// Greatest number of edges the renderer lays out.
const EDGE_CEILING: usize = 100_000;

/// Greatest number of node and default-target references it lays out.
const REFERENCE_CEILING: usize = 200_000;

/// Return a source node named `path`.
fn source(path: String) -> NodeView {
    NodeView {
        path: Utf8PathBuf::from(path),
        kind: NodeKind::Source,
        action_id: None,
        description: None,
    }
}

/// Return a single dependency chain of `edges` edges.
fn chain(edges: usize) -> GraphView {
    GraphView {
        default_targets: Vec::new(),
        nodes: (0..=edges).map(|i| source(format!("n{i}"))).collect(),
        edges: (0..edges)
            .map(|i| EdgeView {
                from: Utf8PathBuf::from(format!("n{i}")),
                to: Utf8PathBuf::from(format!("n{}", i + 1)),
                class: EdgeClass::Explicit,
            })
            .collect(),
        limit: None,
    }
}

/// Return an edgeless view holding the given reference counts.
fn references(nodes: usize, default_targets: usize) -> GraphView {
    GraphView {
        default_targets: vec![Utf8PathBuf::from("n"); default_targets],
        nodes: vec![source("n".to_owned()); nodes],
        edges: Vec::new(),
        limit: None,
    }
}

/// Render `view`, expecting a refusal that leaves the sink untouched.
fn refusal(view: &GraphView) -> Result<GraphViewError> {
    let mut page = Vec::new();
    let outcome = HtmlRenderer::default().render(view, &mut page);
    ensure!(page.is_empty(), "a refused view must write nothing");
    let Err(GraphRenderError::Io { source }) = outcome else {
        bail!("expected an I/O refusal, got {outcome:?}");
    };
    ensure!(
        source.kind() == io::ErrorKind::InvalidInput,
        "unexpected error kind: {source:?}"
    );
    source
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<GraphViewError>())
        .cloned()
        .context("the refusal must carry the exceeded ceiling")
}

#[test]
fn chain_at_the_edge_ceiling_renders_at_its_full_width() -> Result<()> {
    let mut page = Vec::new();
    HtmlRenderer::default()
        .render(&chain(EDGE_CEILING), &mut page)
        .context("the edge ceiling is inclusive")?;
    let html = String::from_utf8(page).context("utf-8")?;
    // Margins, 100,000 columns of 240 pixels, and one 200 pixel node.
    ensure!(
        html.contains("width=\"24000248\""),
        "the deepest column must keep exact coordinates"
    );
    Ok(())
}

#[test]
fn one_edge_over_the_ceiling_is_refused() -> Result<()> {
    let error = refusal(&chain(EDGE_CEILING + 1))?;
    ensure!(
        matches!(
            error,
            GraphViewError::TooManyEdges {
                required: 100_001,
                limit: EDGE_CEILING,
                ..
            }
        ),
        "unexpected refusal: {error:?}"
    );
    Ok(())
}

#[rstest]
#[case::nodes_only(REFERENCE_CEILING, 0)]
#[case::nodes_and_default_targets(1, REFERENCE_CEILING - 1)]
fn references_at_the_ceiling_render(
    #[case] nodes: usize,
    #[case] default_targets: usize,
) -> Result<()> {
    HtmlRenderer::default()
        .render(&references(nodes, default_targets), &mut io::sink())
        .context("the reference ceiling is inclusive")
}

#[rstest]
#[case::nodes_only(REFERENCE_CEILING + 1, 0)]
#[case::nodes_and_default_targets(1, REFERENCE_CEILING)]
fn one_reference_over_the_ceiling_is_refused(
    #[case] nodes: usize,
    #[case] default_targets: usize,
) -> Result<()> {
    let error = refusal(&references(nodes, default_targets))?;
    ensure!(
        matches!(
            error,
            GraphViewError::ReferenceOverflow {
                required: 200_001,
                limit: REFERENCE_CEILING,
                ..
            }
        ),
        "unexpected refusal: {error:?}"
    );
    Ok(())
}
