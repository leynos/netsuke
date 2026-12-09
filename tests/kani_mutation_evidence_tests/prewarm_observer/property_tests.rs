//! Property tests for the classifier and the bounded line capture.
//!
//! The example tables pin the two reported runs and the named edge cases; these
//! properties cover the spaces between them. They assert only invariants the
//! classifier and capture promise for every input, not a restatement of one
//! implementation.

use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::assemble::{CapturedLine, MAX_LINE_BYTES, StreamCapture};
use super::recognise::Counters;
use super::record::{ArtefactCounts, Classification, Evidence, Outcome, Phase, classify};

/// One generated classifier input.
#[derive(Debug, Clone)]
struct ClassificationCase {
    /// The record's lifecycle phase.
    phase: Phase,
    /// The record's outcome, absent while the child runs.
    outcome: Option<Outcome>,
    /// Admission-wait events observed.
    waits: u64,
    /// Cargo `Compiling` lines observed.
    compiling: u64,
    /// Discarded overlong lines.
    oversized: u64,
    /// Files completed at or after the run started.
    completed: u64,
    /// Whether the artefact sample covered the tree.
    complete: bool,
    /// Whether both output streams reached EOF.
    output_complete: bool,
}

/// Generate a lifecycle phase.
fn phase_strategy() -> impl Strategy<Value = Phase> {
    prop_oneof![Just(Phase::Running), Just(Phase::Finished)]
}

/// Generate an optional outcome, including the absent and failed cases.
fn outcome_strategy() -> impl Strategy<Value = Option<Outcome>> {
    prop_oneof![
        Just(None),
        Just(Some(Outcome::Success)),
        Just(Some(Outcome::Failure)),
    ]
}

/// Generate a classifier input across the ranges the classifier reads.
fn classification_case() -> impl Strategy<Value = ClassificationCase> {
    (
        phase_strategy(),
        outcome_strategy(),
        0_u64..500,
        0_u64..10,
        0_u64..10,
        0_u64..1_000,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(
                phase,
                outcome,
                waits,
                compiling,
                oversized,
                completed,
                complete,
                output_complete,
            )| ClassificationCase {
                phase,
                outcome,
                waits,
                compiling,
                oversized,
                completed,
                complete,
                output_complete,
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "tests/kani_mutation_evidence_tests/prewarm_observer/tests.proptest-regressions",
        ))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn classification_invariants_hold(case in classification_case()) {
        let evidence = Evidence {
            counters: Counters {
                admission_wait_events: case.waits,
                compiling_lines: case.compiling,
                oversized_lines: case.oversized,
                ..Counters::default()
            },
            artefacts: ArtefactCounts {
                baseline: 0,
                observed: case.completed,
                completed: case.completed,
                last_modified_seconds: None,
                complete: case.complete,
            },
            output_complete: case.output_complete,
        };
        let classification = classify(case.phase, case.outcome, &evidence);
        let can_classify_progress = case.phase == Phase::Running || case.outcome.is_some();
        let artefact_progress = case.complete && case.completed > 0;
        let absence_is_reliable =
            case.complete && case.output_complete && case.oversized == 0;

        if can_classify_progress && artefact_progress {
            prop_assert_eq!(classification, Classification::Compiling);
        }
        let launch_without_completion = case.compiling > 0 && !artefact_progress;
        if can_classify_progress && launch_without_completion {
            let is_successful_finish =
                case.phase == Phase::Finished && case.outcome == Some(Outcome::Success);
            let queue_evidence =
                absence_is_reliable && case.waits > 0 && !is_successful_finish;
            let expected = if queue_evidence {
                Classification::CompilingUnderAdmissionQueue
            } else {
                Classification::Unknown
            };
            prop_assert_eq!(classification, expected);
        }
        if classification == Classification::Compiling {
            prop_assert!(case.complete, "compiling requires a complete sample");
            prop_assert!(case.completed > 0, "compiling requires a completed artefact");
        }
        if classification == Classification::CompilingUnderAdmissionQueue {
            prop_assert!(absence_is_reliable, "absence must be reliable");
            prop_assert!(case.compiling > 0, "a launch is required");
            prop_assert!(case.waits > 0, "admission waits are required");
            prop_assert!(
                !artefact_progress,
                "no artefact may have completed with a complete sample"
            );
        }
        if matches!(
            classification,
            Classification::AdmissionStarved
                | Classification::NoProgressObserved
                | Classification::AlreadyWarm
        ) {
            prop_assert!(case.complete, "absence-based results require complete artefacts");
            prop_assert!(case.output_complete, "absence-based results require complete output");
            prop_assert_eq!(case.oversized, 0, "discarded lines make absence unreliable");
        }
        let is_finished_success =
            case.phase == Phase::Finished && case.outcome == Some(Outcome::Success);
        let made_no_progress = case.compiling == 0 && case.completed == 0;
        let is_reliable_no_progress = absence_is_reliable && made_no_progress;
        if is_finished_success && is_reliable_no_progress {
            prop_assert_eq!(classification, Classification::AlreadyWarm);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        // Name the file explicitly: this module is included by path from the
        // test crate root, so proptest's default source-relative lookup finds
        // no crate root beside it.
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "tests/kani_mutation_evidence_tests/prewarm_observer/io_tests.proptest-regressions",
        ))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn captured_lines_round_trip(
        input in proptest::collection::vec(any::<char>(), 0..128)
            .prop_map(|chars| chars.into_iter().collect::<String>()),
    ) {
        let mut capture = StreamCapture::new();
        let mut lines = Vec::new();
        for chunk in input.as_bytes().chunks(7) {
            capture.absorb(chunk, |line| {
                if let CapturedLine::Line(text) = line {
                    lines.push(text.to_owned());
                }
            });
        }
        capture.finish(|line| {
            if let CapturedLine::Line(text) = line {
                lines.push(text.to_owned());
            }
        });

        let expected = input.strip_suffix('\n').unwrap_or(&input);
        prop_assert_eq!(lines.join("\n"), expected);
    }

    #[test]
    fn an_oversized_line_is_discarded_once(extra in 1_usize..4096) {
        let mut capture = StreamCapture::new();
        let mut lines = 0_usize;
        let mut oversized = 0_usize;
        let input = vec![b'x'; MAX_LINE_BYTES.saturating_add(extra)];
        capture.absorb(&input, |line| match line {
            CapturedLine::Line(_) => lines += 1,
            CapturedLine::Oversized => oversized += 1,
        });
        capture.finish(|line| match line {
            CapturedLine::Line(_) => lines += 1,
            CapturedLine::Oversized => oversized += 1,
        });

        prop_assert_eq!(lines, 0);
        prop_assert_eq!(oversized, 1);
    }
}
