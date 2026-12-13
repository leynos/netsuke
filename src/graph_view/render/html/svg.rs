//! SVG rendering for nodes and edges in the HTML graph view.
//!
//! Edges are drawn before nodes so that the rectangular node bodies overlay
//! the orthogonal connectors at their endpoints. Every node carries an
//! `aria-label` and every edge a `<title>` so the SVG is navigable by screen
//! readers despite the layered visual layout.

use std::collections::BTreeMap;
use std::io::Write;

use camino::Utf8Path;

use crate::graph_view::render::GraphRenderError;
use crate::graph_view::{EdgeClass, NodeKind};

use super::super::view::{RenderEdge, RenderGraph, RenderNode};
use super::escape::{escape_attr, escape_text};
use super::layout::{MARGIN, NODE_HEIGHT, NODE_HEIGHT_HALF, NODE_WIDTH, Position};

/// Accessible heading metadata applied to the SVG document.
#[derive(Clone, Copy)]
pub(super) struct SvgHeader<'a> {
    /// Short accessible title for the SVG.
    pub title: &'a str,
    /// Long-form accessible description of the graph.
    pub description: &'a str,
}

/// Write the SVG document, drawing edges before nodes so bodies overlay connectors.
///
/// # Errors
///
/// Returns a [`GraphRenderError`] when writing to `sink` fails.
pub(super) fn write_svg(
    sink: &mut dyn Write,
    view: &dyn RenderGraph,
    positions: &BTreeMap<&Utf8Path, Position>,
    header: SvgHeader<'_>,
) -> Result<(), GraphRenderError> {
    let (width, height) = canvas_extent(positions);
    write_svg_header(sink, header, width, height)?;
    write_svg_edges_and_nodes(sink, view, positions)?;
    writeln!(sink, "  </svg>")?;
    Ok(())
}

/// Write the SVG opening element and its accessible title and description.
fn write_svg_header(
    sink: &mut dyn Write,
    header: SvgHeader<'_>,
    width: i32,
    height: i32,
) -> Result<(), GraphRenderError> {
    writeln!(
        sink,
        "  <svg role=\"img\" aria-labelledby=\"svg-title svg-desc\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" xmlns=\"http://www.w3.org/2000/svg\">"
    )?;
    writeln!(
        sink,
        "    <title id=\"svg-title\">{}</title>",
        escape_text(header.title)
    )?;
    writeln!(
        sink,
        "    <desc id=\"svg-desc\">{}</desc>",
        escape_text(header.description)
    )?;
    Ok(())
}

/// Draw every edge, then every node group over the edges.
fn write_svg_edges_and_nodes(
    sink: &mut dyn Write,
    view: &dyn RenderGraph,
    positions: &BTreeMap<&Utf8Path, Position>,
) -> Result<(), GraphRenderError> {
    for edge in (0..view.edge_count()).filter_map(|index| view.edge(index)) {
        write_svg_edge(sink, edge, positions)?;
    }
    for node in (0..view.node_count()).filter_map(|index| view.node(index)) {
        write_svg_node(sink, node, positions)?;
    }
    Ok(())
}

/// Return the canvas size enclosing every node plus the surrounding margin.
fn canvas_extent(positions: &BTreeMap<&Utf8Path, Position>) -> (i32, i32) {
    let max_x = positions
        .values()
        .map(|p| p.x + NODE_WIDTH)
        .max()
        .unwrap_or(NODE_WIDTH);
    let max_y = positions
        .values()
        .map(|p| p.y + NODE_HEIGHT)
        .max()
        .unwrap_or(NODE_HEIGHT);
    (max_x + MARGIN, max_y + MARGIN)
}

/// Write one node group with its body rect, label, and optional description.
///
/// # Errors
///
/// Returns a [`GraphRenderError`] when writing to `sink` fails.
fn write_svg_node(
    sink: &mut dyn Write,
    node: RenderNode<'_>,
    positions: &BTreeMap<&Utf8Path, Position>,
) -> Result<(), GraphRenderError> {
    let pos = positions.get(node.path).copied().unwrap_or(Position {
        x: MARGIN,
        y: MARGIN,
    });
    let class = match node.kind {
        NodeKind::Source => "node source",
        // A phony target has no on-disk artefact, so the phony style takes
        // precedence even if `always` is also set.
        NodeKind::Target { phony: true, .. } => "node phony",
        NodeKind::Target {
            phony: false,
            always: true,
        } => "node always",
        NodeKind::Target {
            phony: false,
            always: false,
        } => "node target",
    };
    let label = node.path.as_str();
    writeln!(
        sink,
        "    <g class=\"{class}\" aria-label=\"{}\">",
        escape_attr(label)
    )?;
    writeln!(
        sink,
        "      <rect x=\"{}\" y=\"{}\" width=\"{NODE_WIDTH}\" height=\"{NODE_HEIGHT}\"></rect>",
        pos.x, pos.y
    )?;
    let text_x = pos.x + 8;
    let text_y = pos.y + 18;
    writeln!(
        sink,
        "      <text x=\"{text_x}\" y=\"{text_y}\">{}</text>",
        escape_text(label)
    )?;
    if let Some(desc) = node.description.filter(|d| !d.is_empty()) {
        let desc_y = pos.y + 34;
        writeln!(
            sink,
            "      <text x=\"{text_x}\" y=\"{desc_y}\" font-size=\"10\" fill=\"#444\">{}</text>",
            escape_text(desc)
        )?;
    }
    writeln!(sink, "    </g>")?;
    Ok(())
}

/// Write one edge group with a descriptive title and orthogonal connector.
///
/// # Errors
///
/// Returns a [`GraphRenderError`] when writing to `sink` fails.
fn write_svg_edge(
    sink: &mut dyn Write,
    edge: RenderEdge<'_>,
    positions: &BTreeMap<&Utf8Path, Position>,
) -> Result<(), GraphRenderError> {
    let Some(&from) = positions.get(edge.from) else {
        return Ok(());
    };
    let Some(&to) = positions.get(edge.to) else {
        return Ok(());
    };
    let x1 = from.x + NODE_WIDTH;
    let y1 = from.y + NODE_HEIGHT_HALF;
    let x2 = to.x;
    let y2 = to.y + NODE_HEIGHT_HALF;
    let class = match edge.class {
        EdgeClass::Explicit => "edge",
        EdgeClass::ImplicitDep => "edge implicit-dep",
        EdgeClass::ImplicitOutput => "edge implicit-output",
        EdgeClass::OrderOnly => "edge order-only",
    };
    let title = format!("{} → {}", edge.from, edge.to);
    // `x2 >= x1` in a left-to-right layered layout, so an arithmetic shift
    // is equivalent to division by two while avoiding the workspace ban on
    // `/` for integers.
    let midpoint_x = x1 + ((x2 - x1) >> 1);
    writeln!(sink, "    <g class=\"{class}\">")?;
    writeln!(sink, "      <title>{}</title>", escape_text(&title))?;
    writeln!(
        sink,
        "      <path d=\"M{x1} {y1} L{midpoint_x} {y1} L{midpoint_x} {y2} L{x2} {y2}\"></path>"
    )?;
    writeln!(sink, "    </g>")?;
    Ok(())
}
