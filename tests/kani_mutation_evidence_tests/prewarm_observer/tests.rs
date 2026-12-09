//! Fast tests for the observer's parsing, counting, and classification.
//!
//! These run in the ordinary suite, unlike the ignored prewarm they support.
//! They pin the two observed runs from issue #1225 as fixtures: run 2 counted
//! 326 admission waits and no compilation, while run 1 compiled 372 units and
//! still timed out. The classifier must keep those two apart, and an
//! incomplete artefact sample must never be read as starvation.

use camino::Utf8PathBuf;
use mockable::MockEnv;
use rstest::rstest;

use super::capture::{AdmissionWait, Counters, parse_admission_wait};
use super::record::{
    ArtefactCounts, Classification, Evidence, Outcome, Phase, RECORD_PATH_ENV, Record,
    RecordContext, classify,
};
use super::record_path_from_env;

/// Build evidence from a compact row.
///
/// The row is `(admission waits, compiling lines, completed artefacts,
/// sample complete)`. Output is complete; the stream-incompleteness cases
/// construct their own evidence.
fn evidence(row: (u64, u64, u64, bool)) -> Evidence {
    let (admission_waits, compiling_lines, completed, complete) = row;
    Evidence {
        counters: Counters {
            admission_wait_events: admission_waits,
            compiling_lines,
            ..Counters::default()
        },
        artefacts: ArtefactCounts {
            baseline: 0,
            observed: completed,
            completed,
            last_modified_seconds: None,
            complete,
        },
        output_complete: true,
    }
}

#[rstest]
#[case::with_depth(
    "[build-limits] foo: waiting for a compile slot (216 ahead, 45s)",
    Some(AdmissionWait::WithDepth(216))
)]
#[case::without_depth(
    "[build-limits] foo: waiting for a compile slot",
    Some(AdmissionWait::WithoutDepth)
)]
#[case::compiling_line("   Compiling serde v1.0.229", None)]
#[case::marker_without_phrase("[build-limits] build-limits: healthy", None)]
#[case::lock_wait("Blocking waiting for file lock on package cache", None)]
fn admission_lines_are_recognized(#[case] line: &str, #[case] expected: Option<AdmissionWait>) {
    assert_eq!(
        parse_admission_wait(line),
        expected,
        "admission parsing for line {line:?}"
    );
}

#[test]
fn the_second_reported_run_is_classified_as_starved() {
    let mut counters = Counters::default();
    for _ in 0..326 {
        counters.observe("[build-limits] cfg_if: waiting for a compile slot (216 ahead, 45s)");
    }
    for lock in ["package cache", "package cache", "build directory"] {
        counters.observe(&format!("Blocking waiting for file lock on {lock}"));
    }

    assert_eq!(
        counters.admission_wait_events, 326,
        "every admission-wait line must be counted"
    );
    assert_eq!(
        counters.peak_queue_depth,
        Some(216),
        "the deepest observed queue depth must be retained"
    );
    assert_eq!(
        counters.package_cache_lock_waits, 3,
        "lock waits must be counted, not folded into admission"
    );
    assert_eq!(
        counters.compiling_lines, 0,
        "run 2 printed no Compiling line"
    );

    let evidence = Evidence {
        counters,
        artefacts: ArtefactCounts {
            baseline: 1_200,
            observed: 1_200,
            completed: 0,
            last_modified_seconds: None,
            complete: true,
        },
        output_complete: true,
    };
    assert_eq!(
        classify(Phase::Running, None, &evidence),
        Classification::AdmissionStarved,
        "326 waits with no compilation must name admission"
    );
}

#[test]
fn incomplete_evidence_never_supports_a_negative_verdict() {
    let counters = Counters {
        admission_wait_events: 3,
        ..Counters::default()
    };
    let incomplete_output = Evidence {
        counters,
        artefacts: ArtefactCounts {
            baseline: 100,
            observed: 100,
            completed: 0,
            last_modified_seconds: None,
            complete: true,
        },
        output_complete: false,
    };
    assert_eq!(
        classify(Phase::Finished, Some(Outcome::Failure), &incomplete_output),
        Classification::Unknown,
        "a stream that did not reach EOF could have hidden progress"
    );

    let incomplete_count = Evidence {
        counters,
        artefacts: ArtefactCounts {
            baseline: 100,
            observed: 150,
            completed: 50,
            last_modified_seconds: None,
            complete: false,
        },
        output_complete: true,
    };
    assert_eq!(
        classify(Phase::Finished, Some(Outcome::Failure), &incomplete_count),
        Classification::Unknown,
        "completion evidence from an incomplete sample is not progress evidence"
    );

    let positive_output = Evidence {
        counters: Counters {
            admission_wait_events: 3,
            compiling_lines: 1,
            ..Counters::default()
        },
        ..incomplete_output
    };
    assert_eq!(
        classify(Phase::Finished, Some(Outcome::Failure), &positive_output),
        Classification::Unknown,
        "a launch on incomplete evidence must be unknown"
    );
}

#[test]
fn discarded_lines_never_support_an_absence_verdict() {
    let discarded_line = Evidence {
        counters: Counters {
            admission_wait_events: 3,
            oversized_lines: 1,
            ..Counters::default()
        },
        artefacts: ArtefactCounts {
            baseline: 100,
            observed: 100,
            completed: 0,
            last_modified_seconds: None,
            complete: true,
        },
        output_complete: true,
    };
    assert_eq!(
        classify(Phase::Finished, Some(Outcome::Failure), &discarded_line),
        Classification::Unknown,
        "a discarded line could have hidden the only completion evidence"
    );
    let discarded_with_progress = Evidence {
        counters: Counters {
            admission_wait_events: 3,
            compiling_lines: 1,
            oversized_lines: 1,
            ..Counters::default()
        },
        ..discarded_line
    };
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Failure),
            &discarded_with_progress
        ),
        Classification::Unknown,
        "a launch on a discarded line must be unknown"
    );

    let output_gap = Evidence {
        counters: Counters {
            admission_wait_events: 3,
            compiling_lines: 1,
            ..Counters::default()
        },
        artefacts: ArtefactCounts {
            baseline: 0,
            observed: 0,
            completed: 0,
            last_modified_seconds: None,
            complete: true,
        },
        output_complete: false,
    };
    assert_eq!(
        classify(Phase::Finished, Some(Outcome::Failure), &output_gap),
        Classification::Unknown,
        "a launch on a stream that did not reach EOF must be unknown"
    );
}

#[test]
fn the_first_reported_run_is_classified_as_compiling() {
    let mut counters = Counters::default();
    for _ in 0..372 {
        counters.observe("   Compiling netsuke v0.1.0");
    }
    let evidence = Evidence {
        counters,
        artefacts: ArtefactCounts {
            baseline: 0,
            observed: 50,
            completed: 50,
            last_modified_seconds: None,
            complete: true,
        },
        output_complete: true,
    };
    assert_eq!(
        classify(Phase::Running, None, &evidence),
        Classification::Compiling,
        "a run that compiled units is not starved, even if it timed out"
    );
}

#[test]
fn successful_classification_distinguishes_warm_from_compiled() {
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Success),
            &evidence((0, 0, 0, true))
        ),
        Classification::AlreadyWarm,
        "a successful run with no progress is already warm"
    );
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Success),
            &evidence((0, 0, 1, true))
        ),
        Classification::Compiling,
        "an artefact that appeared is progress"
    );
}

#[test]
fn failed_classification_requires_progress_evidence() {
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Failure),
            &evidence((3, 0, 0, true))
        ),
        Classification::AdmissionStarved,
        "waits and no progress must name admission"
    );
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Failure),
            &evidence((0, 0, 0, true))
        ),
        Classification::NoProgressObserved,
        "no progress without an admission wait is inconclusive, not starvation"
    );
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Failure),
            &evidence((3, 0, 0, false))
        ),
        Classification::Unknown,
        "an incomplete artefact sample must not become starvation"
    );
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Failure),
            &evidence((0, 2, 0, false))
        ),
        Classification::Unknown,
        "a launch without completion stays unknown when sampling is incomplete"
    );
    assert_eq!(
        classify(
            Phase::Finished,
            Some(Outcome::Failure),
            &evidence((3, 2, 0, true))
        ),
        Classification::CompilingUnderAdmissionQueue,
        "a launch with waits and no completion names the queue"
    );
}

#[test]
fn provisional_and_contradictory_records_are_classified() {
    assert_eq!(
        classify(Phase::Running, None, &evidence((3, 0, 0, true))),
        Classification::AdmissionStarved,
        "a running record uses the failure rules provisionally"
    );
    assert_eq!(
        classify(Phase::Finished, None, &evidence((0, 0, 0, true))),
        Classification::Unknown,
        "a finished record without an outcome is contradictory"
    );
}

#[test]
fn record_paths_are_read_from_the_injected_environment() {
    let mut env = MockEnv::new();
    env.expect_raw()
        .withf(|key| key == RECORD_PATH_ENV)
        .return_once(|_| Ok("target/kani-mutation-prewarm/record.json".to_owned()));

    assert_eq!(
        record_path_from_env(&env),
        Some(Utf8PathBuf::from(
            "target/kani-mutation-prewarm/record.json"
        )),
        "a set record path must be returned"
    );
}

#[rstest]
#[case::absent(Err(std::env::VarError::NotPresent))]
#[case::empty(Ok(String::new()))]
fn an_absent_or_empty_record_path_is_optional(#[case] value: Result<String, std::env::VarError>) {
    let mut env = MockEnv::new();
    env.expect_raw().return_once(move |_| value);

    assert_eq!(
        record_path_from_env(&env),
        None,
        "an absent or empty record path must not publish"
    );
}

#[test]
fn a_record_path_is_preserved_verbatim() {
    let mut env = MockEnv::new();
    env.expect_raw()
        .return_once(|_| Ok(" target/record.json ".to_owned()));

    assert_eq!(
        record_path_from_env(&env),
        Some(Utf8PathBuf::from(" target/record.json ")),
        "a non-empty path must not be trimmed"
    );
}

#[test]
fn a_successful_launch_without_completion_is_unknown() {
    for waits in [0, 3] {
        assert_eq!(
            classify(
                Phase::Finished,
                Some(Outcome::Success),
                &evidence((waits, 1, 0, true))
            ),
            Classification::Unknown,
            "a successful launch without completion is unknown with {waits} waits"
        );
    }
}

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
