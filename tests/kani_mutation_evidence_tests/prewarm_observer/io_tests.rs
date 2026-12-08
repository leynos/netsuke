//! Fast tests for the observer's bounded buffers, publication, and child I/O.
//!
//! These run in the ordinary suite, unlike the ignored prewarm they support.
//! They establish that a long line cannot grow the buffer without bound, that
//! publication replaces the record atomically, that artefact sampling reports
//! its own incompleteness, and that both child streams are drained before the
//! failure text is produced.

#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use serde_json::Value;

use super::artefacts::{ArtefactLimits, sample};
use super::capture::{CapturedLine, Counters, MAX_LINE_BYTES, RETAINED_BYTES, StreamCapture};
use super::record::{ArtefactCounts, Evidence, Outcome, Phase, Record, RecordContext, publish};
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
fn read_json(path: &Utf8Path) -> Result<Value> {
    let parent = path.parent().context("record path has a parent")?;
    let name = path.file_name().context("record path has a file name")?;
    let directory = Dir::open_ambient_dir(parent, ambient_authority())?;
    let text = directory.read_to_string(name)?;
    serde_json::from_str(&text).context("record is valid JSON")
}

/// Count the entries beside a record, catching leftover temporary files.
fn entry_count(path: &Utf8Path) -> Result<usize> {
    let parent = path.parent().context("record path has a parent")?;
    let directory = Dir::open_ambient_dir(parent, ambient_authority())?;
    Ok(directory.entries()?.count())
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

#[test]
fn records_are_replaced_atomically() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let directory = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let path = directory.join("record.json");
    let context = RecordContext {
        pid: 1,
        started_unix_seconds: 10,
        updated_unix_seconds: 20,
        elapsed_seconds: 10,
        exit_status: None,
    };
    let evidence = Evidence {
        counters: Counters::default(),
        artefacts: ArtefactCounts {
            baseline: 0,
            observed: 0,
            complete: true,
        },
        output_complete: true,
    };

    let running = Record::new(context, Phase::Running, None, &evidence);
    publish(&path, &running)?;
    let finished = Record::new(
        RecordContext {
            updated_unix_seconds: 30,
            elapsed_seconds: 20,
            ..context
        },
        Phase::Finished,
        Some(Outcome::Success),
        &evidence,
    );
    publish(&path, &finished)?;

    let value = read_json(&path)?;
    ensure!(
        value.get("schema").and_then(Value::as_str) == Some("netsuke.kani-prewarm/1"),
        "the versioned header must be present, got {value}"
    );
    ensure!(
        value.get("phase").and_then(Value::as_str) == Some("finished"),
        "the second publication must replace the first, got {value}"
    );
    ensure!(
        entry_count(&path)? == 1,
        "an atomic publication must leave no temporary file behind"
    );
    Ok(())
}

#[test]
fn artefact_sampling_counts_only_deps_files() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let directory = Dir::open_ambient_dir(root, ambient_authority())?;
    directory.create_dir_all("debug/deps")?;
    directory.create_dir_all("debug/build/out")?;
    directory.write("debug/deps/a.rlib", b"a")?;
    directory.write("debug/deps/b.rmeta", b"b")?;
    directory.write("debug/build/out/generated", b"generated")?;
    directory.write("debug/unrelated", b"unrelated")?;

    let observed = sample(root, ArtefactLimits::DEFAULT);
    ensure!(
        observed.files == 2,
        "only files directly inside deps are artefacts, got {}",
        observed.files
    );
    ensure!(observed.complete, "the whole small tree was sampled");

    let bounded = sample(
        root,
        ArtefactLimits {
            max_entries: 1,
            max_depth: 6,
        },
    );
    ensure!(
        !bounded.complete,
        "a walk stopped at its entry cap must report incompleteness"
    );

    let shallow = sample(
        root,
        ArtefactLimits {
            max_entries: 50_000,
            max_depth: 0,
        },
    );
    ensure!(
        !shallow.complete,
        "a walk that cannot enter a directory must report incompleteness"
    );
    Ok(())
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

    let failure = run_observed(&mut command, &config)?;

    ensure!(
        failure.is_none(),
        "a zero exit must not be reported as a compile failure"
    );
    let value = read_json(&record_path)?;
    ensure!(
        value.get("phase").and_then(Value::as_str) == Some("finished"),
        "the final record must be finished, got {value}"
    );
    ensure!(
        value.get("classification").and_then(Value::as_str) == Some("compiling"),
        "a Compiling line is progress evidence, got {value}"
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
    };

    let failure = run_observed(&mut command, &config)?;

    ensure!(
        failure.is_none(),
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

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        // Name the file explicitly: this module is included by path from the
        // test crate root, so proptest's default source-relative lookup finds
        // no crate root beside it.
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "tests/kani_mutation_evidence_tests/prewarm_observer/io_tests.proptest-regressions",
        ))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn captured_lines_round_trip(
        input in proptest::collection::vec(any::<char>(), 0..128)
            .prop_map(|chars| chars.into_iter().collect::<String>()),
    ) {
        let mut capture = StreamCapture::new();
        let mut lines = Vec::new();
        for chunk in input.as_bytes().chunks(7) {
            capture.absorb(chunk, |line| {
                if let CapturedLine::Line(text) = line {
                    lines.push(text.to_owned());
                }
            });
        }
        capture.finish(|line| {
            if let CapturedLine::Line(text) = line {
                lines.push(text.to_owned());
            }
        });

        let expected = input.strip_suffix('\n').unwrap_or(&input);
        prop_assert_eq!(lines.join("\n"), expected);
    }

    #[test]
    fn an_oversized_line_is_discarded_once(extra in 1_usize..4096) {
        let mut capture = StreamCapture::new();
        let mut lines = 0_usize;
        let mut oversized = 0_usize;
        let input = vec![b'x'; MAX_LINE_BYTES.saturating_add(extra)];
        capture.absorb(&input, |line| match line {
            CapturedLine::Line(_) => lines += 1,
            CapturedLine::Oversized => oversized += 1,
        });
        capture.finish(|line| match line {
            CapturedLine::Line(_) => lines += 1,
            CapturedLine::Oversized => oversized += 1,
        });

        prop_assert_eq!(lines, 0);
        prop_assert_eq!(oversized, 1);
    }
}
