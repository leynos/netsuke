//! Orchestrate running and final evidence publication.
//!
//! [`RecordPublisher`] joins the injected clocks and sampler (`sampling`) to
//! pure record assembly (`evidence`) and atomic persistence (`persist`). A
//! missing record path is not an error: publication is a no-op and the
//! observer still reports on standard error.
//!
//! Failures are returned, not swallowed. A sampling failure propagates from
//! [`RecordPublisher::running_record`] so the scheduler or `run_observed` can
//! warn once and choose the incomplete-sample mapping; a persistence failure
//! reaches the scheduler's warning or `run_observed`'s final-publication error.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::SystemTime;

use anyhow::Result;
use camino::Utf8PathBuf;

use super::artefacts::ArtefactSample;
use super::config::{ObserverConfig, RunIdentity};
use super::evidence::{RunningObservation, running_record};
use super::persist::publish;
use super::recognise::Counters;
use super::record::Record;
use super::sampling::{Sampler, take_sample};

/// Persists records for one observed run.
pub(super) struct RecordPublisher {
    /// Where to publish, or `None` to publish nothing.
    record_path: Option<Utf8PathBuf>,
    /// The shared target whose `deps` directories are sampled.
    target_dir: Utf8PathBuf,
    /// Limits for one artefact sample.
    artefact_limits: super::artefacts::ArtefactLimits,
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

    /// Whether a record path is configured.
    #[must_use]
    pub(super) fn is_publishing(&self) -> bool {
        self.record_path.is_some()
    }

    /// Publish one running record from the counters shared with the readers.
    ///
    /// # Errors
    ///
    /// Returns a sampling or clock error before publication, or the atomic
    /// replacement's error. The previous record, if any, stays intact.
    #[cfg(unix)]
    pub(super) fn publish_running(&self, counters: Counters, output_complete: bool) -> Result<()> {
        if !self.is_publishing() {
            return Ok(());
        }
        let record = self.running_record(counters, output_complete)?;
        self.publish_record(&record)
    }

    /// Build one running record from a fresh artefact sample.
    ///
    /// # Errors
    ///
    /// Returns the clock or sampler error. The caller chooses the warning and
    /// whether to fall back to an incomplete record.
    pub(super) fn running_record(
        &self,
        counters: Counters,
        output_complete: bool,
    ) -> Result<Record> {
        let now = (self.clock)()?;
        let observed = (self.sample)(&self.target_dir, self.artefact_limits, self.started)?;
        Ok(running_record(&RunningObservation {
            now,
            identity: &self.identity,
            counters,
            baseline: self.baseline,
            observed,
            output_complete,
        }))
    }

    /// Build one running record with an incomplete artefact sample.
    ///
    /// This is the scheduler's fallback after a sampling failure: the record
    /// still carries the counters and marks the sample incomplete, so the
    /// classifier cannot read absence from it.
    ///
    /// # Errors
    ///
    /// Returns the clock error.
    pub(super) fn running_record_incomplete(
        &self,
        counters: Counters,
        output_complete: bool,
    ) -> Result<Record> {
        let now = (self.clock)()?;
        Ok(running_record(&RunningObservation {
            now,
            identity: &self.identity,
            counters,
            baseline: self.baseline,
            observed: ArtefactSample::default(),
            output_complete,
        }))
    }

    /// Publish an already-built record, when a path is configured.
    ///
    /// # Errors
    ///
    /// Returns the atomic replacement's error.
    pub(super) fn publish_record(&self, record: &Record) -> Result<()> {
        self.record_path
            .as_deref()
            .map_or_else(|| Ok(()), |path| publish(path, record, &self.sequence))
    }

    /// Publish the finished record, when a path is configured.
    ///
    /// # Errors
    ///
    /// Returns the atomic replacement's error. The previous record, if any,
    /// stays intact.
    pub(super) fn publish_final(&self, record: &Record) -> Result<()> {
        self.publish_record(record)
    }
}
