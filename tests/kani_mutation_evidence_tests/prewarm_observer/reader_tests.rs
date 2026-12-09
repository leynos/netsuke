//! Fast tests for the stream readers, shared health, and the EOF deadline.

use std::io;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};

use super::capture::{Counters, MAX_LINE_BYTES, StreamCapture, StreamOutcome, drain_stream};
use super::config::lock;
use super::readers::{StreamState, wait_for_eof};

/// A reader that yields its bytes and then fails.
struct FailingReader {
    /// Bytes delivered before the error.
    data: Vec<u8>,
    /// Whether the data has been delivered.
    sent: bool,
}

impl io::Read for FailingReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.sent {
            return Err(io::Error::other("forced read error"));
        }
        self.sent = true;
        let count = self.data.len().min(buffer.len());
        if let (Some(destination), Some(source)) = (buffer.get_mut(..count), self.data.get(..count))
        {
            destination.copy_from_slice(source);
        }
        Ok(count)
    }
}

#[test]
fn a_read_error_marks_the_stream_incomplete() -> Result<()> {
    let capture = Mutex::new(StreamCapture::new());
    let counters = Mutex::new(Counters::default());
    let read_error = AtomicBool::new(false);
    let (done_tx, done) = mpsc::channel();
    let reader = FailingReader {
        data: b"Compiling x\n".to_vec(),
        sent: false,
    };

    drain_stream(reader, &capture, &counters, &read_error, &done_tx);

    ensure!(
        read_error.load(Ordering::Relaxed),
        "a read error must mark the stream incomplete"
    );
    ensure!(
        matches!(done.try_recv(), Ok(StreamOutcome::ReadError)),
        "a read error must be reported rather than read as EOF"
    );
    Ok(())
}

#[test]
fn an_overlong_line_marks_the_stream_incomplete() -> Result<()> {
    let state = StreamState::new();
    ensure!(state.is_complete(), "a fresh stream is complete");

    let oversized = vec![b'x'; MAX_LINE_BYTES.saturating_add(1)];
    lock(&state.stdout).absorb(&oversized, |_| {});

    ensure!(
        !state.is_complete(),
        "an overlong discarded line must make the stream incomplete"
    );
    Ok(())
}

#[test]
fn a_read_error_makes_the_shared_state_incomplete() -> Result<()> {
    let state = StreamState::new();
    state.read_error.store(true, Ordering::Relaxed);
    ensure!(
        !state.is_complete(),
        "the shared read-error flag must make the stream incomplete"
    );
    Ok(())
}

#[test]
fn two_clean_eofs_complete_the_wait() -> Result<()> {
    let (done_tx, done) = mpsc::channel();
    done_tx
        .send(StreamOutcome::Eof)
        .expect("the test receiver accepts the first outcome");
    done_tx
        .send(StreamOutcome::Eof)
        .expect("the test receiver accepts the second outcome");

    ensure!(
        wait_for_eof(&done, Duration::from_secs(1), Instant::now),
        "two clean EOFs must complete the wait"
    );
    Ok(())
}

#[test]
fn an_expired_budget_fails_the_wait() -> Result<()> {
    let (_done_tx, done) = mpsc::channel();

    ensure!(
        !wait_for_eof(&done, Duration::ZERO, Instant::now),
        "an exhausted budget must not report a complete stream"
    );
    Ok(())
}

#[test]
fn a_read_error_fails_the_wait() -> Result<()> {
    let (done_tx, done) = mpsc::channel();
    done_tx
        .send(StreamOutcome::Eof)
        .expect("the test receiver accepts the clean outcome");
    done_tx
        .send(StreamOutcome::ReadError)
        .expect("the test receiver accepts the error outcome");

    ensure!(
        !wait_for_eof(&done, Duration::from_secs(1), Instant::now),
        "a read error must not report a complete stream"
    );
    Ok(())
}
