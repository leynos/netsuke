//! Observe the Kani prewarm and publish durable compile-admission evidence.
//!
//! Nextest terminates a test that outlives its allowance by signalling the
//! process group, so a prewarm that writes evidence only on completion loses
//! exactly the runs the evidence is for. This module spawns the unchanged Kani
//! command with both streams piped, drains them concurrently, and atomically
//! replaces a versioned record on a fixed interval. The parent Make recipe
//! reads that record after Nextest returns; see
//! `scripts/kani-prewarm-summary.sh`.
//!
//! The record contains counts and bounded metadata only: no raw output, crate
//! names, or paths. Classification is observational. A run with a completed
//! artefact is `compiling`; a launch with admission waits and no verified
//! completion is `compiling-under-admission-queue`; a run with no progress and
//! at least one observed admission wait is `admission-starved`; an incomplete
//! sample is `unknown`, never starvation.
//!
//! The observer installs no deadline and signals no process group. The 900 s
//! allowance belongs to Nextest, and the observer's job is to say what the
//! run was doing when that allowance expired.
//!
//! Structure, one boundary per unit: `assemble` builds bounded lines,
//! `recognise` counts the admission, lock, and compiling signals, and `drain`
//! reads each stream into both. `artefacts` samples the target, `sampling`
//! preserves its failures, `evidence` assembles records, `persist` writes them
//! atomically, and `publish` orchestrates those three. `record` defines and
//! classifies the evidence. `schedule` owns the publication thread and decides
//! that a running-publication failure is a warning, `heartbeat` writes liveness
//! to stderr, `warn` bounds every failure warning onto that same visible
//! channel, `summary` renders the finished line, and `failure` formats the
//! retained output. `config` injects the clocks and record path. `run_observed`
//! performs the final publication itself so the caller can inspect its error
//! rather than receive a swallowed one.

mod artefacts;
mod assemble;
mod config;
mod drain;
mod evidence;
mod failure;
mod heartbeat;
mod persist;
mod publish;
mod readers;
mod recognise;
mod record;
mod sampling;
mod schedule;
mod summary;
mod warn;

#[cfg(test)]
mod artefact_tests;
#[cfg(test)]
mod counter_tests;
#[cfg(test)]
mod failure_tests;
#[cfg(test)]
mod io_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod publish_tests;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod record_path_tests;
#[cfg(all(test, unix, target_os = "linux"))]
mod round_trip_tests;
#[cfg(test)]
mod schedule_tests;
#[cfg(test)]
mod summary_tests;
#[cfg(all(test, unix))]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod warn_tests;

pub(super) use self::config::{ObserverConfig, record_path_from_env};
pub(super) use self::record::RECORD_PATH_ENV;
pub(super) use self::summary::print_summary;
pub(crate) use self::warn::warn_stderr;

use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};

use self::artefacts::ArtefactSample;
use self::config::RunIdentity;
use self::evidence::{FinalObservation, final_record};
use self::failure::failure_text;
use self::publish::RecordPublisher;
use self::readers::{StreamState, spawn_readers};
use self::recognise::Counters;
use self::record::Record;
use self::sampling::take_sample;
use self::schedule::{PublicationInputs, Publisher, spawn_publisher};

/// The result of one observed compile.
pub(super) struct ObservedRun {
    /// The final record, published when a path was configured.
    pub(super) record: Record,
    /// Failure text when the child exited non-zero.
    pub(super) failure_text: Option<String>,
    /// Why the final publication failed, when it did.
    ///
    /// A failure here is not fatal: the compile verdict and the stderr summary
    /// remain, and the parent summary reports `record=unavailable`.
    pub(super) publication_error: Option<anyhow::Error>,
}

/// Run `command` under observation and return its outcome.
///
/// The caller prints [`ObservedRun::record`] and reports
/// [`ObservedRun::failure_text`] as the compile failure, matching
/// `compile_kani_tree`. A spawn or wait error is returned as an error.
///
/// The child's two pipes are drained on their own threads so neither can fill
/// and stall Cargo. A record is published every `publish_interval` while the
/// child runs, and a final `finished` record is published after it exits. The
/// final publication's error is returned in [`ObservedRun::publication_error`]
/// rather than raised: the compile verdict is still reported when the evidence
/// file cannot be written.
///
/// # Errors
///
/// Returns an error if the child cannot be spawned or waited for, or if the
/// injected clock cannot be read before or after the run.
pub(super) fn run_observed(command: &mut Command, config: &ObserverConfig) -> Result<ObservedRun> {
    let started_at = (config.precise_clock)().context("read the precise start clock")?;
    let started = (config.clock)().context("read the clock before the observed compile")?;
    let baseline = match take_sample(&config.target_dir, config.artefact_limits, started_at) {
        Ok(sample) => sample,
        Err(error) => {
            warn_stderr("artefact_sample", &error);
            ArtefactSample::default()
        }
    };
    let counters = Arc::new(Mutex::new(Counters::default()));
    let streams = StreamState::new();
    let mut child = spawn_child(command)?;
    let identity = RunIdentity {
        pid: child.id(),
        started_unix_seconds: started,
        started_at,
    };
    let readers = spawn_readers(&mut child, &counters, &streams)?;
    let publisher = spawn_publisher(
        config,
        PublicationInputs {
            counters: Arc::clone(&counters),
            baseline,
            identity,
            streams: streams.clone(),
        },
    );
    let status = wait_for_child(&mut child, publisher)?;
    let updated = (config.clock)()?;
    let output_complete = readers.finish(config.eof_wait, config.monotonic);
    let observed = match take_sample(
        &config.target_dir,
        config.artefact_limits,
        identity.started_at,
    ) {
        Ok(sample) => sample,
        Err(error) => {
            warn_stderr("artefact_sample", &error);
            ArtefactSample::default()
        }
    };
    let record = final_record(&FinalObservation {
        counters: &counters,
        baseline,
        observed,
        identity,
        status,
        updated_unix_seconds: updated,
        output_complete,
    });
    let publication_error = RecordPublisher::new(config, baseline, identity)
        .publish_final(&record)
        .err();
    let failure_text = (!status.success()).then(|| failure_text(&streams.stdout, &streams.stderr));
    Ok(ObservedRun {
        record,
        failure_text,
        publication_error,
    })
}

/// Wait for the child, stopping the publisher whichever way the wait ends.
fn wait_for_child(child: &mut Child, publisher: Publisher) -> Result<ExitStatus> {
    let status = child.wait();
    publisher.stop();
    status.context("wait for the observed Kani compile")
}

/// Spawn the child with both streams piped for observation.
fn spawn_child(command: &mut Command) -> Result<Child> {
    command
        // `Command::output`, which the unobserved compile path uses, gives the
        // child a null stdin. Keep that here so observation changes only how
        // the output is read, not what the child can read.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("spawn the observed Kani compile")
}
