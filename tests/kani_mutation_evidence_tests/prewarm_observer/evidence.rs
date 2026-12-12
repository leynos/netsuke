//! Assemble evidence records from counters and artefact samples.
//!
//! This unit is pure. It receives the clock reading and the samples, and
//! builds the [`Record`]; sampling lives in `sampling`, persistence in
//! `persist`, and orchestration in `publish`. Keeping assembly pure lets the
//! timestamp and completeness rules be tested without filesystem or clock
//! effects.

use std::process::ExitStatus;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::artefacts::ArtefactSample;
use super::config::{RunIdentity, lock};
use super::recognise::Counters;
use super::record::{ArtefactCounts, Evidence, Outcome, Phase, Record, RecordContext};

/// Everything needed to build the final record.
pub(super) struct FinalObservation<'a> {
    /// Counters shared with both readers.
    pub(super) counters: &'a Mutex<Counters>,
    /// Artefact sample taken before the child started.
    pub(super) baseline: ArtefactSample,
    /// Artefact sample taken after the child exited.
    pub(super) observed: ArtefactSample,
    /// Identity of the observed run.
    pub(super) identity: RunIdentity,
    /// The child's exit status.
    pub(super) status: ExitStatus,
    /// Unix seconds when the child was reaped.
    pub(super) updated_unix_seconds: u64,
    /// Whether both output streams reached EOF without a read error.
    pub(super) output_complete: bool,
}

/// Build the finished record from the final evidence.
#[must_use]
pub(super) fn final_record(observation: &FinalObservation<'_>) -> Record {
    let final_evidence = evidence(
        *lock(observation.counters),
        observation.baseline,
        observation.observed,
        observation.output_complete,
    );
    let outcome = if observation.status.success() {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    Record::new(
        RecordContext {
            pid: observation.identity.pid,
            started_unix_seconds: observation.identity.started_unix_seconds,
            updated_unix_seconds: observation.updated_unix_seconds,
            elapsed_seconds: observation
                .updated_unix_seconds
                .saturating_sub(observation.identity.started_unix_seconds),
            exit_status: observation.status.code(),
        },
        Phase::Finished,
        Some(outcome),
        &final_evidence,
    )
}

/// Everything needed to build one running record.
pub(super) struct RunningObservation<'a> {
    /// Unix seconds when the sample was taken.
    pub(super) now: u64,
    /// Identity of the observed run.
    pub(super) identity: &'a RunIdentity,
    /// Counters read before the sample.
    pub(super) counters: Counters,
    /// Artefact sample taken before the child started.
    pub(super) baseline: ArtefactSample,
    /// Artefact sample for this pass.
    pub(super) observed: ArtefactSample,
    /// Whether both output streams are still trustworthy.
    pub(super) output_complete: bool,
}

/// Build one running record from an already-taken sample.
#[must_use]
pub(super) fn running_record(observation: &RunningObservation<'_>) -> Record {
    let identity = observation.identity;
    Record::new(
        RecordContext {
            pid: identity.pid,
            started_unix_seconds: identity.started_unix_seconds,
            updated_unix_seconds: observation.now,
            elapsed_seconds: observation
                .now
                .saturating_sub(identity.started_unix_seconds),
            exit_status: None,
        },
        Phase::Running,
        None,
        &evidence(
            observation.counters,
            observation.baseline,
            observation.observed,
            observation.output_complete,
        ),
    )
}

/// Combine counters and samples into the classifier's evidence.
#[must_use]
pub(super) fn evidence(
    counters: Counters,
    baseline: ArtefactSample,
    observed: ArtefactSample,
    output_complete: bool,
) -> Evidence {
    Evidence {
        counters,
        artefacts: ArtefactCounts {
            baseline: baseline.files,
            observed: observed.files,
            completed: observed.completed,
            last_modified_seconds: observed.last_modified.and_then(to_unix_seconds),
            // A baseline completion predates the child, so the observed count
            // cannot attribute it to this run.
            complete: baseline.complete && observed.complete && baseline.completed == 0,
        },
        output_complete,
    }
}

/// Convert one system time to whole Unix seconds, or `None` before the epoch.
fn to_unix_seconds(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}
