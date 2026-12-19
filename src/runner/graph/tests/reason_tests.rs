//! Fixed refusal labels and the bounded diagnostics that carry them.

use crate::test_tracing_capture::with_test_subscriber;
use anyhow::{Context, Result, ensure};
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use rstest::rstest;
use tracing_subscriber::filter::LevelFilter;

use super::super::refusal::{log_projection_refusal, projection_reason, record_projection_refusal};
use super::super::{ArtefactRequest, render_artefact, render_json_result};
use super::empty_view;
use crate::graph_view::GraphViewError;
use crate::localization::{self, keys};

/// One projection refusal case: its name, error, and exact label.
type Case = (&'static str, GraphViewError, &'static str);

/// Build each projection refusal variant with a two-unit requirement, one-unit
/// ceiling, and its localized diagnostic.
fn cases() -> [Case; 3] {
    let message = |key: &'static str| {
        localization::message(key)
            .with_arg("required", 2)
            .with_arg("limit", 1)
    };
    [
        (
            "edge",
            GraphViewError::TooManyEdges {
                message: message(keys::GRAPH_PROJECTION_EDGE_BUDGET_EXCEEDED),
                required: 2,
                limit: 1,
            },
            "projection_edge_budget",
        ),
        (
            "reference",
            GraphViewError::ReferenceOverflow {
                message: message(keys::GRAPH_PROJECTION_REFERENCE_BUDGET_EXCEEDED),
                required: 2,
                limit: 1,
            },
            "projection_reference_budget",
        ),
        (
            "byte",
            GraphViewError::ProjectionTooLarge {
                message: message(keys::GRAPH_PROJECTION_BYTE_BUDGET_EXCEEDED),
                required: 2,
                limit: 1,
            },
            "projection_byte_budget",
        ),
    ]
}

/// Every projection refusal variant maps to its exact fixed label.
#[test]
fn projection_reason_maps_each_variant_to_its_label() {
    for (case, error, expected) in cases() {
        assert_eq!(
            projection_reason(&error),
            expected,
            "the {case} projection refusal must map to its fixed label"
        );
    }
}

/// Each projection refusal diagnostic names the same fixed reason as the label.
#[test]
fn log_projection_refusal_names_the_fixed_reason_and_sizes() -> Result<()> {
    for (case, error, expected) in cases() {
        let events = with_test_subscriber(LevelFilter::WARN, |captured| {
            log_projection_refusal(&error);
            captured.snapshot()
        });
        ensure!(
            events.len() == 1,
            "one {case} refusal must emit one warning: {events:?}"
        );
        let event = events
            .first()
            .context("the captured projection warning must exist")?;
        ensure!(
            event.contains(&format!("reason={expected:?}")),
            "the {case} warning must carry reason={expected:?}: {events:?}"
        );
        ensure!(
            event.contains("required=2") && event.contains("limit=1"),
            "the {case} warning must state the size and ceiling: {events:?}"
        );
    }
    Ok(())
}

/// Recording a projection refusal emits its exact labels and no render counter.
#[rstest]
#[case::edge("edge", "projection_edge_budget")]
#[case::reference("reference", "projection_reference_budget")]
#[case::byte("byte", "projection_byte_budget")]
fn record_projection_refusal_records_one_counter(
    #[case] case: &str,
    #[case] expected: &str,
) -> Result<()> {
    let (_, error, _) = cases()
        .into_iter()
        .find(|(name, _, _)| *name == case)
        .expect("the case table must contain every projection variant");
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    metrics::with_local_recorder(&recorder, || record_projection_refusal(&error));
    let snapshot = snapshotter.snapshot().into_vec();
    let expected_labels = [("reason", expected), ("surface", "projection")];
    let matches = snapshot.iter().any(|(metric, _, _, value)| {
        let mut labels: Vec<(&str, &str)> = metric
            .key()
            .labels()
            .map(|label| (label.key(), label.value()))
            .collect();
        labels.sort_unstable();
        let mut wanted = expected_labels;
        wanted.sort_unstable();
        metric.key().name() == "netsuke_runner_graph_refusals_total"
            && labels == wanted
            && matches!(value, DebugValue::Counter(count) if *count == 1)
    });
    ensure!(
        matches,
        "the {case} refusal must record one counter with {expected_labels:?}: {snapshot:?}"
    );
    ensure!(
        snapshot
            .iter()
            .all(|(metric, _, _, _)| metric.key().name() != "netsuke_runner_graph_renders_total"),
        "a {case} refusal must record no success render counter: {snapshot:?}"
    );
    Ok(())
}

/// Rendering helpers are pure: only the command boundary records graph metrics.
#[test]
fn render_helpers_record_no_graph_metrics() -> Result<()> {
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let (artefact, json) = metrics::with_local_recorder(&recorder, || {
        let artefact = render_artefact(ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 8,
        });
        let json = render_json_result(Some("graph"), 8);
        (artefact, json)
    });
    ensure!(
        artefact.is_err() && json.is_err(),
        "eight-byte ceilings must refuse both rendering steps"
    );
    let snapshot = snapshotter.snapshot().into_vec();
    ensure!(
        snapshot
            .iter()
            .all(|(metric, _, _, _)| !metric.key().name().starts_with("netsuke_runner_graph_")),
        "pure rendering helpers must record no graph metrics: {snapshot:?}"
    );
    Ok(())
}
