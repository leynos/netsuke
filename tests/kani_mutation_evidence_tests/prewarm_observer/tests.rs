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
    ArtefactCounts, Classification, Evidence, Outcome, Phase, RECORD_PATH_ENV, classify,
};
use super::record_path_from_env;

/// One row of the classification table.
struct Scenario {
    /// Phase at classification time.
    phase: Phase,
    /// Exit outcome, absent while running.
    outcome: Option<Outcome>,
    /// Admission waits observed.
    admission_waits: u64,
    /// Cargo `Compiling` lines observed.
    compiling_lines: u64,
    /// Files in `deps` directories before the run.
    baseline: u64,
    /// Files in `deps` directories at the sample instant.
    observed: u64,
    /// Whether the artefact sample covered the tree.
    complete: bool,
    /// The classification the observation must produce.
    expected: Classification,
}

impl Scenario {
    /// Build the evidence this row describes.
    fn evidence(&self) -> Evidence {
        Evidence {
            counters: Counters {
                admission_wait_events: self.admission_waits,
                compiling_lines: self.compiling_lines,
                ..Counters::default()
            },
            artefacts: ArtefactCounts {
                baseline: self.baseline,
                observed: self.observed,
                complete: self.complete,
            },
            output_complete: true,
        }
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
            complete: false,
        },
        output_complete: true,
    };
    assert_eq!(
        classify(Phase::Finished, Some(Outcome::Failure), &incomplete_count),
        Classification::Unknown,
        "count growth from an incomplete baseline is not progress evidence"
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
        Classification::Compiling,
        "a Compiling line remains progress evidence even with an incomplete stream"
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

#[rstest]
#[case::already_warm(Scenario {
    phase: Phase::Finished,
    outcome: Some(Outcome::Success),
    admission_waits: 0,
    compiling_lines: 0,
    baseline: 100,
    observed: 100,
    complete: true,
    expected: Classification::AlreadyWarm,
})]
#[case::success_with_progress(Scenario {
    phase: Phase::Finished,
    outcome: Some(Outcome::Success),
    admission_waits: 0,
    compiling_lines: 0,
    baseline: 100,
    observed: 101,
    complete: true,
    expected: Classification::Compiling,
})]
#[case::starved(Scenario {
    phase: Phase::Finished,
    outcome: Some(Outcome::Failure),
    admission_waits: 3,
    compiling_lines: 0,
    baseline: 100,
    observed: 100,
    complete: true,
    expected: Classification::AdmissionStarved,
})]
#[case::no_progress_without_admission(Scenario {
    phase: Phase::Finished,
    outcome: Some(Outcome::Failure),
    admission_waits: 0,
    compiling_lines: 0,
    baseline: 100,
    observed: 100,
    complete: true,
    expected: Classification::NoProgressObserved,
})]
#[case::incomplete_is_unknown(Scenario {
    phase: Phase::Finished,
    outcome: Some(Outcome::Failure),
    admission_waits: 3,
    compiling_lines: 0,
    baseline: 100,
    observed: 100,
    complete: false,
    expected: Classification::Unknown,
})]
#[case::progress_trumps_incomplete_sampling(Scenario {
    phase: Phase::Finished,
    outcome: Some(Outcome::Failure),
    admission_waits: 0,
    compiling_lines: 2,
    baseline: 100,
    observed: 100,
    complete: false,
    expected: Classification::Compiling,
})]
#[case::running_starved(Scenario {
    phase: Phase::Running,
    outcome: None,
    admission_waits: 3,
    compiling_lines: 0,
    baseline: 100,
    observed: 100,
    complete: true,
    expected: Classification::AdmissionStarved,
})]
#[case::finished_without_outcome(Scenario {
    phase: Phase::Finished,
    outcome: None,
    admission_waits: 0,
    compiling_lines: 0,
    baseline: 0,
    observed: 0,
    complete: true,
    expected: Classification::Unknown,
})]
fn classification_follows_the_observation(#[case] scenario: Scenario) {
    let evidence = scenario.evidence();
    assert_eq!(
        classify(scenario.phase, scenario.outcome, &evidence),
        scenario.expected,
        "classification with {} waits, {} compiling lines, and complete={}",
        scenario.admission_waits,
        scenario.compiling_lines,
        scenario.complete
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

#[test]
fn an_absent_record_path_is_optional() {
    let mut env = MockEnv::new();
    env.expect_raw()
        .return_once(|_| Err(std::env::VarError::NotPresent));

    assert_eq!(
        record_path_from_env(&env),
        None,
        "an unset record path must not fail the prewarm"
    );
}

#[test]
fn an_empty_record_path_is_optional() {
    let mut env = MockEnv::new();
    env.expect_raw().return_once(|_| Ok(String::new()));

    assert_eq!(
        record_path_from_env(&env),
        None,
        "an empty record path must not name a file"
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
