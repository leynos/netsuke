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
//! names, or paths. Classification is observational. A run with no completed
//! artefact and at least one observed admission wait is `admission-starved`;
//! a run with a completed artefact or a `Compiling` line is `compiling`; an
//! incomplete sample is `unknown`, never starvation.
//!
//! The observer installs no deadline and signals no process group. The 900 s
//! allowance belongs to Nextest, and the observer's job is to say what the
//! run was doing when that allowance expired.

mod artefacts;
mod capture;
mod config;
mod record;
mod report;

#[cfg(test)]
mod io_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod tests;

pub(super) use self::config::{ObserverConfig, record_path_from_env};
pub(super) use self::record::RECORD_PATH_ENV;

use std::io;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use self::artefacts::sample;
use self::capture::{Counters, StreamCapture, StreamOutcome, drain_stream};
use self::config::{RunIdentity, unix_seconds};
use self::report::{
    FinalObservation, failure_text, final_record, print_summary, publish_final, spawn_publisher,
};

/// Run `command` under observation and return its failure text on failure.
///
/// Returns `Ok(None)` when the child exits zero and `Ok(Some(text))` when it
/// exits non-zero, matching `compile_kani_tree`: the caller reports the same
/// failure it always has. A spawn or wait error is returned as an error.
///
/// The child's two pipes are drained on their own threads so neither can fill
/// and stall Cargo. A record is published every `publish_interval` while the
/// child runs, and a final `finished` record is published after it exits. The
/// final record is best-effort: the compile verdict is still reported if the
/// evidence file cannot be written, and the parent summary then reports
/// `unavailable`.
///
/// # Errors
///
/// Returns an error if the child cannot be spawned or waited for, or if the
/// system clock cannot be read before the run starts.
pub(super) fn run_observed(
    command: &mut Command,
    config: &ObserverConfig,
) -> Result<Option<String>> {
    let baseline = sample(&config.target_dir, config.artefact_limits);
    let counters = Arc::new(Mutex::new(Counters::default()));
    let stdout_capture = Arc::new(Mutex::new(StreamCapture::new()));
    let stderr_capture = Arc::new(Mutex::new(StreamCapture::new()));
    let started = unix_seconds().context("read the clock before the observed compile")?;
    let mut child = spawn_child(command)?;
    let identity = RunIdentity {
        pid: child.id(),
        started_unix_seconds: started,
    };
    let readers = spawn_readers(&mut child, &counters, &stdout_capture, &stderr_capture)?;
    let publisher = spawn_publisher(config, Arc::clone(&counters), baseline, identity);
    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => {
            publisher.stop();
            return Err(error).context("wait for the observed Kani compile");
        }
    };
    let updated = match unix_seconds() {
        Ok(updated) => updated,
        Err(error) => {
            publisher.stop();
            return Err(error);
        }
    };
    publisher.stop();
    let output_complete = readers.finish(config.eof_wait);
    let succeeded = status.success();
    let record = final_record(&FinalObservation {
        config,
        counters: &counters,
        baseline,
        identity,
        status,
        updated_unix_seconds: updated,
        output_complete,
    });
    publish_final(config.record_path.as_deref(), &record);
    print_summary(&record);
    if succeeded {
        Ok(None)
    } else {
        Ok(Some(failure_text(&stdout_capture, &stderr_capture)))
    }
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

/// Handles for the two stream readers and their completion channel.
struct Readers {
    /// The stdout reader.
    stdout: thread::JoinHandle<()>,
    /// The stderr reader.
    stderr: thread::JoinHandle<()>,
    /// One outcome per reader.
    done: Receiver<StreamOutcome>,
}

impl Readers {
    /// Wait for both readers within `budget`, or detach them.
    ///
    /// Returns whether both streams reached EOF without a read error. A false
    /// result means output could be missing, so a classifier must not read
    /// the absence of progress as evidence.
    fn finish(self, budget: Duration) -> bool {
        let complete = wait_for_eof(&self.done, budget);
        if complete {
            join_reader(self.stdout);
            join_reader(self.stderr);
        } else {
            // A grandchild may be holding a pipe open. Detaching the readers
            // keeps the observer from hanging on it; the process exits after
            // this test.
            drop(self.stdout);
            drop(self.stderr);
        }
        complete
    }
}

/// Spawn both stream readers over the child's piped output.
fn spawn_readers(
    child: &mut Child,
    counters: &Arc<Mutex<Counters>>,
    stdout_capture: &Arc<Mutex<StreamCapture>>,
    stderr_capture: &Arc<Mutex<StreamCapture>>,
) -> Result<Readers> {
    let stdout_pipe = child
        .stdout
        .take()
        .context("the observed child's stdout was not piped")?;
    let stderr_pipe = child
        .stderr
        .take()
        .context("the observed child's stderr was not piped")?;
    let (done_tx, done) = mpsc::channel();
    let stdout = spawn_reader(
        stdout_pipe,
        Arc::clone(stdout_capture),
        Arc::clone(counters),
        done_tx.clone(),
    );
    let stderr = spawn_reader(
        stderr_pipe,
        Arc::clone(stderr_capture),
        Arc::clone(counters),
        done_tx,
    );
    Ok(Readers {
        stdout,
        stderr,
        done,
    })
}

/// Spawn one stream reader that reports completion on `done`.
#[must_use]
fn spawn_reader(
    reader: impl io::Read + Send + 'static,
    capture: Arc<Mutex<StreamCapture>>,
    counters: Arc<Mutex<Counters>>,
    done: mpsc::Sender<StreamOutcome>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || drain_stream(reader, &capture, &counters, &done))
}

/// Wait for both readers to report a clean EOF, or for the budget to expire.
///
/// A read error or a timeout returns `false`, because either means a stream's
/// output may be incomplete.
#[must_use]
fn wait_for_eof(done: &Receiver<StreamOutcome>, budget: Duration) -> bool {
    let deadline = Instant::now() + budget;
    let mut clean = 0_u8;
    while clean < 2 {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return false;
        }
        match done.recv_timeout(remaining) {
            Ok(StreamOutcome::Eof) => clean = clean.saturating_add(1),
            Ok(StreamOutcome::ReadError) | Err(_) => return false,
        }
    }
    true
}

/// Join a finished reader, warning rather than propagating a panic.
fn join_reader(handle: thread::JoinHandle<()>) {
    if handle.join().is_err() {
        tracing::warn!(
            failure_kind = "reader_panicked",
            "a prewarm output reader panicked"
        );
    }
}
