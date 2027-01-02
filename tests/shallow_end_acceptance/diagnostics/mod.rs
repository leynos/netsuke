//! Allowlist matching for a shallow-end run's default diagnostics (OBL-3).
//!
//! "No new maturity messages under default settings" (RFC 0025 section 8) is a
//! claim about which lines a run is permitted to print, not only about which it
//! does. A snapshot catches a change to a line's text; an allowlist catches a
//! line's presence. Both are needed.
//!
//! A piped `netsuke` run selects the accessible reporter, which writes, with
//! Fluent isolation marks around each variable:
//!
//! - `[in progress] Stage N/6: <description>` and `[done] Stage N/6: <description>`
//!   for each of the six stages;
//! - `Task N/M: <description>` for stage-execution progress;
//! - `✔ Success: Build complete.` once Ninja finishes.
//!
//! The marks are stripped before matching (the shared helper does so) and the
//! line shape is then required to match one of those. Everything else — a
//! warning, a maturity message, a stray diagnostic — is rejected with the line
//! quoted.
//!
//! Scope and reuse policy: local to the shallow-end acceptance crate.

use test_support::fluent::normalize_fluent_isolates;

/// The stage labels a default six-stage run prints, in order.
///
/// Rendered from `locales/en-GB/messages.ftl`'s `status.stage.*` values.
pub const STAGE_DESCRIPTIONS: [&str; 6] = [
    "Reading manifest file",
    "Parsing YAML document",
    "Expanding template directives",
    "Deserialising and rendering manifest values",
    "Building and validating dependency graph",
    "Synthesising Ninja plan and executing Build",
];

/// The completion line a default run prints once Ninja has finished.
pub const COMPLETION_LINE: &str = "✔ Success: Build complete.";

/// Return the reason `line` is not permitted, or `None` when it matches.
///
/// The Fluent isolation marks the accessible reporter inserts are stripped first,
/// so a case can express the line's shape without embedding the marks.
#[must_use]
pub fn reject(line: &str) -> Option<String> {
    let trimmed = normalize_fluent_isolates(line).trim_end().to_owned();
    if trimmed.is_empty() || is_permitted(&trimmed) {
        return None;
    }
    Some(format!("unexpected standard-error line: {trimmed:?}"))
}

/// Report whether `line` matches one of the documented default shapes.
fn is_permitted(line: &str) -> bool {
    is_stage_summary(line) || is_task_update(line) || line == COMPLETION_LINE
}

/// Report whether `line` is `[<state>] Stage N/6: <description>`.
fn is_stage_summary(line: &str) -> bool {
    let Some((state, rest)) = line.split_once("] Stage ") else {
        return false;
    };
    if !matches!(state, "[in progress" | "[done") {
        return false;
    }
    let Some((index, description)) = rest.split_once(": ") else {
        return false;
    };
    let index_ok = index.split_once('/').is_some_and(|(current, total)| {
        current
            .parse::<u8>()
            .is_ok_and(|value| (1..=6).contains(&value))
            && total == "6"
    });
    index_ok && STAGE_DESCRIPTIONS.contains(&description)
}

/// Report whether `line` is a task-progress update `Task N/M: <description>`.
///
/// The description is a work item such as `Building hello.txt`, not a stage
/// label, so any non-empty description is accepted: the task count and the
/// presence of the `Task N/M:` shape are what the default run guarantees.
fn is_task_update(line: &str) -> bool {
    let Some((label, description)) = line.split_once(": ") else {
        return false;
    };
    let Some(counts) = label.strip_prefix("Task ") else {
        return false;
    };
    !description.is_empty()
        && counts.split_once('/').is_some_and(|(current, total)| {
            current.parse::<u32>().is_ok() && total.parse::<u32>().is_ok()
        })
}

/// Return the first line of `stderr` the allowlist rejects, if any.
#[must_use]
pub fn first_rejected(stderr: &str) -> Option<String> {
    stderr.lines().find_map(reject)
}

#[cfg(test)]
mod tests;
