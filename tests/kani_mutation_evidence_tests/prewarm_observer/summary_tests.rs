//! Fast tests for the summary renderer and its writer seam.

use std::io::{self, Write};

use anyhow::{Result, ensure};

use super::recognise::Counters;
use super::record::{ArtefactCounts, Evidence, Phase, Record, RecordContext};
use super::summary::{render_summary, write_summary};

/// A running record with no progress.
fn sample_record() -> Record {
    let context = RecordContext {
        pid: 1,
        started_unix_seconds: 0,
        updated_unix_seconds: 1,
        elapsed_seconds: 1,
        exit_status: None,
    };
    let evidence = Evidence {
        counters: Counters::default(),
        artefacts: ArtefactCounts {
            complete: true,
            ..ArtefactCounts::default()
        },
        output_complete: true,
    };
    Record::new(context, Phase::Running, None, &evidence)
}

#[test]
fn the_summary_renders_its_fields() -> Result<()> {
    let line = render_summary(&sample_record());

    ensure!(
        line.contains("prewarm-observer: phase=running"),
        "the rendered line must name the phase, got {line:?}"
    );
    ensure!(
        line.contains("classification=no-progress-observed"),
        "the rendered line must name the classification, got {line:?}"
    );
    Ok(())
}

#[test]
fn the_summary_writes_to_the_supplied_writer() -> Result<()> {
    let mut buffer = Vec::new();

    write_summary(&mut buffer, &sample_record())?;

    ensure!(
        String::from_utf8(buffer)?.contains("prewarm-observer:"),
        "the writer must receive the rendered line"
    );
    Ok(())
}

#[test]
fn a_failing_writer_returns_its_error() {
    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("forced write error"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    assert!(
        write_summary(&mut FailingWriter, &sample_record()).is_err(),
        "a failing writer must surface its error"
    );
}
