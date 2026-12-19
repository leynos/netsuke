//! Verify the bounded `netsuke graph` render and refusal counter series.
//!
//! These tests drive the production [`ConfigMetricsRecorder`] through the
//! command's own emission helpers, so they prove the recorder retains what the
//! graph command actually emits rather than what a test emitter happens to
//! send.

use super::ConfigMetricsRecorder;
use metrics_util::{MetricKind, debugging::DebugValue};
use netsuke::runner::{record_graph_refusal, record_graph_render};

/// One retained series: metric name, sorted label pairs, and counter value.
type RetainedSeries = (String, Vec<(String, String)>, u64);

/// Return every series the command emits, sorted as `retained` is.
fn expected_series() -> [RetainedSeries; 5] {
    [
        (
            "netsuke_runner_graph_refusals_total".to_owned(),
            vec![
                ("reason".to_owned(), "artefact_byte_budget".to_owned()),
                ("surface".to_owned(), "dot_html".to_owned()),
            ],
            1,
        ),
        (
            "netsuke_runner_graph_refusals_total".to_owned(),
            vec![
                ("reason".to_owned(), "artefact_encoding".to_owned()),
                ("surface".to_owned(), "json_result".to_owned()),
            ],
            1,
        ),
        (
            "netsuke_runner_graph_refusals_total".to_owned(),
            vec![
                ("reason".to_owned(), "projection_edge_budget".to_owned()),
                ("surface".to_owned(), "projection".to_owned()),
            ],
            1,
        ),
        (
            "netsuke_runner_graph_renders_total".to_owned(),
            vec![
                ("format".to_owned(), "dot".to_owned()),
                ("outcome".to_owned(), "success".to_owned()),
            ],
            1,
        ),
        (
            "netsuke_runner_graph_renders_total".to_owned(),
            vec![
                ("format".to_owned(), "html".to_owned()),
                ("outcome".to_owned(), "success".to_owned()),
            ],
            1,
        ),
    ]
}

/// Retain every bounded graph render and refusal series exactly.
#[test]
fn recorder_retains_bounded_graph_counters() {
    let recorder = ConfigMetricsRecorder::new();
    let snapshotter = recorder.snapshotter();

    metrics::with_local_recorder(&recorder, || {
        record_graph_render("success", "dot");
        record_graph_render("success", "html");
        record_graph_refusal("projection_edge_budget", "projection");
        record_graph_refusal("artefact_byte_budget", "dot_html");
        record_graph_refusal("artefact_encoding", "json_result");
    });

    let mut retained: Vec<RetainedSeries> = snapshotter
        .snapshot()
        .into_vec()
        .into_iter()
        .filter_map(|(metric, _, _, value)| match value {
            DebugValue::Counter(count) => {
                let mut labels: Vec<(String, String)> = metric
                    .key()
                    .labels()
                    .map(|label| (label.key().to_owned(), label.value().to_owned()))
                    .collect();
                labels.sort();
                Some((metric.key().name().to_owned(), labels, count))
            }
            _ => None,
        })
        .collect();
    retained.sort();

    let expected = expected_series();
    assert_eq!(
        retained, expected,
        "the production recorder must retain exactly the emitted series"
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
