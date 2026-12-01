//! The unit's journal, read as a bounded extract that survives collection.
//!
//! The journal is the only record that outlives the unit, so it is where a
//! stop journey is read from: the deadline firing, the stop grace lapsing, the
//! escalation to `SIGKILL`. A read is preceded by `journalctl --sync`, because
//! only messages written before a sync are guaranteed to be stored.
//!
//! The three outcomes are kept distinct on purpose. A journal that was read and
//! holds nothing is evidence that the unit logged nothing. A journal read
//! without a confirmed sync is real text that may still grow. A journal that
//! could not be read is not evidence at all, and treating it as "logged
//! nothing" would turn an unreadable host into a silently passing assertion.
//! When the sync and the read both fail, both reasons are reported: the read
//! failure explains the missing text, and the sync failure explains why a later
//! read might still find it.

use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

use super::unit::Unit;

/// What a journal read produced.
///
/// See the module documentation for why the three outcomes are kept apart.
#[derive(Debug)]
pub(super) enum Journal {
    /// The journal was read after a successful sync; the text is final.
    Read(String),
    /// The journal was read, but `--sync` was refused, for the stated reason.
    ///
    /// The text is real, but journald has not promised it is *complete*: a
    /// final entry may still be in flight. A scenario that needs a specific
    /// line therefore re-reads rather than trusting the first answer. The
    /// reason travels with the text so a reader can tell a refused permission
    /// from a missing socket.
    Unsynced {
        /// Why the sync was refused.
        reason: String,
        /// The extract that was read anyway.
        text: String,
    },
    /// The journal could not be read, for the stated reason.
    Unavailable(String),
}

impl Journal {
    /// Whether this read produced no usable text.
    ///
    /// Covers both an unreadable journal and an empty one, which is what a
    /// scenario means when it allows the journal to be absent.
    pub(super) fn is_empty(&self) -> bool {
        self.text().trim().is_empty()
    }

    /// The journal text, or an empty string when it could not be read.
    pub(super) fn text(&self) -> &str {
        match self {
            Self::Read(text) | Self::Unsynced { text, .. } => text,
            Self::Unavailable(_) => "",
        }
    }

    /// Why journald has not promised this extract is complete, if it has not.
    ///
    /// `None` for a synced read, which is final.
    pub(super) fn unsynced_reason(&self) -> Option<&str> {
        match self {
            Self::Unsynced { reason, .. } => Some(reason),
            Self::Read(_) | Self::Unavailable(_) => None,
        }
    }

    /// Whether journald has promised the extract is complete.
    ///
    /// False when the sync was refused, which is when the text may still grow.
    fn is_synced(&self) -> bool {
        matches!(self, Self::Read(_))
    }

    /// The reason the journal was unavailable, if it was.
    pub(super) fn unavailable_reason(&self) -> Option<&str> {
        match self {
            Self::Read(_) | Self::Unsynced { .. } => None,
            Self::Unavailable(reason) => Some(reason),
        }
    }
}

/// How long to keep re-reading the journal for expected text after a failed sync.
///
/// Only used when `--sync` was refused, which removes journald's storage
/// guarantee: the final entries may then arrive after this process has already
/// asked for them. Bounded so a genuinely missing entry still fails.
pub(super) const JOURNAL_SETTLE_CEILING: Duration = Duration::from_secs(5);

/// How long to wait between journal re-reads.
pub(super) const JOURNAL_SETTLE_INTERVAL: Duration = Duration::from_millis(200);

/// Read a bounded extract of the unit's journal.
///
/// The journal is the only record that survives collection, which is why the
/// evidence harvest reads it even when the unit is gone.
///
/// A read is preceded by `journalctl --sync`, because `journalctl` only
/// guarantees that messages written before a sync are stored. Without that
/// barrier the extract can miss the stop entries the assertions look for.
///
/// A query that exits non-zero is reported as [`Journal::Unavailable`] rather
/// than raised: a host may run without a readable user journal while the scope
/// itself worked, and the scenarios decide what an absent journal means for
/// the claim they are making.
pub(super) fn journal_extract(unit: &Unit) -> Journal {
    journal_outcome(sync_journal(), read_journal(unit))
}

/// Decide what a sync/read pair means, without running either.
///
/// Split out so the combined-failure branch has a direct test: a live host
/// refuses the sync under Varlink but still answers the read, so the branch
/// where both fail cannot be produced on demand.
fn journal_outcome(
    sync: std::result::Result<(), String>,
    read: std::result::Result<String, String>,
) -> Journal {
    match (sync, read) {
        // Both halves failed. Reporting only the read failure would hide that
        // journald never flushed, so each reason is kept.
        (Err(sync_reason), Err(read_reason)) => {
            Journal::Unavailable(format!("{read_reason}; and {sync_reason}"))
        }
        (Ok(()), Err(read_reason)) => Journal::Unavailable(read_reason),
        // A failed sync with a readable extract is not a failure to report the
        // text; it is a warning that the text may be incomplete.
        (Ok(()), Ok(extract)) => Journal::Read(extract),
        (Err(reason), Ok(extract)) => Journal::Unsynced {
            reason,
            text: extract,
        },
    }
}

/// Flush journald's volatile entries to disk, reporting why when refused.
///
/// The reason is kept rather than reduced to a bool: a refused sync is what
/// makes the following extract incomplete, and a reader who is told only
/// "unsynced" cannot tell a permission refusal from a missing socket.
fn sync_journal() -> std::result::Result<(), String> {
    match Command::new("journalctl")
        .args(["--user", "--sync"])
        .output()
    {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => Err(format!(
            "journalctl --user --sync exited {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(err) => Err(format!("journalctl --user --sync could not be run: {err}")),
    }
}

/// Read the unit's bounded journal extract until `required` is present.
///
/// This is what a scenario uses when it asserts on specific entries. A
/// successful `--sync` already guarantees the extract is complete, so the
/// first read is final. When the sync was refused — as the reference host
/// refuses it, under Varlink — the guarantee is gone and a final entry may
/// still be in flight, so the read is repeated to a bounded deadline.
///
/// The deadline bounds *waiting*, not the claim: an entry that never appears
/// is still a failure, reported by the caller's assertion against the text
/// this returns.
pub(super) fn journal_extract_settled(unit: &Unit, required: &[&str]) -> Journal {
    let first = journal_extract(unit);
    if first.is_synced() {
        return first;
    }
    let started = Instant::now();
    let mut latest = first;
    while started.elapsed() < JOURNAL_SETTLE_CEILING {
        if required.iter().all(|needle| latest.text().contains(needle)) {
            return latest;
        }
        thread::sleep(JOURNAL_SETTLE_INTERVAL);
        latest = journal_extract(unit);
    }
    latest
}

/// Read the unit's bounded journal extract once.
///
/// Returns the text, or the reason it could not be read.
fn read_journal(unit: &Unit) -> std::result::Result<String, String> {
    let output = Command::new("journalctl")
        .args([
            "--user",
            "-q",
            "-u",
            &unit.scope_name(),
            "--no-pager",
            "-o",
            "cat",
            "-n",
            "40",
        ])
        .output();
    match output {
        Ok(result) if result.status.success() => {
            Ok(String::from_utf8_lossy(&result.stdout).into_owned())
        }
        Ok(result) => Err(format!(
            "journalctl exited {:?}: {}",
            result.status.code(),
            String::from_utf8_lossy(&result.stderr).trim()
        )),
        Err(err) => Err(format!("journalctl could not be run: {err}")),
    }
}

#[cfg(test)]
mod tests {
    //! Journal outcome decisions that need no journald.
    //!
    //! The read itself shells out, but what a read *means* is decided here:
    //! which outcomes count as complete, which keep their text, and which
    //! report a reason.

    use anyhow::{Result, ensure};

    use super::Journal;

    /// A synced read is complete and reports no reason.
    #[test]
    fn a_synced_read_is_final() -> Result<()> {
        let journal = Journal::Read("entries".to_owned());
        ensure!(journal.is_synced(), "a synced read must be final");
        ensure!(
            journal.unsynced_reason().is_none(),
            "a synced read must carry no unsynced reason"
        );
        ensure!(
            journal.text() == "entries",
            "a synced read must keep its text"
        );
        Ok(())
    }

    /// An unsynced read keeps both its text and its reason.
    #[test]
    fn an_unsynced_read_keeps_text_and_reason() -> Result<()> {
        let journal = Journal::Unsynced {
            reason: "permission denied".to_owned(),
            text: "entries".to_owned(),
        };
        ensure!(!journal.is_synced(), "an unsynced read is not final");
        ensure!(
            journal.text() == "entries",
            "an unsynced read must still expose its text"
        );
        ensure!(
            journal.unsynced_reason() == Some("permission denied"),
            "an unsynced read must keep its reason"
        );
        Ok(())
    }

    /// An unavailable journal is empty text with a reason, never silence.
    #[test]
    fn an_unavailable_read_reports_its_reason() -> Result<()> {
        let journal = Journal::Unavailable("no socket".to_owned());
        ensure!(
            journal.is_empty(),
            "an unreadable journal has no usable text"
        );
        ensure!(
            journal.unavailable_reason() == Some("no socket"),
            "an unreadable journal must say why"
        );
        Ok(())
    }

    /// When the sync and the read both fail, both reasons are reported.
    ///
    /// This is the branch a live host cannot produce on demand: the reference
    /// host refuses the sync under Varlink but still answers the read, so the
    /// combined failure is decided here from injected outcomes.
    #[test]
    fn a_combined_failure_keeps_both_reasons() -> Result<()> {
        let journal = super::journal_outcome(
            Err("sync refused: permission denied".to_owned()),
            Err("read failed: no socket".to_owned()),
        );
        let reason = journal
            .unavailable_reason()
            .ok_or_else(|| anyhow::anyhow!("a combined failure must be unavailable"))?;
        ensure!(
            reason.contains("read failed: no socket"),
            "the read failure must survive, got {reason:?}"
        );
        ensure!(
            reason.contains("sync refused: permission denied"),
            "the sync failure must survive, got {reason:?}"
        );
        Ok(())
    }

    /// A failed sync with a readable extract is a warning, not a failure.
    #[test]
    fn a_readable_extract_after_failed_sync_is_unsynced() -> Result<()> {
        let journal =
            super::journal_outcome(Err("sync refused".to_owned()), Ok("entries".to_owned()));
        ensure!(
            journal.text() == "entries",
            "the extract must survive a refused sync"
        );
        ensure!(
            journal.unsynced_reason() == Some("sync refused"),
            "the refused sync must be reported as unsynced"
        );
        Ok(())
    }
}
