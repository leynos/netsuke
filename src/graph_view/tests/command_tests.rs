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

/// Build a graph where one edge declares `out/./gen.h` and the next consumes
/// `out/gen.h`, so the producer and consumer disagree on the spelling.
fn differing_spelling_graph(producer_first: bool) -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph.actions.insert("gen".into(), make_action(None));
    graph.actions.insert("use".into(), make_action(None));
    let (gen_output, use_input) = if producer_first {
        ("out/./gen.h", "out/gen.h")
    } else {
        ("out/gen.h", "out/./gen.h")
    };
    if producer_first {
        add_edge(
            &mut graph,
            EdgeFixture {
                action_id: "gen",
                explicit_outputs: &[gen_output],
                ..EdgeFixture::default()
            },
        );
    }
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "use",
            inputs: &[use_input],
            explicit_outputs: &["out/app"],
            ..EdgeFixture::default()
        },
    );
    if !producer_first {
        add_edge(
            &mut graph,
            EdgeFixture {
                action_id: "gen",
                explicit_outputs: &[gen_output],
                ..EdgeFixture::default()
            },
        );
    }
    graph
}

/// Assert one spelling for the shared path in nodes and edge endpoints, and
/// that the DOT output names that path exactly once.
fn assert_single_spelling(graph: &BuildGraph) -> Result<()> {
    let view = CommandGraphView::try_from_build_graph(graph)
        .expect("the fixture graph must fit the projection ceilings");
    let representative = "out/gen.h";
    let node_matches = view
        .nodes
        .iter()
        .filter(|node| node.path.as_str().replace("/./", "/") == representative)
        .count();
    ensure!(
        node_matches == 1,
        "the shared path must register as a single node, found {node_matches}"
    );
    for edge in &view.edges {
        for endpoint in [edge.from, edge.to] {
            ensure!(
                !endpoint.as_str().contains("/./"),
                "an edge endpoint must use the representative spelling: {endpoint}"
            );
        }
    }
    let dot = dot_of(&view)?;
    let emitted = dot.matches(&format!("\"{representative}\"")).count();
    ensure!(
        emitted >= 2,
        "the DOT output must reference the one identifier for the node and its edges: {dot}"
    );
    ensure!(
        !dot.contains("out/./gen.h"),
        "the DOT output must not emit the non-representative spelling: {dot}"
    );
    Ok(())
}

#[test]
fn component_equal_spellings_share_one_identifier_in_both_declaration_orders() -> Result<()> {
    assert_single_spelling(&differing_spelling_graph(true))?;
    assert_single_spelling(&differing_spelling_graph(false))
}
