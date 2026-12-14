//! Equivalence tests between the owned and borrowed graph projections.
//!
//! The command renders the crate-internal borrowed projection while library
//! callers render the owned [`GraphView`]. Both feed the same renderer logic,
//! so their DOT and HTML bytes must match for every supported graph shape. The
//! fixtures below cover escaped text and all four edge classes.

use anyhow::{Context, Result, ensure};

use crate::graph_view::render::dot::render_dot;
use crate::graph_view::render::view::RenderGraph;
use crate::graph_view::render_html::HtmlRenderer;
use crate::graph_view::{CommandGraphView, GraphView};
use crate::ir::BuildGraph;

use super::support::{EdgeFixture, add_edge, make_action, project};

/// Render `view` as DOT through the shared DOT renderer.
fn dot_of(view: &dyn RenderGraph) -> Result<String> {
    let mut out = Vec::new();
    render_dot(view, &mut out).context("render DOT")?;
    String::from_utf8(out).context("DOT renderer emits UTF-8")
}

/// Render `view` as HTML through the shared HTML renderer.
fn html_of(view: &dyn RenderGraph) -> Result<String> {
    let mut out = Vec::new();
    HtmlRenderer::new(Some("en-US"))
        .render_graph(view, &mut out)
        .context("render HTML")?;
    String::from_utf8(out).context("HTML renderer emits UTF-8")
}

/// Build a graph whose paths need DOT and HTML escaping.
fn escaped_graph() -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph.actions.insert(
        "a<b>&c".into(),
        make_action(Some("compile \"quoted\" & <angled>")),
    );
    graph.default_targets.push(super::support::p("out/a<b>&c"));
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "a<b>&c",
            inputs: &["src/a<b>&c.c"],
            implicit_deps: &["include/q\"uote.h"],
            explicit_outputs: &["out/a<b>&c"],
            implicit_outputs: &["out/a<b>&c.d"],
            order_only_deps: &["build dir"],
            ..EdgeFixture::default()
        },
    );
    graph
}

/// Build a graph with several edges touching every edge class.
fn mixed_class_graph() -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("link".into(), make_action(Some("link app")));
    graph.actions.insert("gen".into(), make_action(None));
    graph.default_targets.push(super::support::p("out/app"));
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "link",
            inputs: &["out/a.o", "out/b.o"],
            implicit_deps: &["include/config.h"],
            explicit_outputs: &["out/app"],
            order_only_deps: &["mkdir"],
            ..EdgeFixture::default()
        },
    );
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "gen",
            inputs: &["src/gen.txt"],
            explicit_outputs: &["out/gen.h"],
            implicit_outputs: &["out/gen.stamp"],
            ..EdgeFixture::default()
        },
    );
    graph
}

fn assert_projection_equivalence(graph: &BuildGraph) -> Result<()> {
    let owned: GraphView = project(graph);
    let borrowed = CommandGraphView::try_from_build_graph(graph)
        .map_err(|error| anyhow::anyhow!("command projection refused: {error}"))?;
    ensure!(
        dot_of(&owned)? == dot_of(&borrowed)?,
        "owned and borrowed DOT must be byte identical"
    );
    ensure!(
        html_of(&owned)? == html_of(&borrowed)?,
        "owned and borrowed HTML must be byte identical"
    );
    Ok(())
}

#[test]
fn owned_and_borrowed_projections_render_identically_for_escaped_paths() -> Result<()> {
    assert_projection_equivalence(&escaped_graph())
}

#[test]
fn owned_and_borrowed_projections_render_identically_for_every_edge_class() -> Result<()> {
    assert_projection_equivalence(&mixed_class_graph())
}

#[test]
fn owned_and_borrowed_projections_render_identically_for_an_empty_graph() -> Result<()> {
    assert_projection_equivalence(&BuildGraph::default())
}

#[test]
fn component_equal_spellings_share_one_node_and_edge_endpoint() {
    let mut graph = BuildGraph::default();
    graph.actions.insert("gen".into(), make_action(None));
    graph.actions.insert("use".into(), make_action(None));
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "gen",
            explicit_outputs: &["out/./gen.h"],
            ..EdgeFixture::default()
        },
    );
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "use",
            inputs: &["out/gen.h"],
            explicit_outputs: &["out/app"],
            ..EdgeFixture::default()
        },
    );
    let view = CommandGraphView::try_from_build_graph(&graph)
        .expect("the fixture graph must fit the projection ceilings");
    let spellings: std::collections::BTreeSet<&str> = view
        .nodes
        .iter()
        .filter(|node| node.path.as_str().replace("/./", "/") == "out/gen.h")
        .map(|node| node.path.as_str())
        .collect();
    assert_eq!(
        spellings.len(),
        1,
        "one logical path must render as a single node: {spellings:?}"
    );
    for edge in &view.edges {
        assert_eq!(
            edge.to.as_str().replace("/./", "/"),
            edge.to.as_str(),
            "an edge endpoint must use the representative spelling: {}",
            edge.to
        );
    }
}
