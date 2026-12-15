//! Verify the bounded `netsuke graph` render and refusal counter series.
//!
//! These tests drive the production [`ConfigMetricsRecorder`] through the
//! command's own emission helpers, so they prove the recorder retains what the
//! graph command actually emits rather than what a test emitter happens to
//! send.

use super::ConfigMetricsRecorder;
use metrics_util::{MetricKind, debugging::DebugValue};
use netsuke::runner::{record_graph_refusal, record_graph_render};

/// Retain the bounded graph render and refusal series, and reject invalid ones.
#[test]
fn recorder_retains_bounded_graph_counters() {
    let recorder = ConfigMetricsRecorder::new();
    let snapshotter = recorder.snapshotter();

    metrics::with_local_recorder(&recorder, || {
        record_graph_render("success", "dot");
        record_graph_render("success", "html");
        record_graph_refusal("projection_edge_budget", "projection");
        record_graph_refusal("artefact_byte_budget", "dot_html");
    });

    let snapshot = snapshotter.snapshot().into_vec();
    assert!(
        snapshot.iter().any(|entry| {
            entry.0.kind() == MetricKind::Counter
                && entry.0.key().name() == "netsuke_runner_graph_renders_total"
                && matches!(entry.3, DebugValue::Counter(1))
        }),
        "the graph render emissions must reach the production recorder: {snapshot:?}"
    );
    assert!(
        snapshot.iter().any(|entry| {
            entry.0.kind() == MetricKind::Counter
                && entry.0.key().name() == "netsuke_runner_graph_refusals_total"
                && matches!(entry.3, DebugValue::Counter(1))
        }),
        "the graph refusal emissions must reach the production recorder: {snapshot:?}"
    );
}

/// Reject a refusal series whose labels are outside the bounded vocabulary.
#[test]
fn recorder_drops_unbounded_graph_refusal_series() {
    let recorder = ConfigMetricsRecorder::new();
    let snapshotter = recorder.snapshotter();

    metrics::with_local_recorder(&recorder, || {
        metrics::counter!(
            "netsuke_runner_graph_refusals_total",
            "reason" => "arbitrary",
            "surface" => "projection"
        )
        .increment(1);
        metrics::counter!(
            "netsuke_runner_graph_refusals_total",
            "reason" => "projection_edge_budget"
        )
        .increment(1);
        metrics::counter!(
            "netsuke_runner_graph_renders_total",
            "outcome" => "success",
            "format" => "svg"
        )
        .increment(1);
    });

    let snapshot = snapshotter.snapshot().into_vec();
    assert!(
        snapshot
            .iter()
            .all(|entry| entry.0.key().name() != "netsuke_runner_graph_refusals_total"),
        "unbounded refusal labels must be refused: {snapshot:?}"
    );
    assert!(
        !snapshot.iter().any(|entry| {
            entry.0.key().name() == "netsuke_runner_graph_renders_total"
                && matches!(entry.3, DebugValue::Counter(_))
        }),
        "an unknown render format must be refused: {snapshot:?}"
    );
}

/// Reject a graph metric registered under an incorrect metric kind.
#[test]
fn recorder_rejects_wrong_graph_metric_kind() {
    let recorder = ConfigMetricsRecorder::new();
    let snapshotter = recorder.snapshotter();

    metrics::with_local_recorder(&recorder, || {
        metrics::histogram!(
            "netsuke_runner_graph_renders_total",
            "outcome" => "success",
            "format" => "dot"
        )
        .record(1.0);
    });

    let snapshot = snapshotter.snapshot().into_vec();
    assert!(
        !snapshot.iter().any(|entry| {
            entry.0.key().name() == "netsuke_runner_graph_renders_total"
                && entry.0.kind() == MetricKind::Histogram
        }),
        "a histogram under a counter name must be refused: {snapshot:?}"
    );
}
