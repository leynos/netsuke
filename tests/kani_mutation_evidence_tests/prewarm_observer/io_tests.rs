//! Fast tests for the observer's bounded buffers and child I/O.
//!
//! These run in the ordinary suite, unlike the ignored prewarm they support.
//! They establish that a long line cannot grow the buffer without bound, that
//! both child streams are drained, and that a failure still produces the
//! retained output. Publication and artefact sampling have their own test
//! modules so each boundary is exercised where it lives.

#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use anyhow::{Context, Result, ensure};
#[cfg(unix)]
use camino::Utf8Path;
#[cfg(unix)]
use cap_std::{ambient_authority, fs_utf8::Dir};
#[cfg(unix)]
use serde_json::Value;

#[cfg(unix)]
use super::artefacts::ArtefactLimits;
use super::capture::{CapturedLine, MAX_LINE_BYTES, RETAINED_BYTES, StreamCapture};
#[cfg(unix)]
use super::test_support::FIXED_CLOCK;
#[cfg(unix)]
use super::{ObserverConfig, run_observed};

/// Render one captured line for a compact assertion message.
fn describe(line: &CapturedLine<'_>) -> String {
    match line {
        CapturedLine::Line(text) => format!("line:{text}"),
        CapturedLine::Oversized => "oversized".to_owned(),
    }
}

/// Read a published record as JSON through a capability-scoped handle.
#[cfg(unix)]
fn read_json(path: &Utf8Path) -> Result<Value> {
    let parent = path.parent().context("record path has a parent")?;
    let name = path.file_name().context("record path has a file name")?;
    let directory = Dir::open_ambient_dir(parent, ambient_authority())?;
    let text = directory.read_to_string(name)?;
    serde_json::from_str(&text).context("record is valid JSON")
}

/// A configuration with short intervals so the tests stay fast.
#[cfg(unix)]
const fn test_config(
    record_path: camino::Utf8PathBuf,
    target_dir: camino::Utf8PathBuf,
) -> ObserverConfig {
    ObserverConfig {
        record_path: Some(record_path),
        target_dir,
        publish_interval: Duration::from_millis(10),
        heartbeat_interval: Duration::from_millis(20),
        eof_wait: Duration::from_secs(5),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: FIXED_CLOCK,
        monotonic: Instant::now,
    }
}

#[test]
fn oversized_lines_are_discarded_and_counted() {
    let mut capture = StreamCapture::new();
    let mut lines = Vec::new();
    let oversized = vec![b'x'; MAX_LINE_BYTES.saturating_add(32)];

    capture.absorb(&oversized, |line| {
        lines.push(describe(&line));
    });
    capture.absorb(b"\nCompiling ok\n", |line| {
        lines.push(describe(&line));
    });
    capture.finish(|line| {
        lines.push(describe(&line));
    });

    assert_eq!(
        lines,
        ["oversized", "line:Compiling ok"],
        "the overlong line must be discarded without hiding the next one"
    );
    assert!(
        capture.retained().len() <= RETAINED_BYTES,
        "retained bytes must stay bounded"
    );
}

#[test]
fn split_and_unterminated_lines_are_assembled() {
    let mut capture = StreamCapture::new();
    let mut lines = Vec::new();

    capture.absorb(b"Compil", |line| {
        lines.push(describe(&line));
    });
    capture.absorb(b"ing foo\n[build-limits] x: waiting", |line| {
        lines.push(describe(&line));
    });
    capture.finish(|line| {
        lines.push(describe(&line));
    });

    assert_eq!(
        lines,
        ["line:Compiling foo", "line:[build-limits] x: waiting"],
        "a line split across chunks and a final unterminated line must both survive"
    );
}

#[cfg(unix)]
#[test]
fn a_child_is_drained_on_both_streams() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let record_path = directory.join("record.json");
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "printf 'Compiling a\\n[build-limits] a: waiting for a compile slot (3 ahead, 1s)\\n'; \
         printf 'Blocking waiting for file lock on package cache\\n' >&2; \
         printf 'tail-without-newline'",
    ]);
    let config = test_config(record_path.clone(), directory.join("target"));

    let observed = run_observed(&mut command, &config)?;

    ensure!(
        observed.failure_text.is_none(),
        "a zero exit must not be reported as a compile failure"
    );
    let value = read_json(&record_path)?;
    ensure!(
        value.get("phase").and_then(Value::as_str) == Some("finished"),
        "the final record must be finished, got {value}"
    );
    ensure!(
        value.get("classification").and_then(Value::as_str)
            == Some("compiling-under-admission-queue"),
        "a launch with waits and no completed artefact names the queue, got {value}"
    );
    ensure!(
        value.get("admission_wait_events").and_then(Value::as_u64) == Some(1),
        "the admission line on stdout must be counted, got {value}"
    );
    ensure!(
        value.get("peak_queue_depth").and_then(Value::as_u64) == Some(3),
        "the optional queue depth must be parsed, got {value}"
    );
    ensure!(
        value
            .get("package_cache_lock_waits")
            .and_then(Value::as_u64)
            == Some(1),
        "the lock wait on stderr must be counted, got {value}"
    );
    ensure!(
        value.get("compiling_lines").and_then(Value::as_u64) == Some(1),
        "the Compiling line must be counted, got {value}"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn an_open_grandchild_pipe_makes_the_record_unknown() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let record_path = directory.join("record.json");
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "sleep 2 & printf '[build-limits] a: waiting for a compile slot (3 ahead, 1s)\\n'; exit 0",
    ]);
    let config = ObserverConfig {
        record_path: Some(record_path.clone()),
        target_dir: directory.join("target"),
        publish_interval: Duration::from_millis(10),
        heartbeat_interval: Duration::from_millis(20),
        eof_wait: Duration::from_millis(100),
        artefact_limits: ArtefactLimits::DEFAULT,
        clock: FIXED_CLOCK,
        monotonic: Instant::now,
    };

    let observed = run_observed(&mut command, &config)?;

    ensure!(
        observed.failure_text.is_none(),
        "a zero exit must not be reported as a compile failure"
    );
    let value = read_json(&record_path)?;
    ensure!(
        value.get("classification").and_then(Value::as_str) == Some("unknown"),
        "a pipe held open past the EOF budget must be unknown, got {value}"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_nonzero_exit_returns_failure_text_and_starvation() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let record_path = directory.join("record.json");
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "printf '[build-limits] a: waiting for a compile slot (9 ahead, 1s)\\n' >&2; exit 3",
    ]);
    let config = test_config(record_path.clone(), directory.join("target"));

    let failure = run_observed(&mut command, &config)?
        .failure_text
        .expect("a non-zero exit must report the drained output");

    ensure!(
        failure.contains("waiting for a compile slot"),
        "the retained stderr must carry the admission line, got {failure:?}"
    );
    let value = read_json(&record_path)?;
    ensure!(
        value.get("outcome").and_then(Value::as_str) == Some("failure"),
        "the record must report the child's failure, got {value}"
    );
    ensure!(
        value.get("classification").and_then(Value::as_str) == Some("admission-starved"),
        "one wait, no progress, and a complete sample is starvation, got {value}"
    );
    Ok(())
}
