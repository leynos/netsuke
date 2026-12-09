//! Render and write the bounded human-readable summary of one record.
//!
//! Rendering is pure and produces the line; a thin writer accepts any
//! [`Write`] so the formatting can be tested directly and a write failure stays
//! visible to the caller.

use std::io::{self, Write};

use super::record::{Outcome, Record};

/// Render the bounded summary line for `record`.
#[must_use]
pub(super) fn render_summary(record: &Record) -> String {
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
    format!(
        "prewarm-observer: phase={phase} outcome={outcome} \
         classification={classification} admission_waits={admission} \
         peak_queue_depth={peak} lock_waits={lock_waits} \
         compiling_lines={compiling} oversized_lines={oversized} \
         artefacts_baseline={baseline} artefacts_observed={observed} \
         artefacts_completed={completed} artefacts_complete={complete} \
         elapsed_seconds={elapsed} exit_status={exit}"
    )
}

/// Write the rendered summary line to `writer`.
///
/// # Errors
///
/// Returns the writer's error when the line cannot be written.
pub(super) fn write_summary(writer: &mut impl Write, record: &Record) -> io::Result<()> {
    writeln!(writer, "{}", render_summary(record))
}

/// Print one bounded summary line to standard error.
///
/// No tracing subscriber is installed in the test process, so tracing alone
/// would be invisible. The record is the durable channel; this line is what a
/// reader sees in a failing test's captured output. It carries no path or
/// child output.
pub(crate) fn print_summary(record: &Record) {
    let mut stderr = io::stderr().lock();
    if let Err(error) = write_summary(&mut stderr, record) {
        tracing::warn!(
            failure_kind = "summary_write",
            error = %error,
            "could not write the prewarm summary"
        );
    }
}
