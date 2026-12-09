//! Bounded execution with a process group and a per-stream output cap.
//!
//! The mutation-selection evidence starts Cargo, which starts `rustc`. A
//! timeout that kills only the direct child leaves the compiler running and
//! holding the pipe it writes to. The child becomes its own process group here,
//! so a timeout or an output overflow signals the whole group. The cap keeps a
//! runaway tool from filling memory while the caller waits for a deadline it
//! will never reach.

use std::{
    io::{self, Read},
    process::{Child, Command, ExitStatus, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

/// How often a running child is checked against its deadline and overflow.
const POLL_INTERVAL: Duration = Duration::from_millis(25);

/// The read size used to drain a child pipe.
const CHUNK: usize = 64 * 1024;

/// Run `command` to completion, capped per stream and bounded by `deadline`.
///
/// On Unix the child is placed in its own process group, and a timeout or an
/// output overflow kills that whole group, so compiler grandchildren do not
/// outlive the probe. On other platforms only the direct child is killed.
///
/// # Errors
///
/// Returns an error when the child cannot be started or waited on, when either
/// stream exceeds `stream_limit` bytes, or, with kind [`io::ErrorKind::TimedOut`],
/// when the child or its output outlives `deadline`. The child is killed and
/// reaped before the timeout is reported.
pub fn output_within_limited(
    command: &mut Command,
    deadline: Duration,
    stream_limit: usize,
) -> io::Result<Output> {
    let clock = Clock::new(deadline);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let identifier = child.id();
    let overflow = Arc::new(AtomicBool::new(false));
    let stdout_reader = drain_capped(child.stdout.take(), stream_limit, Arc::clone(&overflow));
    let stderr_reader = drain_capped(child.stderr.take(), stream_limit, Arc::clone(&overflow));

    let status = wait_bounded(&mut child, identifier, &clock, &overflow)?;
    let stdout = collect_bounded(&stdout_reader, identifier, &clock)?;
    let stderr = collect_bounded(&stderr_reader, identifier, &clock)?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// A start instant and the allowance it began with.
struct Clock {
    /// When the child was started.
    started: Instant,
    /// The total allowance.
    deadline: Duration,
}

impl Clock {
    /// Start a clock at the current instant.
    fn new(deadline: Duration) -> Self {
        Self {
            started: Instant::now(),
            deadline,
        }
    }

    /// Time elapsed since the clock started.
    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// What remains of the allowance.
    fn remaining(&self) -> Duration {
        self.deadline.saturating_sub(self.elapsed())
    }
}

/// Wait for `child`, terminating its group at the deadline or on overflow.
fn wait_bounded(
    child: &mut Child,
    identifier: u32,
    clock: &Clock,
    overflow: &AtomicBool,
) -> io::Result<ExitStatus> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if overflow.load(Ordering::Relaxed) {
            terminate(child, identifier)?;
            return Err(stream_overflow());
        }
        if clock.elapsed() >= clock.deadline {
            terminate(child, identifier)?;
            return Err(timed_out(clock.deadline));
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Kill the child's process group and reap the direct child.
fn terminate(child: &mut Child, identifier: u32) -> io::Result<()> {
    cleanup_group(identifier);
    match child.kill() {
        Ok(()) => {}
        // Unix reports an already-exited child as an invalid input; there is
        // then nothing left to kill, and `wait` still reaps it.
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => {}
        Err(error) => return Err(error),
    }
    child.wait().map(|_| ())
}

/// Signal the child's process group, where the platform supports it.
#[cfg(unix)]
fn cleanup_group(identifier: u32) {
    signal_group(identifier);
}

/// Signal the child's process group, where the platform supports it.
///
/// No portable process-group operation is available to the test crate on this
/// platform; the direct child is killed separately. The function stays `const`
/// because it has no work to do here, which also keeps it lint-clean.
#[cfg(not(unix))]
const fn cleanup_group(_identifier: u32) {}

/// Signal the process group led by `identifier`, if it still exists.
///
/// `killpg` takes the positive process-group identifier and applies the
/// negative encoding itself; passing an already-negated pid would signal only
/// that one process.
#[cfg(unix)]
fn signal_group(identifier: u32) {
    use nix::{
        sys::signal::{Signal, killpg},
        unistd::Pid,
    };

    let Ok(process) = i32::try_from(identifier) else {
        return;
    };
    // A `killpg` failure is not an error here: `ESRCH` means the group has
    // already exited, and any other failure is still covered by the direct
    // `Child::kill` in `terminate`.
    killpg(Pid::from_raw(process), Signal::SIGKILL).ok();
}

/// Read a child pipe to its end on a thread of its own, refusing an oversized stream.
fn drain_capped<R: Read + Send + 'static>(
    pipe: Option<R>,
    limit: usize,
    overflow: Arc<AtomicBool>,
) -> Receiver<io::Result<Vec<u8>>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let outcome = pipe.map_or_else(
            || Ok(Vec::new()),
            |mut reader| read_capped(&mut reader, limit, &overflow),
        );
        sender.send(outcome).ok();
    });
    receiver
}

/// Read `reader` completely, or fail once it would pass `limit` bytes.
fn read_capped<R: Read>(
    reader: &mut R,
    limit: usize,
    overflow: &AtomicBool,
) -> io::Result<Vec<u8>> {
    let mut collected = Vec::new();
    // Heap-allocated because a 64 KiB stack array trips
    // `clippy::large_stack_arrays`; one buffer per reader thread.
    let mut buffer = vec![0_u8; CHUNK];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok(collected);
        }
        let next = collected.len().checked_add(read).ok_or_else(|| {
            overflow.store(true, Ordering::Relaxed);
            stream_overflow()
        })?;
        if next > limit {
            overflow.store(true, Ordering::Relaxed);
            return Err(stream_overflow());
        }
        let filled = buffer
            .get(..read)
            .ok_or_else(|| io::Error::other("the pipe reported more bytes than it filled"))?;
        collected.extend_from_slice(filled);
    }
}

/// Take a drained pipe's bytes within what remains of the deadline.
fn collect_bounded(
    reader: &Receiver<io::Result<Vec<u8>>>,
    identifier: u32,
    clock: &Clock,
) -> io::Result<Vec<u8>> {
    let outcome = match reader.recv_timeout(clock.remaining()) {
        Ok(outcome) => outcome,
        Err(RecvTimeoutError::Timeout) => Err(timed_out(clock.deadline)),
        Err(RecvTimeoutError::Disconnected) => {
            Err(io::Error::other("a pipe reader thread panicked"))
        }
    };
    if outcome.is_err() {
        // The direct child may have exited while a descendant still holds the
        // pipe open, and an oversized stream leaves the reader abandoned; the
        // group signal releases both.
        cleanup_group(identifier);
    }
    outcome
}

/// The error for a stream that passed its byte budget.
fn stream_overflow() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the child wrote more output than the probe's byte budget allows",
    )
}

/// The error for a child, or its output, still open at the deadline.
fn timed_out(deadline: Duration) -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        format!("the child did not finish within {deadline:?}"),
    )
}

#[cfg(all(test, unix))]
mod tests {
    //! The cap fails a chatty child, and a timeout reaches its descendants.

    use std::time::Instant;

    use super::{output_within_limited, timed_out};
    use std::process::Command;

    #[test]
    fn a_stream_past_the_limit_is_reported_and_the_child_is_reaped() {
        let mut command = Command::new("sh");
        command.args(["-c", "head -c 4096 /dev/zero"]);

        let started = Instant::now();
        let outcome = output_within_limited(&mut command, std::time::Duration::from_secs(20), 1024);

        assert!(
            matches!(&outcome, Err(error) if error.kind() == std::io::ErrorKind::InvalidData),
            "a stream over its budget must fail with InvalidData, got {outcome:?}"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "the overflow must end the wait rather than run to the deadline"
        );
    }

    #[test]
    fn a_timeout_kills_the_process_group_and_its_grandchild() {
        use nix::{
            sys::signal::{Signal, kill},
            unistd::Pid,
        };

        let temp = tempfile::tempdir().expect("temp dir");
        let pid_file = temp.path().join("pid");
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg("sleep 30 & echo $! > \"$1\"; wait")
            .arg("sh")
            .arg(&pid_file);

        let outcome = output_within_limited(&mut command, std::time::Duration::from_secs(2), 1024);

        assert!(
            matches!(&outcome, Err(error) if error.kind() == std::io::ErrorKind::TimedOut),
            "a child past its deadline must fail with TimedOut, got {outcome:?}"
        );
        let read = cap_std::fs::Dir::open_ambient_dir(temp.path(), cap_std::ambient_authority())
            .and_then(|dir| dir.read_to_string("pid"))
            .expect("the shell recorded its background child");
        let identifier: i32 = read.trim().parse().expect("the pid is numeric");
        let target = Pid::from_raw(identifier);
        let mut gone = false;
        for _ in 0..200 {
            if kill(target, None::<Signal>).is_err() {
                gone = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(
            gone,
            "the background child {identifier} must be killed with the process group"
        );
    }

    #[test]
    fn the_timeout_error_names_the_deadline() {
        let error = timed_out(std::time::Duration::from_secs(7));
        assert!(
            error.to_string().contains("7s"),
            "the timeout must name its duration: {error}"
        );
    }
}
