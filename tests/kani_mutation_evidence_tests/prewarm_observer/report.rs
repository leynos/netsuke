//! Publish the evidence record and print the human-readable report.
//!
//! Publication is a background thread that atomically replaces the record on a
//! fixed interval, plus a final write after the child exits. The report is one
//! bounded line on standard error and the same fields the record carries; no
//! raw child output, crate name, or path reaches either.

use std::io::{self, Write};
use std::process::ExitStatus;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use camino::{Utf8Path, Utf8PathBuf};

use super::artefacts::{ArtefactLimits, ArtefactSample, sample};
use super::capture::{Counters, StreamCapture};
use super::config::{ObserverConfig, RunIdentity, lock, unix_seconds};
use super::record::{
    ArtefactCounts, Evidence, Outcome, Phase, Record, RecordContext, publish as publish_record,
};
use crate::compile_guard::failure_output;

/// A running publication thread and the channel that stops it.
pub(super) struct Publisher {
    /// Sends the stop message.
    stop: mpsc::Sender<()>,
    /// The publication thread.
    handle: thread::JoinHandle<()>,
}

impl Publisher {
    /// Stop publication and wait for the thread to finish.
    pub(super) fn stop(self) {
        if self.stop.send(()).is_err() {
            tracing::warn!(
                failure_kind = "publisher_stopped",
                "the prewarm publisher had already stopped"
            );
        }
        if self.handle.join().is_err() {
            tracing::warn!(
                failure_kind = "publisher_panicked",
                "the prewarm publisher panicked"
            );
        }
    }
}

/// Spawn the publication thread with owned copies of everything it needs.
#[must_use]
pub(super) fn spawn_publisher(
    config: &ObserverConfig,
    counters: Arc<Mutex<Counters>>,
    baseline: ArtefactSample,
    identity: RunIdentity,
) -> Publisher {
    let record_path = config.record_path.clone();
    let target_dir = config.target_dir.clone();
    let artefact_limits = config.artefact_limits;
    let publish_interval = config.publish_interval;
    let heartbeat_interval = config.heartbeat_interval;
    let (stop, stop_rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        publish_loop(
            PublishState {
                record_path,
                target_dir,
                artefact_limits,
                counters,
                baseline,
                identity,
                publish_interval,
                heartbeat_interval,
            },
            stop_rx,
        );
    });
    Publisher { stop, handle }
}

/// State the publication thread needs for each running record.
struct PublishState {
    /// Where to publish, or `None` to publish nothing.
    record_path: Option<Utf8PathBuf>,
    /// The shared target whose `deps` directories are sampled.
    target_dir: Utf8PathBuf,
    /// Limits for one artefact sample.
    artefact_limits: ArtefactLimits,
    /// Counters shared with both reader threads.
    counters: Arc<Mutex<Counters>>,
    /// Artefact sample taken before the child started.
    baseline: ArtefactSample,
    /// Identity of the observed run.
    identity: RunIdentity,
    /// How often a running record is published.
    publish_interval: Duration,
    /// How often a structured heartbeat is traced.
    heartbeat_interval: Duration,
}

impl PublishState {
    /// Publish one running record, best-effort.
    fn publish_running(&self) {
        let Some(path) = self.record_path.as_deref() else {
            return;
        };
        let Ok(now) = unix_seconds() else {
            return;
        };
        let observed = sample(&self.target_dir, self.artefact_limits);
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
            // A running record has no read error to report; the streams are
            // still open, so its classification stays provisional.
            &evidence(*lock(&self.counters), self.baseline, observed, true),
        );
        if publish_record(path, &record).is_err() {
            tracing::warn!(
                failure_kind = "record_publication",
                "could not publish the running prewarm record"
            );
        }
    }

    /// Trace the bounded counters so a live run leaves a heartbeat.
    fn heartbeat(&self) {
        let counters = *lock(&self.counters);
        tracing::info!(
            admission_wait_events = counters.admission_wait_events,
            peak_queue_depth = ?counters.peak_queue_depth,
            package_cache_lock_waits = counters.package_cache_lock_waits,
            compiling_lines = counters.compiling_lines,
            oversized_lines = counters.oversized_lines,
            "kani prewarm observation heartbeat",
        );
    }
}

/// Publish running records until the observer stops the loop.
fn publish_loop(state: PublishState, stop: Receiver<()>) {
    let mut last_heartbeat = Instant::now();
    loop {
        match stop.recv_timeout(state.publish_interval) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                state.publish_running();
                if last_heartbeat.elapsed() >= state.heartbeat_interval {
                    last_heartbeat = Instant::now();
                    state.heartbeat();
                }
            }
        }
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
    let observed = sample(
        &observation.config.target_dir,
        observation.config.artefact_limits,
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
            complete: baseline.complete && observed.complete,
        },
        output_complete,
    }
}

/// Publish the finished record, best-effort.
pub(super) fn publish_final(path: Option<&Utf8Path>, record: &Record) {
    if let Some(path) = path
        && publish_record(path, record).is_err()
    {
        tracing::warn!(
            failure_kind = "record_publication",
            "could not publish the finished prewarm record"
        );
    }
}

/// Print one bounded summary line to standard error.
///
/// No tracing subscriber is installed in the test process, so tracing alone
/// would be invisible. The record is the durable channel; this line is what a
/// reader sees in a failing test's captured output. It carries no path or
/// child output.
pub(super) fn print_summary(record: &Record) {
    let phase = record.phase.as_str();
    let outcome = record.outcome.map_or("none", Outcome::as_str);
    let classification = record.classification.as_str();
    let admission = record.admission_wait_events;
    let peak = record
        .peak_queue_depth
        .map_or_else(|| "unknown".to_owned(), |depth| depth.to_string());
    let lock_waits = record.package_cache_lock_waits;
    let compiling = record.compiling_lines;
    let oversized = record.oversized_lines;
    let baseline = record.artefacts_baseline;
    let observed = record.artefacts_observed;
    let completed = record.artefacts_completed;
    let complete = record.artefacts_complete;
    let elapsed = record.elapsed_seconds;
    let exit = record
        .exit_status
        .map_or_else(|| "none".to_owned(), |code| code.to_string());
    let line = format!(
        "prewarm-observer: phase={phase} outcome={outcome} \
         classification={classification} admission_waits={admission} \
         peak_queue_depth={peak} lock_waits={lock_waits} \
         compiling_lines={compiling} oversized_lines={oversized} \
         artefacts_baseline={baseline} artefacts_observed={observed} \
         artefacts_completed={completed} artefacts_complete={complete} \
         elapsed_seconds={elapsed} exit_status={exit}"
    );
    let mut stderr = io::stderr().lock();
    drop(writeln!(stderr, "{line}"));
}

/// Join the drained streams into the failure text `compile_kani_tree` returns.
#[must_use]
pub(super) fn failure_text(stdout: &Mutex<StreamCapture>, stderr: &Mutex<StreamCapture>) -> String {
    let stdout_guard = lock(stdout);
    let stderr_guard = lock(stderr);
    let mut text = failure_output(stdout_guard.retained(), stderr_guard.retained());
    if stdout_guard.retained_truncated() || stderr_guard.retained_truncated() {
        text.push_str("\n[prewarm observer: retained output was truncated at its size cap]");
    }
    text
}
