//! Verify the bounded lint scan-budget counter registration.

use super::*;
use netsuke::lint::rules::graph::telemetry::INCOMPLETE_SCAN_COUNTER;

/// Retain only the exact bounded label pair for the lint scan counter.
#[test]
fn recorder_retains_the_bounded_lint_scan_series() {
    let recorder = ConfigMetricsRecorder::new();
    let snapshotter = recorder.snapshotter();

    metrics::with_local_recorder(&recorder, || {
        counter!(
            INCOMPLETE_SCAN_COUNTER,
            "rule" => "undeclared_target_input",
            "outcome" => "budget_exhausted"
        )
        .increment(1);
        counter!(
            INCOMPLETE_SCAN_COUNTER,
            "rule" => "unbounded",
            "outcome" => "budget_exhausted"
        )
        .increment(1);
        counter!(
            INCOMPLETE_SCAN_COUNTER,
            "rule" => "undeclared_target_input",
            "outcome" => "unbounded"
        )
        .increment(1);
    });

    let snapshot = snapshotter.snapshot().into_vec();
    assert_eq!(
        snapshot.len(),
        1,
        "only the bounded lint scan series is retained: {snapshot:?}"
    );
    let entry = snapshot
        .first()
        .expect("the bounded series should be retained");
    assert!(
        entry.0.kind() == MetricKind::Counter,
        "the retained series should be a counter: {entry:?}"
    );
    assert!(
        entry.0.key().name() == INCOMPLETE_SCAN_COUNTER,
        "the retained series should carry the lint counter name: {entry:?}"
    );
    let labels = entry.0.key().labels().collect::<Vec<_>>();
    assert_eq!(
        labels.len(),
        2,
        "the series should carry the rule and outcome labels: {snapshot:?}"
    );
    let rule = labels.iter().find(|label| label.key() == "rule");
    let outcome = labels.iter().find(|label| label.key() == "outcome");
    assert!(
        rule.is_some_and(|label| label.value() == "undeclared_target_input"),
        "the rule label should name the lint, got {snapshot:?}"
    );
    assert!(
        outcome.is_some_and(|label| label.value() == "budget_exhausted"),
        "the outcome label should name the budget, got {snapshot:?}"
    );
    assert!(
        matches!(entry.3, DebugValue::Counter(1)),
        "the sample should count one incomplete scan: {entry:?}"
    );
}
