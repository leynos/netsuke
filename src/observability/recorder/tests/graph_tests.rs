//! Verify the bounded `netsuke graph` render and refusal counter series.

use super::ConfigMetricsRecorder;
use metrics::counter;
use metrics_util::{MetricKind, debugging::DebugValue};

/// Retain the bounded graph render and refusal series and reject unbounded ones.
#[test]
fn recorder_retains_bounded_graph_counters() {
    let recorder = ConfigMetricsRecorder::new();
    let snapshotter = recorder.snapshotter();

    metrics::with_local_recorder(&recorder, || {
        counter!("netsuke_runner_graph_renders_total", "outcome" => "success", "format" => "dot")
            .increment(1);
        counter!(
            "netsuke_runner_graph_refusals_total",
            "reason" => "projection_edge_budget",
            "surface" => "projection"
        )
        .increment(2);
        // Rejected: unbounded label value and a foreign label set.
        counter!("netsuke_runner_graph_renders_total", "outcome" => "error", "format" => "dot")
            .increment(1);
        counter!("netsuke_runner_graph_renders_total", "outcome" => "success").increment(1);
        counter!(
            "netsuke_runner_graph_refusals_total",
            "reason" => "arbitrary",
            "surface" => "projection"
        )
        .increment(1);
    });

    let snapshot = snapshotter.snapshot().into_vec();
    let renders = snapshot.iter().filter(|entry| {
        entry.0.kind() == MetricKind::Counter
            && entry.0.key().name() == "netsuke_runner_graph_renders_total"
    });
    assert_eq!(
        renders.count(),
        1,
        "only the admitted render series may be retained: {snapshot:?}"
    );
    assert!(
        snapshot.iter().any(|entry| {
            entry.0.key().name() == "netsuke_runner_graph_renders_total"
                && matches!(entry.3, DebugValue::Counter(1))
        }),
        "the admitted DOT success render must be counted once: {snapshot:?}"
    );
    assert!(
        snapshot.iter().any(|entry| {
            entry.0.key().name() == "netsuke_runner_graph_refusals_total"
                && matches!(entry.3, DebugValue::Counter(2))
        }),
        "the admitted projection refusal must be counted twice: {snapshot:?}"
    );
}
