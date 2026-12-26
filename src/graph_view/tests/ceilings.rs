//! Fixed production ceilings and default limit wiring for graph projection.
//!
//! These tests pin the documented numeric values independently of the
//! symbolic constants used by the boundary tests, so a changed constant fails
//! even when every boundary still matches itself.

use crate::graph_view::budget::{
    DEFAULT_MAX_JSON_RESULT_BYTES, DEFAULT_MAX_PROJECTED_BYTES, DEFAULT_MAX_PROJECTED_EDGES,
    DEFAULT_MAX_PROJECTION_REFERENCES, DEFAULT_MAX_RENDERED_BYTES, GraphViewError,
    ProjectionLimits,
};
use rstest::rstest;

use crate::graph_view::{CommandGraphView, GraphView};
use crate::ir::BuildGraph;

use super::support::{EdgeFixture, add_edge, make_action, p, refusal};

/// The publication ceilings keep their documented fixed byte values.
#[test]
fn publication_byte_ceilings_have_their_fixed_values() {
    assert_eq!(
        DEFAULT_MAX_RENDERED_BYTES,
        16 * 1024 * 1024,
        "the rendered artefact ceiling must stay at 16 MiB"
    );
    assert_eq!(
        DEFAULT_MAX_JSON_RESULT_BYTES,
        32 * 1024 * 1024,
        "the JSON result envelope ceiling must stay at 32 MiB"
    );
}

/// The projection ceilings keep their documented fixed values and wiring.
#[test]
fn projection_ceilings_and_default_limits_have_their_fixed_values() {
    assert_eq!(
        DEFAULT_MAX_PROJECTED_EDGES, 100_000,
        "the projected edge ceiling must stay at 100,000 edges"
    );
    assert_eq!(
        DEFAULT_MAX_PROJECTION_REFERENCES, 200_000,
        "the projection reference ceiling must stay at 200,000 references"
    );
    assert_eq!(
        DEFAULT_MAX_PROJECTED_BYTES,
        32 * 1024 * 1024,
        "the modelled projection byte ceiling must stay at 32 MiB"
    );
    assert_eq!(
        ProjectionLimits::default(),
        ProjectionLimits {
            edges: 100_000,
            references: 200_000,
            bytes: 32 * 1024 * 1024,
        },
        "default limits must wire the three production ceilings together"
    );
}

/// Build a graph with one reference more than the default ceiling, and no edges.
fn graph_past_the_reference_ceiling() -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph.default_targets = (0..=DEFAULT_MAX_PROJECTION_REFERENCES)
        .map(|index| p(&format!("target/{index:06}")))
        .collect();
    graph
}

/// Build a graph with one edge more than the default ceiling, and few references.
///
/// Repeated dependencies are charged before they are merged, so eleven outputs
/// and 9,091 copies of one dependency make 100,001 edges.
fn graph_past_the_edge_ceiling() -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph.actions.insert("a".into(), make_action(None));
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "a",
            inputs: &vec!["in"; 9_091],
            explicit_outputs: &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"],
            ..EdgeFixture::default()
        },
    );
    graph
}

/// Check that the checked library constructor applies the default count ceilings.
#[rstest]
#[case::edges(graph_past_the_edge_ceiling(), ("edges", 100_001, 100_000))]
#[case::references(graph_past_the_reference_ceiling(), ("references", 200_001, 200_000))]
fn library_defaults_refuse_one_past_each_count_ceiling(
    #[case] graph: BuildGraph,
    #[case] expected: (&str, usize, usize),
) {
    let error = GraphView::try_from_build_graph(&graph)
        .expect_err("one past a default ceiling must be refused");
    assert_eq!(
        refusal(&error),
        expected,
        "the default limits must refuse the overflow: {error}"
    );
}

/// Check that the default limits refuse a reference overflow before any edge ceiling.
#[test]
fn production_defaults_refuse_a_reference_overflow() {
    let graph = graph_past_the_reference_ceiling();
    let error = CommandGraphView::try_from_build_graph(&graph)
        .expect_err("one reference past the default ceiling must be refused");
    assert!(
        matches!(
            &error,
            GraphViewError::ReferenceOverflow {
                required,
                limit,
                ..
            } if *required == DEFAULT_MAX_PROJECTION_REFERENCES + 1
                && *limit == DEFAULT_MAX_PROJECTION_REFERENCES
        ),
        "the default limits must refuse the reference overflow: {error}"
    );
}
