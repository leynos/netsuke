//! Fixed production ceilings and default limit wiring for graph projection.
//!
//! These tests pin the documented numeric values independently of the
//! symbolic constants used by the boundary tests, so a changed constant fails
//! even when every boundary still matches itself.

use crate::graph_view::CommandGraphView;
use crate::graph_view::budget::{
    DEFAULT_MAX_JSON_RESULT_BYTES, DEFAULT_MAX_PROJECTED_BYTES, DEFAULT_MAX_PROJECTED_EDGES,
    DEFAULT_MAX_PROJECTION_REFERENCES, DEFAULT_MAX_RENDERED_BYTES, GraphViewError,
    ProjectionLimits,
};
use crate::ir::BuildGraph;

use super::support::p;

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

/// The default limits refuse a reference overflow before any edge ceiling.
#[test]
fn production_defaults_refuse_a_reference_overflow() {
    let mut graph = BuildGraph::default();
    graph.default_targets = (0..=DEFAULT_MAX_PROJECTION_REFERENCES)
        .map(|index| p(&format!("target/{index:06}")))
        .collect();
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
