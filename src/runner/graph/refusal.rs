//! Refusal classification, diagnostics, and counters for the `graph` command.
//!
//! Every projection or publication refusal maps to one fixed reason and
//! surface, then emits one bounded warning and one counter. Keeping that
//! mapping here leaves rendering pure, and calling the `record_*` functions
//! directly from a command-side match arm keeps each side effect visible at
//! the refusal site.

use tracing::warn;

use crate::graph_view::GraphViewError;
use crate::graph_view::render::ArtifactBudgetError;

use super::telemetry;

/// Fixed surface label for a projection refusal.
const PROJECTION_SURFACE: &str = "projection";

/// Fixed surface label for a DOT or HTML artefact refusal.
pub(super) const DOT_HTML_SURFACE: &str = "dot_html";

/// Fixed surface label for a JSON result envelope refusal.
pub(super) const JSON_RESULT_SURFACE: &str = "json_result";

/// Return the fixed refusal reason for a projection ceiling.
pub(super) const fn projection_reason(error: &GraphViewError) -> &'static str {
    match error {
        GraphViewError::TooManyEdges { .. } => "projection_edge_budget",
        GraphViewError::ReferenceOverflow { .. } => "projection_reference_budget",
        GraphViewError::ProjectionTooLarge { .. } => "projection_byte_budget",
    }
}

/// Return the fixed refusal reason for a publication ceiling.
pub(super) const fn artefact_reason(error: &ArtifactBudgetError) -> &'static str {
    match error {
        ArtifactBudgetError::Exceeded { .. } => "artefact_byte_budget",
        ArtifactBudgetError::NotUtf8 { .. } => "artefact_encoding",
    }
}

/// Record and log one projection refusal at the command boundary.
pub(super) fn record_projection_refusal(error: &GraphViewError) {
    telemetry::record_refusal(projection_reason(error), PROJECTION_SURFACE);
    log_projection_refusal(error);
}

/// Record and log one artefact refusal for its publication surface.
pub(super) fn record_artefact_refusal(error: &ArtifactBudgetError, surface: &'static str) {
    telemetry::record_refusal(artefact_reason(error), surface);
    log_artefact_refusal(error, surface);
}

/// Emit one bounded diagnostic when a projection budget refuses a graph.
pub(super) fn log_projection_refusal(error: &GraphViewError) {
    match error {
        GraphViewError::TooManyEdges {
            required, limit, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "projection_edge_budget",
            required = *required,
            limit = *limit,
            "Graph projection exceeded its edge budget"
        ),
        GraphViewError::ReferenceOverflow {
            required, limit, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "projection_reference_budget",
            required = *required,
            limit = *limit,
            "Graph projection exceeded its reference budget"
        ),
        GraphViewError::ProjectionTooLarge {
            required, limit, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "projection_byte_budget",
            required = *required,
            limit = *limit,
            "Graph projection exceeded its byte budget"
        ),
    }
}

/// Emit one bounded diagnostic when a publication ceiling refuses an artefact.
pub(super) fn log_artefact_refusal(error: &ArtifactBudgetError, surface: &'static str) {
    match error {
        ArtifactBudgetError::Exceeded {
            limit, required, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "artefact_budget",
            surface,
            limit = *limit,
            required_at_least = *required,
            "Graph artefact exceeded its byte budget"
        ),
        ArtifactBudgetError::NotUtf8 { .. } => warn!(
            target: "netsuke::graph",
            reason = "artefact_encoding",
            surface,
            "Graph artefact was not valid UTF-8"
        ),
    }
}
