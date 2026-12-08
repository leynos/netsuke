//! Boundary tests for the graph projection budget.
//!
//! The production ceilings are deliberately high, so these tests pin the
//! arithmetic with a private limits seam and keep the reported trigger (`n`
//! independent outputs crossed with `m` independent dependencies) as a named
//! case against the real defaults.

use std::sync::Arc;

use anyhow::{Result, ensure};

use crate::graph_view::GraphView;
use crate::graph_view::budget::{
    DEFAULT_MAX_PROJECTED_BYTES, DEFAULT_MAX_PROJECTED_EDGES, GraphViewError, ProjectionLimits,
    ProjectionSize,
};
use crate::ir::BuildGraph;

use super::support::{EdgeFixture, add_edge, make_action, p};

/// Build one edge whose output and dependency lists multiply to `edges`.
fn cross_product_graph(output_count: usize, dependency_count: usize) -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("a".into(), make_action(Some("cross product")));
    let output_names: Vec<String> = (0..output_count)
        .map(|index| format!("out/{index:04}"))
        .collect();
    let dependency_names: Vec<String> = (0..dependency_count)
        .map(|index| format!("src/{index:04}"))
        .collect();
    let outputs: Vec<&str> = output_names.iter().map(String::as_str).collect();
    let dependencies: Vec<&str> = dependency_names.iter().map(String::as_str).collect();
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "a",
            inputs: &dependencies,
            explicit_outputs: &outputs,
            ..EdgeFixture::default()
        },
    );
    graph
}

fn limits(edges: usize, bytes: usize) -> ProjectionLimits {
    ProjectionLimits { edges, bytes }
}

#[test]
fn compact_cross_product_is_refused_at_the_default_edge_ceiling() {
    let graph = cross_product_graph(320, 640);
    let error = GraphView::try_from_build_graph(&graph)
        .expect_err("204800 expanded edges must exceed the default ceiling");
    let (required, limit) = match error {
        GraphViewError::EdgeBudgetExceeded {
            required, limit, ..
        } => (required, limit),
        GraphViewError::ByteBudgetExceeded {
            required, limit, ..
        } => panic!(
            "the refusal must name the edge budget, not the byte budget \
             ({required} bytes > {limit})"
        ),
    };
    assert_eq!(
        required, 204_800,
        "the refusal must report the expanded cross product"
    );
    assert_eq!(
        limit, DEFAULT_MAX_PROJECTED_EDGES,
        "the refusal must report the fixed production ceiling"
    );
}

#[test]
fn projection_equal_to_the_edge_ceiling_is_admitted() -> Result<()> {
    let graph = cross_product_graph(10, 10);
    let view = GraphView::try_from_build_graph_with_limits(&graph, limits(100, usize::MAX))?;
    ensure!(
        view.edges.len() == 100,
        "an exact-ceiling projection must materialize every edge: {}",
        view.edges.len()
    );
    Ok(())
}

#[test]
fn projection_one_edge_past_the_ceiling_is_refused() {
    let graph = cross_product_graph(10, 10);
    let error = GraphView::try_from_build_graph_with_limits(&graph, limits(99, usize::MAX))
        .expect_err("one edge past the ceiling must be refused");
    assert!(
        matches!(
            &error,
            GraphViewError::EdgeBudgetExceeded {
                required: 100,
                limit: 99,
                ..
            }
        ),
        "the refusal must name the required and admitted edge counts: {error}"
    );
}

#[test]
fn projection_equal_to_the_byte_ceiling_is_admitted_and_one_byte_short_is_refused() -> Result<()> {
    let graph = cross_product_graph(4, 4);
    let exact = ProjectionSize::measure(&graph).bytes();
    ensure!(exact > 0, "a non-empty graph must charge some bytes");
    GraphView::try_from_build_graph_with_limits(&graph, limits(usize::MAX, exact))?;
    let error = GraphView::try_from_build_graph_with_limits(&graph, limits(usize::MAX, exact - 1))
        .expect_err("one modelled byte past the ceiling must be refused");
    ensure!(
        matches!(&error, GraphViewError::ByteBudgetExceeded { .. }),
        "the refusal must name the byte budget: {error}"
    );
    Ok(())
}

#[test]
fn repeated_dependencies_are_charged_before_deduplication() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph.actions.insert("a".into(), make_action(None));
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "a",
            inputs: &["src/a", "src/a"],
            explicit_outputs: &["out/a", "out/b"],
            ..EdgeFixture::default()
        },
    );
    let size = ProjectionSize::measure(&graph);
    ensure!(
        size.edges() == 4,
        "the model must charge the full cross product, not its deduplicated size"
    );
    let view = GraphView::try_from_build_graph(&graph)?;
    ensure!(
        view.edges.len() == 2,
        "the projection still deduplicates identical edges: {}",
        view.edges.len()
    );
    Ok(())
}

#[test]
fn target_metadata_is_shared_across_one_actions_outputs() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph.actions.insert(
        "a".into(),
        make_action(Some("one shared description allocation")),
    );
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "a",
            explicit_outputs: &["out/a", "out/b"],
            ..EdgeFixture::default()
        },
    );
    let view = GraphView::try_from_build_graph(&graph)?;
    let first = view
        .nodes
        .iter()
        .find(|node| node.path == p("out/a"))
        .and_then(|node| node.description.as_ref())
        .expect("the first output must carry the action description");
    let second = view
        .nodes
        .iter()
        .find(|node| node.path == p("out/b"))
        .and_then(|node| node.description.as_ref())
        .expect("the second output must carry the action description");
    ensure!(
        Arc::ptr_eq(first, second),
        "outputs of one action must share one description allocation"
    );
    Ok(())
}

#[test]
fn unrepresentable_measurements_saturate_rather_than_wrap() {
    let mut size = ProjectionSize::default();
    size.charge_product(usize::MAX, 2);
    assert_eq!(
        size.bytes(),
        usize::MAX,
        "an unrepresentable byte estimate must saturate"
    );
    assert!(
        matches!(
            size.check(limits(usize::MAX, DEFAULT_MAX_PROJECTED_BYTES)),
            Err(GraphViewError::ByteBudgetExceeded {
                required: usize::MAX,
                ..
            })
        ),
        "a saturated estimate must be refused by the production byte ceiling"
    );
}
