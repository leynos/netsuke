//! Tests for the bounded stderr warning channel.
//!
//! A warning is only useful if a reader sees it after Nextest has reclaimed
//! the test's own output, so these tests pin the single-line shape and drive a
//! real final-publication failure through the same rendering the observer uses.

use std::sync::atomic::AtomicU64;

use anyhow::{Result, ensure};
use camino::Utf8Path;

use super::persist::publish;
use super::recognise::Counters;
use super::record::{ArtefactCounts, Evidence, Phase, Record, RecordContext};
use super::warn::write_warning;

#[test]
fn a_long_warning_is_one_bounded_line() -> Result<()> {
    let detail = format!("first line\nsecond line {}", "x".repeat(400));
    let mut buffer = Vec::new();

    write_warning(&mut buffer, "record_publication", &detail)?;

    let line = String::from_utf8(buffer)?;
    ensure!(
        line.starts_with("prewarm-observer-warning: failure_kind=record_publication error="),
        "the warning must name its failure kind, got {line:?}"
    );
    ensure!(
        !line.trim_end().contains('\n'),
        "the warning must be a single line, got {line:?}"
    );
    let (_, error_text) = line
        .trim_end()
        .split_once("error=")
        .expect("the rendered warning carries an error field");
    ensure!(
        error_text.chars().count() <= 201,
        "the error text must be bounded, got {} characters",
        error_text.chars().count()
    );
    Ok(())
}

#[test]
fn a_failed_final_publication_produces_a_visible_warning() -> Result<()> {
    let record = Record::new(
        RecordContext {
            pid: 7,
            started_unix_seconds: 10,
            updated_unix_seconds: 20,
            elapsed_seconds: 10,
            exit_status: None,
        },
        Phase::Running,
        None,
        &Evidence {
            counters: Counters::default(),
            artefacts: ArtefactCounts::default(),
            output_complete: true,
        },
    );
    let path = Utf8Path::new("/nonexistent-prewarm-directory/record.json");
    let sequence = AtomicU64::new(0);

    let error = publish(path, &record, &sequence)
        .expect_err("a record directory that does not exist must fail publication");
    let mut buffer = Vec::new();
    write_warning(&mut buffer, "record_publication", &error.to_string())?;

    let line = String::from_utf8(buffer)?;
    ensure!(
        line.contains("failure_kind=record_publication"),
        "the publication failure must be visible, got {line:?}"
    );
    ensure!(
        line.contains("open record directory"),
        "the warning must carry the failing operation, got {line:?}"
    );
    Ok(())
}
