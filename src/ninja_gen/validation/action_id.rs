//! Validate Ninja action identifiers before any output is written.
//!
//! Ninja parses a rule name with its `ReadIdent` grammar and defines no escape
//! syntax inside one, so a caller-supplied identifier containing a statement
//! delimiter would change the generated plan instead of naming a rule. This
//! module owns the graph-wide check applied by both generation entry points.

use super::super::NinjaGenError;
use super::super::order::{ordered_actions, ordered_edges};
use crate::ir::BuildGraph;
use crate::localization::{self, keys};

/// Reject every action identifier before the generator writes any output.
///
/// Ninja parses a rule name with its `ReadIdent` grammar, so an identifier
/// outside `[a-zA-Z0-9_.-]+` would terminate the name and let the remaining
/// characters become Ninja statements. Both the declared action keys and the
/// edge references are checked because either can reach the plan. Actions are
/// visited in emitted rule order and edges in emitted build order, so the
/// first reported failure is deterministic.
///
/// # Errors
///
/// Returns [`NinjaGenError::InvalidActionId`] for an empty identifier or one
/// containing any character outside Ninja's rule-name grammar.
pub(crate) fn validate_action_ids(graph: &BuildGraph) -> Result<(), NinjaGenError> {
    for (id, _) in ordered_actions(
        graph
            .actions
            .iter()
            .map(|(id, action)| (id.as_str(), action)),
    ) {
        validate_action_id(id)?;
    }
    for edge in ordered_edges(graph.edges()) {
        validate_action_id(&edge.action_id)?;
    }
    Ok(())
}

/// Reject one action identifier that Ninja cannot parse as a rule name.
///
/// # Errors
///
/// Returns [`NinjaGenError::InvalidActionId`] when `id` is empty or contains a
/// character outside ASCII letters, digits, `_`, `.` and `-`.
fn validate_action_id(id: &str) -> Result<(), NinjaGenError> {
    if is_ninja_rule_identifier(id) {
        return Ok(());
    }
    Err(invalid_action_id(id))
}

/// Return whether `id` matches Ninja's `ReadIdent` rule-name grammar.
///
/// Byte-wise membership is deliberate: every non-ASCII byte is rejected, so a
/// multi-byte character cannot contribute an accepted trailing byte.
fn is_ninja_rule_identifier(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

/// Build the localized rejection for one invalid action identifier.
///
/// The identifier is rendered with `escape_debug` so a control character in a
/// hostile identifier appears as its escape spelling instead of breaking the
/// diagnostic across lines or into the terminal.
fn invalid_action_id(id: &str) -> NinjaGenError {
    let escaped_id: String = id.chars().flat_map(char::escape_debug).collect();
    NinjaGenError::InvalidActionId {
        id: id.to_owned(),
        message: localization::message(keys::NINJA_GEN_INVALID_ACTION_ID)
            .with_arg("id", &escaped_id),
    }
}
