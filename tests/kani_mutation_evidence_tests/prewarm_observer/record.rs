//! The versioned prewarm evidence record and its observational classifier.
//!
//! The record is the only channel that survives a Nextest timeout: Nextest
//! signals the test's process group, so the test cannot write anything after
//! its allowance expires. Every field is a count or bounded metadata; raw
//! output, crate names, and paths never enter the record.
//!
//! Classification is observational rather than causal. `admission-starved`
//! means "no compilation completed and at least one admission wait was
//! observed", not "admission caused the failure". Incomplete artefact
//! evidence is `unknown`, never starvation.

use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use serde::Serialize;

use super::capture::Counters;

/// Versioned schema identifier the parent summary validates.
///
/// Bump the version when a field is added, removed, or its meaning changes.
/// The summary validates the exact field order and rejects unknown keys, so a
/// new field also requires a parser update and a version bump.
pub(super) const SCHEMA: &str = "netsuke.kani-prewarm/2";

/// Environment variable naming the optional evidence record path.
///
/// The prewarm reads it through an injected [`mockable::Env`] and the Make
/// recipe sets it for the first Nextest invocation only. The Kani child never
/// inherits it.
pub(crate) const RECORD_PATH_ENV: &str = "NETSUKE_KANI_PREWARM_RECORD";

/// Process-global sequence for temporary publication names.
///
/// Two publications can replace the same record within one second, so the
/// temporary name needs a value that is unique beyond the process id and the
/// second. The counter is deliberately isolated in a named type: it is the
/// observer's only process-global mutable state, it holds no record content,
/// and the classifier never reads it.
struct PublicationSequence(AtomicU64);

impl PublicationSequence {
    /// Return the next sequence value.
    fn next(&self) -> u64 {
        self.0.fetch_add(1, Ordering::Relaxed)
    }
}

/// The observer's only process-global mutable state.
static PUBLICATIONS: PublicationSequence = PublicationSequence(AtomicU64::new(0));

/// Which part of its life the observed run was in at publication time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Phase {
    /// The child was still running when the record was written.
    Running,
    /// The child exited and the final record was written.
    Finished,
}

impl Phase {
    /// The wire spelling the summary allowlists.
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Finished => "finished",
        }
    }
}

/// The child's exit outcome, absent while it is still running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Outcome {
    /// The child exited zero.
    Success,
    /// The child exited non-zero.
    Failure,
}

impl Outcome {
    /// The wire spelling the summary allowlists.
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
        }
    }
}

/// What the observation supports saying about the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Classification {
    /// The run succeeded and wrote no artefact and logged no compile.
    AlreadyWarm,
    /// At least one artefact completed during the run.
    Compiling,
    /// A compilation launched while admission waits were seen, but no artefact
    /// completed.
    CompilingUnderAdmissionQueue,
    /// No progress was observed while at least one admission wait was seen.
    AdmissionStarved,
    /// No progress was observed and no admission wait was seen.
    NoProgressObserved,
    /// The evidence is missing, incomplete, or contradictory.
    Unknown,
}

impl Classification {
    /// The wire spelling the summary allowlists.
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::AlreadyWarm => "already-warm",
            Self::Compiling => "compiling",
            Self::CompilingUnderAdmissionQueue => "compiling-under-admission-queue",
            Self::AdmissionStarved => "admission-starved",
            Self::NoProgressObserved => "no-progress-observed",
            Self::Unknown => "unknown",
        }
    }
}

/// A bounded file count from the shared target, with a completeness flag.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ArtefactCounts {
    /// Files present in `deps` directories before the run started.
    pub(super) baseline: u64,
    /// Files present at the sample instant.
    pub(super) observed: u64,
    /// Files modified at or after the run started.
    pub(super) completed: u64,
    /// Unix seconds of the latest completion, when one was seen.
    pub(super) last_modified_seconds: Option<u64>,
    /// Whether the walk covered the whole tree within its limits.
    pub(super) complete: bool,
}

/// Everything the classifier reads at one instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Evidence {
    /// Counters parsed from both output streams.
    pub(super) counters: Counters,
    /// Bounded artefact counts for the shared target.
    pub(super) artefacts: ArtefactCounts,
    /// Whether both output streams reached end of stream without a read error.
    pub(super) output_complete: bool,
}

impl Evidence {
    /// Whether a completed artefact was observed.
    ///
    /// A `Compiling` line is Cargo announcing a unit it is about to build, not
    /// evidence that the unit was admitted or finished, so it is context only.
    /// Completion is counted only when the artefact sample is complete.
    #[must_use]
    pub(super) const fn shows_progress(self) -> bool {
        self.artefacts.complete && self.artefacts.completed > 0
    }
}

/// Classify a run from its phase, outcome, and observed evidence.
///
/// A running record is provisional: its classification uses the same rules as
/// a failed run, because a running record is only read by the summary when
/// Nextest has already ended the run. A successful finished run with no
/// progress is `already-warm`; the same run with progress is `compiling`.
#[must_use]
pub(super) const fn classify(
    phase: Phase,
    outcome: Option<Outcome>,
    evidence: &Evidence,
) -> Classification {
    match phase {
        Phase::Running => classify_unfinished(evidence),
        Phase::Finished => match outcome {
            Some(Outcome::Success) => classify_success(evidence),
            Some(Outcome::Failure) => classify_unfinished(evidence),
            None => Classification::Unknown,
        },
    }
}

/// Classify a run with no successful outcome: running or finished failed.
///
/// A completed artefact wins, because it cannot be explained by a starved
/// queue. A `Compiling` line is launch evidence, not completion: with no
/// completed artefact it is `compiling-under-admission-queue` when waits were
/// seen and `unknown` otherwise. Only after those branches does incomplete
/// evidence force `unknown`; starvation needs complete artefacts, complete
/// output, no discarded line, and at least one observed admission wait. A
/// stream that failed or did not reach EOF, or an overlong line that was
/// discarded, could have hidden the completion that would refute starvation.
const fn classify_unfinished(evidence: &Evidence) -> Classification {
    if evidence.shows_progress() {
        return Classification::Compiling;
    }
    if evidence.counters.compiling_lines > 0 {
        return if evidence.counters.admission_wait_events > 0 {
            Classification::CompilingUnderAdmissionQueue
        } else {
            // A launch without a completed artefact is not evidence that the
            // unit was admitted or finished.
            Classification::Unknown
        };
    }
    if !absence_is_reliable(evidence) {
        return Classification::Unknown;
    }
    if evidence.counters.admission_wait_events > 0 {
        Classification::AdmissionStarved
    } else {
        Classification::NoProgressObserved
    }
}

/// Classify a successful run.
const fn classify_success(evidence: &Evidence) -> Classification {
    if evidence.shows_progress() {
        return Classification::Compiling;
    }
    if evidence.counters.compiling_lines > 0 {
        // Cargo announced a unit but no artefact completed; a build-script
        // unit or a cached fingerprint could explain it, so the success does
        // not establish that the target was already warm.
        return Classification::Unknown;
    }
    if absence_is_reliable(evidence) {
        Classification::AlreadyWarm
    } else {
        Classification::Unknown
    }
}

/// Whether the absence of progress can be trusted.
///
/// Both artefact samples must be complete, both output streams must have
/// reached EOF, and no overlong line may have been discarded. Any of those
/// gaps could have hidden a completed artefact.
const fn absence_is_reliable(evidence: &Evidence) -> bool {
    evidence.artefacts.complete
        && evidence.output_complete
        && evidence.counters.oversized_lines == 0
}

/// Bounded run metadata shared by every publication.
#[derive(Debug, Clone, Copy)]
pub(super) struct RecordContext {
    /// Process id of the observed Kani child.
    pub(super) pid: u32,
    /// Unix seconds when the observer started the child.
    pub(super) started_unix_seconds: u64,
    /// Unix seconds when the record was written.
    pub(super) updated_unix_seconds: u64,
    /// Whole seconds between start and this publication.
    pub(super) elapsed_seconds: u64,
    /// The child's exit code, absent while it is running.
    pub(super) exit_status: Option<i32>,
}

/// The serialized record. Field order is the JSON field order.
#[derive(Debug, Serialize)]
pub(crate) struct Record {
    /// Versioned schema identifier.
    pub(super) schema: &'static str,
    /// Whether the observed child was still running.
    pub(super) phase: Phase,
    /// The child's exit outcome, absent while running.
    pub(super) outcome: Option<Outcome>,
    /// The observational classification at this instant.
    pub(super) classification: Classification,
    /// Process id of the observed child.
    pub(super) pid: u32,
    /// Unix seconds when the observer started.
    pub(super) started_unix_seconds: u64,
    /// Unix seconds when this record was written.
    pub(super) updated_unix_seconds: u64,
    /// Whole seconds since the observer started.
    pub(super) elapsed_seconds: u64,
    /// The child's exit code, absent while running.
    pub(super) exit_status: Option<i32>,
    /// Admission-wait lines seen so far.
    pub(super) admission_wait_events: u64,
    /// Admission-wait lines that named no queue depth.
    pub(super) admission_waits_without_depth: u64,
    /// Deepest queue depth seen, absent when the line carried none.
    pub(super) peak_queue_depth: Option<u64>,
    /// Package-cache lock waits seen so far.
    pub(super) package_cache_lock_waits: u64,
    /// Cargo `Compiling` lines seen so far.
    pub(super) compiling_lines: u64,
    /// Lines discarded for exceeding the per-line cap.
    pub(super) oversized_lines: u64,
    /// Files in `deps` directories before the run.
    pub(super) artefacts_baseline: u64,
    /// Files in `deps` directories at this instant.
    pub(super) artefacts_observed: u64,
    /// Files modified at or after the run started.
    pub(super) artefacts_completed: u64,
    /// Whole seconds since the latest completed artefact, when one was seen.
    pub(super) seconds_since_last_artefact: Option<u64>,
    /// Whether both artefact samples covered the tree completely.
    pub(super) artefacts_complete: bool,
}

impl Record {
    /// Build a record and classify it from the same evidence.
    #[must_use]
    pub(super) const fn new(
        context: RecordContext,
        phase: Phase,
        outcome: Option<Outcome>,
        evidence: &Evidence,
    ) -> Self {
        Self {
            schema: SCHEMA,
            phase,
            outcome,
            classification: classify(phase, outcome, evidence),
            pid: context.pid,
            started_unix_seconds: context.started_unix_seconds,
            updated_unix_seconds: context.updated_unix_seconds,
            elapsed_seconds: context.elapsed_seconds,
            exit_status: context.exit_status,
            admission_wait_events: evidence.counters.admission_wait_events,
            admission_waits_without_depth: evidence.counters.admission_waits_without_depth,
            peak_queue_depth: evidence.counters.peak_queue_depth,
            package_cache_lock_waits: evidence.counters.package_cache_lock_waits,
            compiling_lines: evidence.counters.compiling_lines,
            oversized_lines: evidence.counters.oversized_lines,
            artefacts_baseline: evidence.artefacts.baseline,
            artefacts_observed: evidence.artefacts.observed,
            artefacts_completed: evidence.artefacts.completed,
            seconds_since_last_artefact: evidence
                .artefacts
                .last_modified_seconds
                .map(|last| context.updated_unix_seconds.saturating_sub(last)),
            artefacts_complete: evidence.artefacts.complete,
        }
    }
}

/// Atomically replace `path` with `record`'s JSON rendering.
///
/// The temporary file is written beside the destination and renamed over it,
/// so a reader sees either the previous complete record or the new complete
/// record, never a partial write. The temporary name carries the process id
/// and a publication counter, so two writers cannot share it.
///
/// # Errors
///
/// Returns an error when the parent directory cannot be opened, the temporary
/// file cannot be written, or the rename fails.
pub(super) fn publish(path: &Utf8Path, record: &Record) -> Result<()> {
    let directory = path.parent().context("record path has no parent")?;
    let file_name = path.file_name().context("record path has no file name")?;
    let parent = Dir::open_ambient_dir(directory, ambient_authority())
        .with_context(|| format!("open record directory {directory}"))?;
    let sequence = PUBLICATIONS.next();
    let temporary = format!(".{file_name}.tmp.{}.{sequence}", std::process::id());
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
