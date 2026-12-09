//! Fast tests for counters and record derivation.

use super::recognise::Counters;
use super::record::{
    ArtefactCounts, Classification, Evidence, Phase, Record, RecordContext, classify,
};

#[test]
fn a_depthless_admission_wait_is_counted_and_classified() {
    let mut counters = Counters::default();
    counters.observe("[build-limits] foo: waiting for a compile slot");

    assert_eq!(
        counters.admission_wait_events, 1,
        "a depthless wait must still count as an event"
    );
    assert_eq!(
        counters.admission_waits_without_depth, 1,
        "a depthless wait must be counted separately"
    );
    assert_eq!(
        counters.peak_queue_depth, None,
        "a depthless wait must not invent a depth"
    );
    let evidence = Evidence {
        counters,
        artefacts: ArtefactCounts {
            complete: true,
            ..ArtefactCounts::default()
        },
        output_complete: true,
    };
    assert_eq!(
        classify(Phase::Running, None, &evidence),
        Classification::AdmissionStarved,
        "a depthless wait with no completion must still name admission"
    );
}

#[test]
fn the_peak_queue_depth_is_the_maximum() {
    let mut ascending = Counters::default();
    for depth in [3, 216, 40] {
        ascending.observe(&format!(
            "[build-limits] x: waiting for a compile slot ({depth} ahead, 1s)"
        ));
    }
    assert_eq!(
        ascending.peak_queue_depth,
        Some(216),
        "the peak must not be the last depth seen"
    );

    let mut descending = Counters::default();
    for depth in [216, 3] {
        descending.observe(&format!(
            "[build-limits] x: waiting for a compile slot ({depth} ahead, 1s)"
        ));
    }
    assert_eq!(
        descending.peak_queue_depth,
        Some(216),
        "a lower later depth must not replace the peak"
    );
}

#[test]
fn the_record_reports_seconds_since_the_last_artefact() {
    let context = RecordContext {
        pid: 1,
        started_unix_seconds: 0,
        updated_unix_seconds: 100,
        elapsed_seconds: 100,
        exit_status: None,
    };
    let evidence = Evidence {
        counters: Counters::default(),
        artefacts: ArtefactCounts {
            last_modified_seconds: Some(40),
            ..ArtefactCounts::default()
        },
        output_complete: true,
    };

    let record = Record::new(context, Phase::Running, None, &evidence);

    assert_eq!(
        record.seconds_since_last_artefact,
        Some(60),
        "the record must subtract the last completion from its update"
    );
}
