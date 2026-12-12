//! Recognize admission, lock, and compilation signals in captured lines.
//!
//! Recognition is pure and separate from assembly and reading: the same
//! `Counters::observe` is used by both stream readers and by the fast tests.

use super::assemble::CapturedLine;

/// Marker the compile-admission adapter puts on its wait lines.
const ADMISSION_MARKER: &str = "[build-limits]";
/// Phrase the compile-admission adapter uses while waiting for a slot.
const ADMISSION_WAIT_PHRASE: &str = "waiting for a compile slot";
/// Prefix Cargo uses for a compiling unit.
const COMPILING_PREFIX: &str = "Compiling ";
/// A Cargo line reporting that it cannot take a file lock.
const LOCK_WAIT_PHRASE: &str = "waiting for file lock on";

/// Counters observed from the child's two output streams.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Counters {
    /// Admission-wait lines seen, whether or not they carried a depth.
    pub(super) admission_wait_events: u64,
    /// Admission-wait lines that named no queue depth.
    pub(super) admission_waits_without_depth: u64,
    /// Deepest `(N ahead, ...)` queue depth seen.
    pub(super) peak_queue_depth: Option<u64>,
    /// Package-cache or build-directory lock waits seen.
    pub(super) package_cache_lock_waits: u64,
    /// Cargo `Compiling` lines seen.
    pub(super) compiling_lines: u64,
    /// Lines discarded for exceeding the assembler's line cap.
    pub(super) oversized_lines: u64,
}

impl Counters {
    /// Record one complete line, whichever stream it arrived on.
    pub(super) fn observe(&mut self, line: &str) {
        if let Some(wait) = parse_admission_wait(line) {
            self.admission_wait_events = self.admission_wait_events.saturating_add(1);
            match wait {
                AdmissionWait::WithDepth(depth) => {
                    self.peak_queue_depth =
                        Some(self.peak_queue_depth.map_or(depth, |peak| peak.max(depth)));
                }
                AdmissionWait::WithoutDepth => {
                    self.admission_waits_without_depth =
                        self.admission_waits_without_depth.saturating_add(1);
                }
            }
            return;
        }
        if line.contains(LOCK_WAIT_PHRASE) {
            self.package_cache_lock_waits = self.package_cache_lock_waits.saturating_add(1);
        }
        if line.trim_start().starts_with(COMPILING_PREFIX) {
            self.compiling_lines = self.compiling_lines.saturating_add(1);
        }
    }

    /// Record one captured line, including a discarded oversized line.
    pub(super) fn observe_captured(&mut self, line: &CapturedLine<'_>) {
        match line {
            CapturedLine::Line(text) => self.observe(text),
            CapturedLine::Oversized => {
                self.oversized_lines = self.oversized_lines.saturating_add(1);
            }
        }
    }
}

/// An admission-wait line's optional queue depth.
///
/// The depth is optional because the adapter's exact wording is
/// host-dependent, and a line without one must still count as an admission
/// wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AdmissionWait {
    /// The line is an admission wait that named no depth.
    WithoutDepth,
    /// The line is an admission wait that named this depth.
    WithDepth(u64),
}

/// Recognize an admission-wait line and its optional queue depth.
#[must_use]
pub(super) fn parse_admission_wait(line: &str) -> Option<AdmissionWait> {
    if !line.contains(ADMISSION_MARKER) || !line.contains(ADMISSION_WAIT_PHRASE) {
        return None;
    }
    Some(parse_queue_depth(line).map_or(AdmissionWait::WithoutDepth, AdmissionWait::WithDepth))
}

/// Read the leading integer of the first parenthesized suffix, if any.
#[must_use]
fn parse_queue_depth(line: &str) -> Option<u64> {
    let after_phrase = line.split_once(ADMISSION_WAIT_PHRASE)?.1;
    let inside = after_phrase.split_once('(')?.1;
    let token = inside.split_once(' ').map_or(inside, |(head, _)| head);
    token.parse().ok()
}
