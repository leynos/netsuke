//! The durable record of one finished invocation, harvested after the caller returns.
//!
//! A scope's `Result` is assigned by the manager, not copied from the payload,
//! and the two can disagree in both directions. A payload that exits 7 leaves
//! a scope the manager collects as a success, because a scope has no main
//! process and nothing maps an exit status onto `Result`; a payload that exits
//! zero can leave a scope recorded as `Result=timeout`, because the runtime
//! deadline covers the whole control group rather than the payload alone.
//! Neither figure is a substitute for the other, so an [`Outcome`] records
//! both and says which is which.
//!
//! What survives the unit is the caller's exit status, the captured output,
//! and the journal. What does not survive is everything the manager holds in
//! memory: once a unit is unloaded its execution results are gone. The harvest
//! therefore reports `Result` only from a loaded unit and says "unavailable"
//! otherwise, rather than printing the default systemd answers with.

use std::process::Output;

use anyhow::{Result, ensure};

use super::{
    capture::captured,
    manager::{
        Journal, is_busy, journal_extract, journal_extract_settled, scope_snapshot,
        wait_until_terminal,
    },
    properties::ScopeSnapshot,
    unit::Unit,
};

/// Everything one finished invocation left behind.
pub(super) struct Outcome {
    /// The unit name, without the `.scope` suffix.
    pub(super) unit: Unit,
    /// Whether `systemd-run` itself reported success.
    pub(super) caller_success: bool,
    /// The caller's exit code, or `None` when it died from a signal.
    pub(super) caller_code: Option<i32>,
    /// Where the payload's output was captured, whether or not it was written.
    pub(super) capture_path: String,
    /// The captured output, or why it could not be read.
    capture: Read<String>,
    /// The caller's own standard error, which is where `systemd-run` explains a
    /// refusal before any payload starts.
    pub(super) caller_stderr: String,
    /// A bounded extract of the unit's journal, or why it was unavailable.
    pub(super) journal: Journal,
    /// The manager's state, `None` when the unit is already unloaded, or the
    /// reason the query failed.
    ///
    /// A failed read is kept rather than propagated: the caller's diagnostic is
    /// already in hand, and returning the query error alone would discard the
    /// very evidence that explains a scope which never started.
    snapshot: Read<Option<ScopeSnapshot>>,
}

/// Something the harvest tried to read, with the reason when it could not be.
///
/// A read that fails must not abort the harvest. The reason a scope never
/// started is usually in the caller's standard error, and the unit it never
/// created tells the rest; returning early on the first missing file would
/// discard both and leave the reader with only the last link in the chain.
#[derive(Debug)]
enum Read<T> {
    /// The read succeeded.
    Ok(T),
    /// The read failed, for the stated reason.
    Failed(String),
}

impl Outcome {
    /// Harvest the caller status, the capture, the unit identity, and a journal extract.
    ///
    /// The snapshot is taken last so it reflects the state after the capture
    /// and journal reads. Every one of those reads is independent of the unit
    /// staying loaded, which is what makes the record usable for a collected
    /// scope as well as a retained one. No individual read aborts the harvest:
    /// a scope that never started leaves no capture, and the useful evidence
    /// then is the caller's own diagnostic.
    pub(super) fn harvest(unit: &Unit, caller: &Output) -> Self {
        Self {
            unit: unit.clone(),
            caller_success: caller.status.success(),
            caller_code: caller.status.code(),
            capture_path: unit.capture_path(),
            capture: read_capture(unit),
            caller_stderr: String::from_utf8_lossy(&caller.stderr).trim().to_owned(),
            journal: journal_extract(unit),
            snapshot: match scope_snapshot(unit) {
                Ok(snapshot) => Read::Ok(snapshot),
                Err(err) => Read::Failed(format!("{err:#}")),
            },
        }
    }

    /// The captured output, or an empty string when it could not be read.
    pub(super) fn capture_text(&self) -> &str {
        match &self.capture {
            Read::Ok(text) => text,
            Read::Failed(_) => "",
        }
    }

    /// Whether the capture was read rather than merely expected.
    ///
    /// A scenario that asserts on capture *content* needs this first: an
    /// unreadable capture would otherwise satisfy a `contains` check with an
    /// empty string and report a confusing mismatch instead of the real cause.
    pub(super) fn capture_available(&self) -> Result<()> {
        match &self.capture {
            Read::Ok(_) => Ok(()),
            Read::Failed(reason) => anyhow::bail!(
                "the capture at {} could not be read: {reason}; caller stderr: {}",
                self.capture_path,
                if self.caller_stderr.is_empty() {
                    "<empty>"
                } else {
                    &self.caller_stderr
                }
            ),
        }
    }

    /// Re-read the journal until `required` is present, or a bounded wait ends.
    ///
    /// A scenario that asserts on specific entries calls this first: the
    /// harvest's single read is enough to report a journal, but it is not
    /// enough to *wait* for one whose final entries may still be arriving.
    pub(super) fn settle_journal(&mut self, required: &[&str]) {
        self.journal = journal_extract_settled(&self.unit, required);
    }

    /// The caller's exit status, naming a signal death rather than omitting it.
    pub(super) fn caller_description(&self) -> String {
        describe_caller(self.caller_code)
    }

    /// The `ActiveState` and `Result` of a unit that is still loaded.
    ///
    /// Fails when the unit has been unloaded, because the only values left to
    /// read at that point are the defaults systemd answers with. Returning
    /// them would turn "the evidence is gone" into a fabricated `success`.
    pub(super) fn loaded_state(&self) -> Result<(&str, &str)> {
        match &self.snapshot {
            Read::Ok(Some(snapshot)) => Ok((snapshot.active.as_str(), snapshot.result.as_str())),
            Read::Ok(None) => anyhow::bail!(
                "{}.scope is no longer loaded, so its Result cannot be read; an \
                 unloaded unit answers property queries with defaults: {}",
                self.unit,
                self.describe()
            ),
            Read::Failed(reason) => anyhow::bail!(
                "the manager could not be asked about {}.scope, so its Result is \
                 unknown rather than unavailable: {reason}; {}",
                self.unit,
                self.describe()
            ),
        }
    }

    /// Fail unless the manager leaves nothing failed or running behind.
    ///
    /// `expectation` states what the scenario claimed, so the diagnostic reads
    /// as the claim that was contradicted rather than as a bare state dump.
    ///
    /// The scope is re-read until it settles rather than judged from the
    /// harvest's single snapshot. `systemd-run --scope` returns when the
    /// launcher dies, not when the unit reaches a terminal state, so a unit
    /// that is `deactivating` at that instant is stopped correctly and simply
    /// not finished yet. Judging it there asserted something stronger than the
    /// claim — that the manager had already settled — and failed on a loaded
    /// CI runner for a scope that was in fact clean.
    pub(super) fn ensure_no_failed_scope(&self, expectation: &str) -> Result<()> {
        let settled = wait_until_terminal(&self.unit).map_err(|err| {
            anyhow::anyhow!("{expectation}, but the scope never settled: {err:#}")
        })?;
        if let Some(snapshot) = settled {
            ensure!(
                state_is_clean(&snapshot),
                "{expectation}, but the manager left {}.scope {}: {}",
                self.unit,
                describe_state(&snapshot),
                self.describe()
            );
        }
        Ok(())
    }

    /// A multi-line report of every figure this harvest observed.
    ///
    /// Used as assertion context, so it names the unit, the caller status, the
    /// capture, the manager state, and the journal — the four things a reader
    /// needs to tell a deadline from an OOM kill from an external stop.
    pub(super) fn describe(&self) -> String {
        let caller_stderr = if self.caller_stderr.is_empty() {
            "<empty>".to_owned()
        } else {
            indent(&self.caller_stderr)
        };
        format!(
            "unit={}.scope caller={} capture={} ({}) manager={} caller stderr:\n{}\njournal:\n{}",
            self.unit,
            describe_caller(self.caller_code),
            self.capture_path,
            describe_capture(&self.capture),
            describe_snapshot(&self.snapshot),
            caller_stderr,
            self.describe_journal()
        )
    }

    /// Render the journal read, saying so when it could not be read at all.
    ///
    /// An unreadable journal is reported as unavailable rather than as an empty
    /// one, so a reader is never told the unit logged nothing when in fact the
    /// log could not be consulted.
    fn describe_journal(&self) -> String {
        if let Some(reason) = self.journal.unavailable_reason() {
            return format!("    <the journal is unavailable: {reason}>");
        }
        let text = indent(self.journal.text());
        match self.journal.unsynced_reason() {
            Some(reason) => {
                format!("    <journald did not confirm the extract is complete: {reason}>\n{text}")
            }
            None => text,
        }
    }
}

/// Read the capture, keeping the reason when it cannot be read.
fn read_capture(unit: &Unit) -> Read<String> {
    match captured(unit) {
        Ok(text) => Read::Ok(text),
        Err(err) => Read::Failed(format!("{err:#}")),
    }
}

/// Render a capture read as its size, or as the reason it was unavailable.
fn describe_capture(capture: &Read<String>) -> String {
    match capture {
        Read::Ok(text) => format!("{} bytes", text.len()),
        Read::Failed(reason) => format!("unavailable: {reason}"),
    }
}

/// Whether a snapshot holds nothing a teardown would need to act on.
fn state_is_clean(snapshot: &ScopeSnapshot) -> bool {
    snapshot.active != "failed" && !is_busy(&snapshot.active)
}

/// Render a caller's exit status, naming a signal death rather than omitting it.
fn describe_caller(code: Option<i32>) -> String {
    code.map_or_else(
        || "killed by a signal".to_owned(),
        |value| value.to_string(),
    )
}

/// Render one `ActiveState` and `Result` pair.
fn describe_state(snapshot: &ScopeSnapshot) -> String {
    format!("ActiveState={} Result={}", snapshot.active, snapshot.result)
}

/// Render the manager's state, saying plainly when there is nothing to render.
///
/// Takes `Option<&T>` rather than `&Option<T>` so the caller's borrow is what
/// travels: the snapshot is never cloned for a diagnostic.
fn describe_snapshot(snapshot: &Read<Option<ScopeSnapshot>>) -> String {
    match snapshot {
        Read::Failed(reason) => format!("<the manager could not be queried: {reason}>"),
        Read::Ok(state) => describe_loaded(state.as_ref()),
    }
}

/// Render a successful snapshot read, saying so when the unit is unloaded.
fn describe_loaded(snapshot: Option<&ScopeSnapshot>) -> String {
    snapshot.map_or_else(
        || {
            concat!(
                "LoadState=not-found (unloaded, so Result is unavailable; systemd ",
                "answers property queries for an absent unit with defaults, and any ",
                "Result read from one would be fabricated)"
            )
            .to_owned()
        },
        |state| format!("LoadState=loaded {}", describe_state(state)),
    )
}

/// Indent a journal extract so it reads as a block inside an assertion message.
fn indent(text: &str) -> String {
    if text.trim().is_empty() {
        return "    <the journal has no entries for this unit>".to_owned();
    }
    text.lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}
