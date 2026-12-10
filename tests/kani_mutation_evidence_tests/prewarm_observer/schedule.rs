//! Schedule running-record publication on a background thread.
//!
//! The scheduler owns the thread, its stop channel, and the publication and
//! heartbeat cadences. It is also the place that decides a running-publication
//! failure is a warning rather than fatal: the observation must continue, and
//! the final record and the parent summary report what evidence remains.
//!
//! The final publication is not scheduled here. The caller performs it after
//! the child exits and can inspect its error, so the last write's fallibility
//! stays visible outside the thread.

use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::artefacts::ArtefactSample;
use super::config::{ObserverConfig, RunIdentity, lock};
use super::heartbeat::Heartbeat;
use super::publish::RecordPublisher;
use super::readers::StreamState;
use super::recognise::Counters;
use super::record::Record;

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
            super::warn::warn_message(
                "publisher_stopped",
                "the prewarm publisher had already stopped",
            );
        }
        if self.handle.join().is_err() {
            super::warn::warn_message("publisher_panicked", "the prewarm publisher panicked");
        }
    }
}

/// Everything the publication thread needs besides the configuration.
pub(super) struct PublicationInputs {
    /// Counters shared with both reader threads.
    pub(super) counters: Arc<Mutex<Counters>>,
    /// Artefact sample taken before the child started.
    pub(super) baseline: ArtefactSample,
    /// Identity of the observed run.
    pub(super) identity: RunIdentity,
    /// The live stream health the publisher consults.
    pub(super) streams: StreamState,
}

/// Spawn the publication thread with owned copies of everything it needs.
#[must_use]
pub(super) fn spawn_publisher(config: &ObserverConfig, inputs: PublicationInputs) -> Publisher {
    let PublicationInputs {
        counters,
        baseline,
        identity,
        streams,
    } = inputs;
    let publisher = RecordPublisher::new(config, baseline, identity);
    let publish_interval = config.publish_interval;
    let heartbeat = Heartbeat::new(config.heartbeat_interval, config.monotonic);
    let (stop, stop_rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        let mut state = PublishState {
            publisher,
            counters,
            publish_interval,
            heartbeat,
            streams,
        };
        publish_loop(&mut state, &stop_rx);
    });
    Publisher { stop, handle }
}

/// State the publication thread needs for each running record.
struct PublishState {
    /// Persists running records.
    publisher: RecordPublisher,
    /// Counters shared with both reader threads.
    counters: Arc<Mutex<Counters>>,
    /// How often a running record is published.
    publish_interval: Duration,
    /// Heartbeat cadence and the last event time.
    heartbeat: Heartbeat,
    /// Live stream health, so a running record can report a known gap.
    streams: StreamState,
}

impl PublishState {
    /// Publish one running record, reporting a failure without stopping.
    ///
    /// A missing record path disables only running-record publication; the
    /// due heartbeat still samples, because it remains a visible liveness
    /// channel without a record.
    fn publish_running(&self) {
        if !self.publisher.is_publishing() {
            return;
        }
        let (counters, output_complete) = snapshot_inputs(&self.counters, &self.streams);
        let Some(record) = self.record_with_fresh_sample(counters, output_complete) else {
            return;
        };
        if let Err(error) = self.publisher.publish_record(&record) {
            super::warn_stderr("record_publication", &error);
        }
    }

    /// Build a running record, falling back to an incomplete sample.
    ///
    /// A sampling error is warned about once here and the record is still
    /// built with an incomplete sample, so the classifier cannot read absence
    /// from a target it could not open.
    fn record_with_fresh_sample(
        &self,
        counters: Counters,
        output_complete: bool,
    ) -> Option<Record> {
        match self.publisher.running_record(counters, output_complete) {
            Ok(record) => Some(record),
            Err(error) => {
                super::warn_stderr("running_record", &error);
                match self
                    .publisher
                    .running_record_incomplete(counters, output_complete)
                {
                    Ok(record) => Some(record),
                    Err(fallback_error) => {
                        super::warn_stderr("running_record", &fallback_error);
                        None
                    }
                }
            }
        }
    }

    /// Emit the bounded heartbeat from a fresh running record.
    fn heartbeat(&mut self) {
        self.heartbeat_with(&mut io::stderr().lock());
    }

    /// Emit the heartbeat to `writer` when the cadence is due.
    ///
    /// The cadence is checked first, so the artefact sample and counter
    /// snapshot are taken only when the event will actually be emitted. A
    /// supplied writer keeps that ordering testable without capturing stderr.
    pub(super) fn heartbeat_with(&mut self, writer: &mut impl Write) {
        let Some(now) = self.heartbeat.due() else {
            return;
        };
        let (counters, output_complete) = snapshot_inputs(&self.counters, &self.streams);
        if let Some(record) = self.record_with_fresh_sample(counters, output_complete) {
            self.heartbeat.emit_to(writer, &record, now);
        }
    }
}

/// Snapshot the counters first and then the stream health.
///
/// Reading the health last means a gap that appears between the two reads is
/// observed, so the record cannot combine stale healthy state with newer
/// counters.
#[must_use]
pub(super) fn snapshot_inputs(
    counters: &Mutex<Counters>,
    streams: &StreamState,
) -> (Counters, bool) {
    snapshot_inputs_with(counters, streams, || {})
}

/// Snapshot with a hook between the counter read and the health read.
pub(super) fn snapshot_inputs_with<F: FnOnce()>(
    counters: &Mutex<Counters>,
    streams: &StreamState,
    between: F,
) -> (Counters, bool) {
    let snapshot = *lock(counters);
    between();
    let output_complete = streams.is_complete();
    (snapshot, output_complete)
}

/// Publish running records until the observer stops the loop.
fn publish_loop(state: &mut PublishState, stop: &Receiver<()>) {
    loop {
        match stop.recv_timeout(state.publish_interval) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                state.publish_running();
                state.heartbeat();
            }
        }
    }
}

#[cfg(test)]
#[path = "schedule_inner_tests.rs"]
mod inner_tests;
