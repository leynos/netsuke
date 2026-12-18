//! Admit the bounded `netsuke graph` render and refusal metric series.
//!
//! A successful publication emits one render counter, and a projection or
//! artefact refusal emits one refusal counter in place of a render counter.
//! Earlier failures, such as a manifest that fails to load, emit neither
//! series. Both vocabularies are fixed strings, so the recorder admits them by
//! exact label set and refuses anything else.

use super::labels::exact_labels;
use metrics::Key;
use metrics_util::MetricKind;
use netsuke::runner::{GRAPH_REFUSALS_TOTAL, GRAPH_RENDERS_TOTAL};

/// Bound render outcomes to the command's completed outcomes.
const RENDER_OUTCOMES: &[&str] = &["success"];
/// Bound render formats to the two artefacts the renderer writes.
const RENDER_FORMATS: &[&str] = &["dot", "html"];
/// Bound refusal reasons to the projection and publication ceilings.
const REFUSAL_REASONS: &[&str] = &[
    "projection_edge_budget",
    "projection_reference_budget",
    "projection_byte_budget",
    "artefact_byte_budget",
    "artefact_encoding",
];
/// Bound refusal surfaces to the three publication paths.
const REFUSAL_SURFACES: &[&str] = &["projection", "dot_html", "json_result"];

/// Report whether `name` is one of the graph command's metrics.
pub(super) fn is_graph_metric(name: &str) -> bool {
    matches!(name, GRAPH_RENDERS_TOTAL | GRAPH_REFUSALS_TOTAL)
}

/// Admit only the metric kind and exact finite labels emitted by the command.
pub(super) fn accepts_registration(key: &Key, kind: MetricKind) -> bool {
    match (key.name(), kind) {
        (GRAPH_RENDERS_TOTAL, MetricKind::Counter) => exact_labels(
            key,
            &[("outcome", RENDER_OUTCOMES), ("format", RENDER_FORMATS)],
        ),
        (GRAPH_REFUSALS_TOTAL, MetricKind::Counter) => exact_labels(
            key,
            &[("reason", REFUSAL_REASONS), ("surface", REFUSAL_SURFACES)],
        ),
        _ => false,
    }
}
