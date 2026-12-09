//! Persist running and final evidence records.
//!
//! This unit owns record construction, artefact sampling orchestration, and
//! atomic persistence for one observed run. Publication is fallible: the
//! scheduler decides that a failed running publication is a warning, and the
//! caller inspects the final publication's error, so no failure is swallowed.
//!
//! The sampler's I/O failure is mapped to an incomplete sample at the one
//! [`take_sample`] boundary; the classifier then refuses to read absence from
//! it. The temporary-name sequence is owned by [`RecordPublisher`], so there is
//! no process-global mutable state.
//!
//! A missing record path is not an error. Without one, publication is a no-op
//! and the observer still reports on standard error; only the durable channel
//! is absent.

use std::process::ExitStatus;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::artefacts::{ArtefactLimits, ArtefactSample, sample};
use super::capture::Counters;
use super::config::{ObserverConfig, RunIdentity, lock};
use super::record::{ArtefactCounts, Evidence, Outcome, Phase, Record, RecordContext};

/// Reads one artefact sample for a publisher.
///
/// The sampler is injected so a scheduler test can prove an expensive sample is
/// not taken on a non-due heartbeat tick; production installs [`take_sample`].
pub(super) type Sampler =
    Arc<dyn Fn(&Utf8Path, ArtefactLimits, SystemTime) -> ArtefactSample + Send + Sync>;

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
    /// Sequence for distinct temporary publication names.
    sequence: AtomicU64,
    /// Reads one artefact sample.
    sample: Sampler,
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
            started: identity.started_at,
            sequence: AtomicU64::new(0),
            sample: Arc::new(take_sample),
        }
    }

    /// Build a publisher whose artefact sampling is observed by a test.
    #[cfg(test)]
    pub(super) fn with_sampler(
        config: &ObserverConfig,
        baseline: ArtefactSample,
        identity: RunIdentity,
        sample: Sampler,
    ) -> Self {
        let mut publisher = Self::new(config, baseline, identity);
        publisher.sample = sample;
        publisher
    }

    /// Publish one running record from the counters shared with the readers.
    ///
    /// # Errors
    ///
    /// Returns an error when the clock cannot be read or when the atomic
    /// replacement fails. The previous record, if any, stays intact.
    pub(super) fn publish_running(&self, counters: Counters, output_complete: bool) -> Result<()> {
        let Some(path) = self.record_path.as_deref() else {
            return Ok(());
        };
        let record = self.running_record(counters, output_complete)?;
        publish(path, &record, &self.sequence)
    }

    /// Build one running record without persisting it.
    ///
    /// # Errors
    ///
    /// Returns an error when the clock cannot be read.
    pub(super) fn running_record(
        &self,
        counters: Counters,
        output_complete: bool,
    ) -> Result<Record> {
        let now = (self.clock)()?;
        let observed = (self.sample)(&self.target_dir, self.artefact_limits, self.started);
        Ok(Record::new(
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
            &evidence(counters, self.baseline, observed, output_complete),
        ))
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
            .map_or_else(|| Ok(()), |path| publish(path, record, &self.sequence))
    }
}

/// Take one artefact sample, mapping an I/O failure to an incomplete sample.
///
/// This is the single boundary where a sampling error becomes evidence. The
/// classifier then treats the sample as unreliable rather than as an absence.
#[must_use]
pub(super) fn take_sample(
    target: &Utf8Path,
    limits: ArtefactLimits,
    since: SystemTime,
) -> ArtefactSample {
    match sample(target, limits, since) {
        Ok(sample) => sample,
        Err(error) => {
            super::warn_stderr("artefact_sample", &error);
            ArtefactSample::default()
        }
    }
}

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

/// Atomically replace `path` with `record`'s JSON rendering.
///
/// The temporary file is written beside the destination and renamed over it,
/// so a reader sees either the previous complete record or the new complete
/// record, never a partial write. The temporary name carries the process id
/// and the caller-owned publication sequence, so two writers cannot share it.
///
/// # Errors
///
/// Returns an error when the parent directory cannot be opened, the temporary
/// file cannot be written, or the rename fails.
pub(super) fn publish(path: &Utf8Path, record: &Record, sequence: &AtomicU64) -> Result<()> {
    let directory = path.parent().context("record path has no parent")?;
    let file_name = path.file_name().context("record path has no file name")?;
    let parent = Dir::open_ambient_dir(directory, ambient_authority())
        .with_context(|| format!("open record directory {directory}"))?;
    let number = sequence.fetch_add(1, Ordering::Relaxed);
    let temporary = format!(".{file_name}.tmp.{}.{number}", std::process::id());
    let json = serde_json::to_vec_pretty(record).context("serialize the prewarm record")?;
    if let Err(error) = parent.write(&temporary, &json) {
        // A partial temporary must not accumulate across publications; the
        // previous record is still intact.
        drop(parent.remove_file(&temporary));
        return Err(error).with_context(|| format!("write temporary record {temporary}"));
    }
    match parent.rename(&temporary, &parent, file_name) {
        Ok(()) => Ok(()),
        Err(error) => {
            // A failed rename leaves the previous record intact, which is the
            // useful state; only the temporary needs removing.
            drop(parent.remove_file(&temporary));
            Err(error).with_context(|| format!("replace record {path}"))
        }
    }
}

/// Convert one system time to whole Unix seconds, or `None` before the epoch.
fn to_unix_seconds(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}
