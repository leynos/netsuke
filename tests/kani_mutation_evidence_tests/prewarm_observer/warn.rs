//! Report observer failures on the channels a reader can actually see.
//!
//! No tracing subscriber is installed in the test process, so a tracing-only
//! warning is invisible in Nextest and Make output. Every failure boundary
//! therefore also writes a bounded, single-line warning to standard error,
//! using the same channel as the finished summary. The rendering is a pure
//! function so the line can be asserted without capturing process stderr.

use std::fmt::Display;
use std::io::{self, Write};

/// Longest error text kept in one warning line.
const MAX_ERROR_CHARS: usize = 200;

/// Write one warning line to standard error and tracing.
///
/// Tracing remains for a configured subscriber; the stderr line is what the
/// parent process sees after Nextest has reclaimed the test's output.
pub(crate) fn warn_stderr(failure_kind: &str, error: &(impl Display + ?Sized)) {
    let detail = error.to_string();
    tracing::warn!(failure_kind, error = %detail, "prewarm observer failure");
    let mut stderr = io::stderr().lock();
    if let Err(write_error) = write_warning(&mut stderr, failure_kind, &detail) {
        tracing::warn!(
            failure_kind = "warning_write",
            error = %write_error,
            "could not write the prewarm warning"
        );
    }
}

/// Write one warning without an error value, to stderr and tracing.
pub(super) fn warn_message(failure_kind: &str, message: &str) {
    tracing::warn!(failure_kind, %message);
    let mut stderr = io::stderr().lock();
    if let Err(error) = write_warning(&mut stderr, failure_kind, message) {
        tracing::warn!(
            failure_kind = "warning_write",
            error = %error,
            "could not write the prewarm warning"
        );
    }
}

/// Render and write one bounded warning line.
///
/// # Errors
///
/// Returns the writer's error when the line cannot be written.
pub(super) fn write_warning(
    writer: &mut impl Write,
    failure_kind: &str,
    detail: &str,
) -> io::Result<()> {
    writeln!(
        writer,
        "prewarm-observer-warning: failure_kind={failure_kind} error={}",
        bounded(detail)
    )
}

/// Bound one detail to a single line of at most [`MAX_ERROR_CHARS`] characters.
fn bounded(detail: &str) -> String {
    let single_line = detail.replace(['\n', '\r'], " ");
    let mut bounded: String = single_line.chars().take(MAX_ERROR_CHARS).collect();
    if single_line.chars().count() > MAX_ERROR_CHARS {
        bounded.push('…');
    }
    bounded
}
