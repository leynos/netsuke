//! Render the bounded human-readable summary of one record.
//!
//! This unit is rendering only. It reads a finished record and writes one line
//! to standard error; it decides nothing about classification or persistence.

use std::io::{self, Write};

use super::record::{Outcome, Record};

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
