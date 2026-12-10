//! Tests for the lint telemetry adapter.
//!
//! The rule reports an outcome; these tests pin the adapter's translation of
//! that outcome into the structured warning and the bounded counter, including
//! the closed label vocabulary.

use metrics_util::MetricKind;
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use tracing_subscriber::filter::LevelFilter;

use crate::lint::rule::{RuleReport, ScanOutcome};
use crate::test_tracing_capture::with_test_subscriber;

/// An incomplete scan emits one warning and one bounded counter sample.
#[test]
fn an_incomplete_scan_emits_one_warning_and_counter() {
    let outcome = ScanOutcome {
        limit: 32,
        charged_bytes: 30,
        targets_visited: 2,
        incomplete: true,
    };
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let events = metrics::with_local_recorder(&recorder, || {
        with_test_subscriber(LevelFilter::WARN, |captured| {
            super::emit(Some(RuleReport::ScanIncomplete(outcome)));
            captured.snapshot()
        })
    });
    assert!(
        events.iter().any(|event| {
            event.contains("recipe analysis stopped at the lint scan budget")
                && event.contains("operation=\"undeclared_target_input.scan_budget\"")
                && event.contains("limit=32")
                && event.contains("charged_bytes=30")
                && event.contains("targets_visited=2")
        }),
        "expected a structured budget warning, got {events:?}"
    );
    let counted: u64 = snapshotter
        .snapshot()
        .into_vec()
        .into_iter()
        .filter_map(|(key, _unit, _description, value)| {
            if key.kind() != MetricKind::Counter
                || key.key().name() != super::INCOMPLETE_SCAN_COUNTER
            {
                return None;
            }
            let DebugValue::Counter(count) = value else {
                return None;
            };
            Some(count)
        })
        .sum();
    assert_eq!(
        counted, 1,
        "the incomplete-scan counter should increment once"
    );
}

/// A reportless run emits nothing.
#[test]
fn no_report_emits_nothing() {
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    metrics::with_local_recorder(&recorder, || super::emit(None));
    assert!(
        snapshotter.snapshot().into_vec().is_empty(),
        "the adapter should emit nothing without a report"
    );
}
