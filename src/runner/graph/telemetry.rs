//! Bounded telemetry for graph projection and publication outcomes.
//!
//! The `graph` command can refuse a graph at the projection ceilings or refuse
//! an artefact at its byte ceiling. Operators need to see how often each
//! refusal happens without any manifest text, path, or description leaving the
//! process. Every label below is a fixed vocabulary term; the only numeric
//! fields are bounded counts and limits.

use std::sync::Once;

use metrics::{counter, describe_counter};

/// Metric counting successful `graph` publications by fixed outcome and format.
pub const GRAPH_RENDERS_TOTAL: &str = "netsuke_runner_graph_renders_total";

/// Metric counting graph refusals by fixed reason.
pub const GRAPH_REFUSALS_TOTAL: &str = "netsuke_runner_graph_refusals_total";

/// Register the graph metric descriptions once per process.
fn describe_metrics() {
    static DESCRIBE: Once = Once::new();
    DESCRIBE.call_once(|| {
        describe_counter!(
            GRAPH_RENDERS_TOTAL,
            "Counts successful `netsuke graph` publications by fixed outcome and format."
        );
        describe_counter!(
            GRAPH_REFUSALS_TOTAL,
            "Counts `netsuke graph` refusals by fixed reason and surface."
        );
    });
}

/// Record one completed render with its fixed outcome and format labels.
pub fn record_render(outcome: &'static str, format: &'static str) {
    describe_metrics();
    counter!(GRAPH_RENDERS_TOTAL, "outcome" => outcome, "format" => format).increment(1);
}

/// Record one refusal with its fixed reason and surface labels.
pub fn record_refusal(reason: &'static str, surface: &'static str) {
    describe_metrics();
    counter!(GRAPH_REFUSALS_TOTAL, "reason" => reason, "surface" => surface).increment(1);
}

#[cfg(test)]
mod tests {
    //! Unit tests for the graph telemetry helpers.

    use metrics_util::debugging::{DebugValue, DebuggingRecorder};

    use super::{record_refusal, record_render};

    #[test]
    fn render_and_refusal_helpers_emit_fixed_vocabulary_counters() {
        let recorder = DebuggingRecorder::new();
        let snapshotter = recorder.snapshotter();
        let counters = metrics::with_local_recorder(&recorder, || {
            record_render("success", "dot");
            record_render("success", "dot");
            record_refusal("projection_edge_budget", "dot_html");
            snapshotter.snapshot().into_vec()
        });
        let mut lines: Vec<String> = counters
            .iter()
            .map(|(metric, _, _, value)| {
                let labels: Vec<(&str, &str)> = metric
                    .key()
                    .labels()
                    .map(|label| (label.key(), label.value()))
                    .collect();
                format!("{} {labels:?} {value:?}", metric.key().name())
            })
            .collect();
        lines.sort();
        let renders = lines
            .iter()
            .find(|line| line.contains("netsuke_runner_graph_renders_total"))
            .expect("the render counter must be recorded")
            .clone();
        assert!(
            matches!(
                counters
                    .iter()
                    .find(|(metric, _, _, _)| metric.key().name()
                        == "netsuke_runner_graph_renders_total"),
                Some((_, _, _, DebugValue::Counter(2)))
            ),
            "two successful DOT renders must be counted: {renders}"
        );
        assert!(
            matches!(
                counters.iter().find(|(metric, _, _, _)| metric.key().name()
                    == "netsuke_runner_graph_refusals_total"),
                Some((_, _, _, DebugValue::Counter(1)))
            ),
            "one edge-budget refusal must be counted: {lines:?}"
        );
    }
}
