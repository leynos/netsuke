//! Boundary tests for the graph projection budget.
//!
//! The production ceilings are deliberately high, so these tests pin the
//! arithmetic with a private limits seam and keep the reported trigger (`n`
//! independent outputs crossed with `m` independent dependencies) as a named
//! case against the real defaults.

use anyhow::{Result, ensure};

use crate::graph_view::CommandGraphView;
use crate::graph_view::budget::{
    DEFAULT_MAX_PROJECTED_BYTES, DEFAULT_MAX_PROJECTED_EDGES, GraphViewError, ProjectionLimits,
    ProjectionSize,
};
use crate::ir::BuildGraph;

use super::support::{EdgeFixture, add_edge, make_action};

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

const fn limits(edges: usize, bytes: usize) -> ProjectionLimits {
    ProjectionLimits {
        edges,
        references: usize::MAX,
        bytes,
    }
}

#[test]
fn one_edge_byte_model_pins_every_charge() {
    // One action `a` with ten 8-byte outputs crossed with ten 8-byte
    // dependencies. Each literal below is one charge in
    // `ProjectionSize::add_edge`, in source order:
    let expected = 100 * 64 // candidate pairs at the structural allowance
        + 10 * 8 * 10 // dependency paths across outputs
        + 10 * (8 + 64) // dependency node paths and allowances
        + 1 // action identifier `a`
        + 10 * 8 // output paths, once in the registry
        + 10 * 8 * 10 // output paths across dependencies
        + 10 * (8 + 64) // output node paths and allowances
        + 13; // "cross product" description
    let graph = cross_product_graph(10, 10);
    assert_eq!(
        ProjectionSize::measure(&graph).bytes(),
        expected,
        "the one-edge byte model must pin every charge term"
    );
}

#[test]
fn production_defaults_refuse_an_edge_overflow() {
    let graph = cross_product_graph(320, 640);
    assert!(
        matches!(
            CommandGraphView::try_from_build_graph(&graph),
            Err(GraphViewError::TooManyEdges { limit, .. }) if limit == 100_000
        ),
        "the default limits must refuse an edge overflow"
    );
}

#[test]
fn compact_cross_product_is_refused_at_the_default_edge_ceiling() {
    let graph = cross_product_graph(320, 640);
    let error = CommandGraphView::try_from_build_graph(&graph)
        .expect_err("204800 expanded edges must exceed the default ceiling");
    let GraphViewError::TooManyEdges {
        required, limit, ..
    } = &error
    else {
        panic!("the refusal must name the edge budget: {error}");
    };
    assert_eq!(
        *required, 204_800,
        "the refusal must report the expanded cross product"
    );
    assert_eq!(
        *limit, DEFAULT_MAX_PROJECTED_EDGES,
        "the refusal must report the fixed production ceiling"
    );
}

#[test]
fn projection_equal_to_the_edge_ceiling_is_admitted() -> Result<()> {
    let graph = cross_product_graph(10, 10);
    let view = CommandGraphView::try_from_build_graph_with_limits(&graph, limits(100, usize::MAX))?;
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
    let error = CommandGraphView::try_from_build_graph_with_limits(&graph, limits(99, usize::MAX))
        .expect_err("one edge past the ceiling must be refused");
    assert!(
        matches!(
            &error,
            GraphViewError::TooManyEdges {
                required: 100,
                limit: 99,
                ..
            }
        ),
        "the refusal must name the required and admitted edge counts: {error}"
    );
}

#[test]
fn projection_equal_to_the_reference_ceiling_is_admitted_and_one_short_is_refused() {
    let graph = cross_product_graph(10, 10);
    assert_eq!(
        ProjectionSize::measure(&graph).references(),
        20,
        "one edge with ten outputs and ten dependencies registers twenty references"
    );
    CommandGraphView::try_from_build_graph_with_limits(
        &graph,
        ProjectionLimits {
            edges: 100,
            references: 20,
            bytes: usize::MAX,
        },
    )
    .expect("the exact reference ceiling must be admitted");
    let error = CommandGraphView::try_from_build_graph_with_limits(
        &graph,
        ProjectionLimits {
            edges: 100,
            references: 19,
            bytes: usize::MAX,
        },
    )
    .expect_err("one reference past the ceiling must be refused");
    assert!(
        matches!(
            &error,
            GraphViewError::ReferenceOverflow {
                required: 20,
                limit: 19,
                ..
            }
        ),
        "the refusal must name the required and admitted reference counts: {error}"
    );
}

#[test]
fn projection_equal_to_the_byte_ceiling_is_admitted_and_one_byte_short_is_refused() {
    let graph = cross_product_graph(4, 4);
    let exact = ProjectionSize::measure(&graph).bytes();
    assert!(exact > 0, "a non-empty graph must charge some bytes");
    CommandGraphView::try_from_build_graph_with_limits(&graph, limits(usize::MAX, exact))
        .expect("the exact byte ceiling must be admitted");
    let error =
        CommandGraphView::try_from_build_graph_with_limits(&graph, limits(usize::MAX, exact - 1))
            .expect_err("one modelled byte past the ceiling must be refused");
    assert!(
        matches!(
            &error,
            GraphViewError::ProjectionTooLarge {
                required,
                limit,
                ..
            } if *required == exact && *limit == exact - 1
        ),
        "the refusal must name the required and admitted byte counts: {error}"
    );
}

#[test]
fn byte_budget_admits_zero_and_the_production_ceiling_and_refuses_one_byte_above() {
    // Zero measured bytes: admitted under the production byte ceiling.
    let zero = ProjectionSize::default();
    assert!(
        zero.check(ProjectionLimits {
            edges: usize::MAX,
            references: usize::MAX,
            bytes: DEFAULT_MAX_PROJECTED_BYTES,
        })
        .is_ok(),
        "zero modelled bytes must be admitted"
    );

    // Exactly the production byte ceiling: admitted, because the ceiling is
    // inclusive.
    let mut exact = ProjectionSize::default();
    exact.charge_product(DEFAULT_MAX_PROJECTED_BYTES, 1);
    assert!(
        exact
            .check(ProjectionLimits {
                edges: usize::MAX,
                references: usize::MAX,
                bytes: DEFAULT_MAX_PROJECTED_BYTES,
            })
            .is_ok(),
        "a measurement equal to the production byte ceiling must be admitted"
    );

    // One byte above the production byte ceiling: refused with the measured
    // value and the ceiling named.
    let mut above = ProjectionSize::default();
    above.charge_product(DEFAULT_MAX_PROJECTED_BYTES, 1);
    above.charge_product(1, 1);
    let error = above
        .check(ProjectionLimits {
            edges: usize::MAX,
            references: usize::MAX,
            bytes: DEFAULT_MAX_PROJECTED_BYTES,
        })
        .expect_err("one byte above the production byte ceiling must be refused");
    assert!(
        matches!(
            &error,
            GraphViewError::ProjectionTooLarge {
                required,
                limit,
                ..
            } if *required == DEFAULT_MAX_PROJECTED_BYTES + 1
                && *limit == DEFAULT_MAX_PROJECTED_BYTES
        ),
        "the refusal must name the required and admitted byte counts: {error}"
    );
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
    let view = CommandGraphView::try_from_build_graph(&graph)?;
    ensure!(
        view.edges.len() == 2,
        "the projection still deduplicates identical edges: {}",
        view.edges.len()
    );
    Ok(())
}

#[test]
fn target_metadata_is_shared_across_one_actions_outputs() {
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
    let view = CommandGraphView::try_from_build_graph(&graph)
        .expect("the fixture graph must fit the projection ceilings");
    let first = view
        .nodes
        .iter()
        .find(|node| node.path.as_str() == "out/a")
        .and_then(|node| node.description)
        .expect("the first output must carry the action description");
    let second = view
        .nodes
        .iter()
        .find(|node| node.path.as_str() == "out/b")
        .and_then(|node| node.description)
        .expect("the second output must carry the action description");
    assert!(
        std::ptr::eq(first, second),
        "outputs of one edge must share the same borrowed description"
    );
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
            Err(GraphViewError::ProjectionTooLarge {
                required: usize::MAX,
                ..
            })
        ),
        "a saturated estimate must be refused by the production byte ceiling"
    );
}

#[test]
fn owned_projection_counts_each_copy_of_output_metadata() {
    let mut graph = cross_product_graph(1024, 0);
    let description = "a".repeat(32 * 1024);
    graph
        .actions
        .insert("a".into(), make_action(Some(&description)));
    let borrowed = CommandGraphView::try_from_build_graph(&graph)
        .expect("the command shares this description across all outputs");
    assert_eq!(
        borrowed.nodes.len(),
        1024,
        "every output must be registered"
    );
    assert!(
        matches!(
            crate::graph_view::GraphView::try_from_build_graph(&graph),
            Err(GraphViewError::ProjectionTooLarge { .. })
        ),
        "the owned view must account for a copy per output"
    );
}

#[test]
fn admitted_owned_projection_matches_the_unchecked_view() {
    use crate::graph_view::GraphView;
    let graph = cross_product_graph(4, 3);
    let admitted = GraphView::try_from_build_graph(&graph).expect("small graph must fit");
    assert_eq!(
        admitted,
        GraphView::from_build_graph(&graph),
        "preserve the owned projection"
    );
}
