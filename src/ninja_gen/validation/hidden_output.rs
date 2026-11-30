//! Refuse an opted-in action on an edge that has no hidden output.
//!
//! `Action` is shared by every edge that names it, while `phony` and the output
//! shape are edge-local. A graph that asks for the hidden-output reference on an
//! ineligible edge would otherwise generate an alias with no recipe, or a
//! literal recipe with no hidden path, so the rule is checked once for the whole
//! graph before either writer emits any text.

use super::super::NinjaGenError;
use super::super::edge_metadata;
use crate::ir::{BuildEdge, BuildGraph};

/// Reject an opted-in action attached to an edge that has no hidden output.
///
/// An action requesting the hidden-output reference must reach an executable
/// `phony` edge with at least one explicit output: that is the only shape whose
/// recipe runs against a `.netsuke/phony` path. The check is graph-wide and
/// fail-closed, because `Action` is shared while `phony` and the output shape
/// are edge-local, and because the reserved variable must keep one meaning.
///
/// # Errors
///
/// Returns [`NinjaGenError::HiddenOutputUnavailable`] for the first ineligible
/// edge, naming its action and outputs. An edge whose action is missing is
/// skipped: rendering reports that fault with its own error.
pub(in crate::ninja_gen) fn validate_hidden_output_bindings(
    graph: &BuildGraph,
) -> Result<(), NinjaGenError> {
    for edge in graph.edges() {
        if !graph
            .actions
            .get(&edge.action_id)
            .is_some_and(|action| action.names_hidden_output)
        {
            continue;
        }
        if edge_has_hidden_output(graph, edge) {
            continue;
        }
        return Err(NinjaGenError::HiddenOutputUnavailable {
            action_id: edge.action_id.clone(),
            outputs: edge
                .explicit_outputs
                .iter()
                .chain(&edge.implicit_outputs)
                .map(ToString::to_string)
                .collect(),
        });
    }
    Ok(())
}

/// Return whether one edge is lowered to a hidden executable statement.
///
/// The edge must name at least one **explicit** output: the public alias writes
/// `build <explicit> | <implicit>: phony …`, and Ninja rejects an empty first
/// output with `expected path`. An implicit-only edge is therefore not
/// representable, whether or not its action opts in, and its action must also
/// not be a dependency-only marker, which renders as Ninja's built-in `phony`
/// rule with no command to override.
fn edge_has_hidden_output(graph: &BuildGraph, edge: &BuildEdge) -> bool {
    !edge.explicit_outputs.is_empty() && edge_metadata::is_executable_phony(graph, edge)
}
