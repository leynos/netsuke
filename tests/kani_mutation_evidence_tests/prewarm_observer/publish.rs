//! Persist running and final evidence records.
//!
//! This unit owns record construction and persistence for one observed run,
//! and nothing else. Publication is fallible: the scheduler decides that a
//! failed running publication is a warning, and the caller inspects the final
//! publication's error, so no failure is swallowed here.
//!
//! A missing record path is not an error. Without one, publication is a no-op
//! and the observer still reports on standard error; only the durable channel
//! is absent.

use std::process::ExitStatus;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use camino::Utf8PathBuf;

use super::artefacts::{ArtefactLimits, ArtefactSample, sample};
use super::capture::Counters;
use super::config::{ObserverConfig, RunIdentity, lock};
use super::record::{
    ArtefactCounts, Evidence, Outcome, Phase, Record, RecordContext, publish as publish_record,
};

/// Persists records for one observed run.
pub(super) struct RecordPublisher {
    /// Where to publish, or `None` to publish nothing.
    record_path: Option<Utf8PathBuf>,
    /// The shared target whose `deps` directories are sampled.
    target_dir: Utf8PathBuf,
    /// Limits for one artefact sample.
    artefact_limits: ArtefactLimits,
    /// Reads the current Unix time in whole seconds.
    clock: fn() -> Result<u64>,
    /// Artefact sample taken before the child started.
    baseline: ArtefactSample,
    /// Identity of the observed run.
    identity: RunIdentity,
    /// The run start, against which artefact completion is measured.
    started: SystemTime,
}

impl RecordPublisher {
    /// Build a publisher for one observed run.
    #[must_use]
    pub(super) fn new(
        config: &ObserverConfig,
        baseline: ArtefactSample,
        identity: RunIdentity,
    ) -> Self {
        Self {
            record_path: config.record_path.clone(),
            target_dir: config.target_dir.clone(),
            artefact_limits: config.artefact_limits,
            clock: config.clock,
            baseline,
            identity,
            started: UNIX_EPOCH + Duration::from_secs(identity.started_unix_seconds),
        }
    }

    /// Publish one running record from the counters shared with the readers.
    ///
    /// # Errors
    ///
    /// Returns an error when the clock cannot be read or when the atomic
    /// replacement fails. The previous record, if any, stays intact.
    pub(super) fn publish_running(
        &self,
        counters: &Mutex<Counters>,
        output_complete: bool,
    ) -> Result<()> {
        let Some(path) = self.record_path.as_deref() else {
            return Ok(());
        };
        let now = (self.clock)()?;
        let observed = sample(&self.target_dir, self.artefact_limits, self.started);
        let record = Record::new(
            RecordContext {
                pid: self.identity.pid,
                started_unix_seconds: self.identity.started_unix_seconds,
                updated_unix_seconds: now,
                elapsed_seconds: now.saturating_sub(self.identity.started_unix_seconds),
                exit_status: None,
            },
            Phase::Running,
            None,
            // A clean running stream is provisional; a known read error or an
            // overlong discarded line makes a running record unknown.
            &evidence(*lock(counters), self.baseline, observed, output_complete),
        );
        publish_record(path, &record)
    }

    /// Publish the finished record, when a path is configured.
    ///
    /// # Errors
    ///
    /// Returns an error when the atomic replacement fails. The previous
    /// record, if any, stays intact.
    pub(super) fn publish_final(&self, record: &Record) -> Result<()> {
        self.record_path
            .as_deref()
            .map_or_else(|| Ok(()), |path| publish_record(path, record))
    }
}

/// Everything needed to build the final record.
pub(super) struct FinalObservation<'a> {
    /// Timing and paths for the run.
    pub(super) config: &'a ObserverConfig,
    /// Counters shared with both readers.
    pub(super) counters: &'a Mutex<Counters>,
    /// Artefact sample taken before the child started.
    pub(super) baseline: ArtefactSample,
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
    let started = UNIX_EPOCH + Duration::from_secs(observation.identity.started_unix_seconds);
    let observed = sample(
        &observation.config.target_dir,
        observation.config.artefact_limits,
        started,
    );
    let final_evidence = evidence(
        *lock(observation.counters),
        observation.baseline,
        observed,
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

/// Combine counters and samples into the classifier's evidence.
#[must_use]
pub(super) const fn evidence(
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
            complete: baseline.complete && observed.complete,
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
