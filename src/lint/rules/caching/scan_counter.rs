//! Test-only accounting for directory-classification work.
//!
//! One classification pass resets the counts, then records every named-rule
//! recipe it inspects and every delegation entry it follows. Focused tests read
//! the counts to prove that a shared delegation branch is classified once
//! rather than once per path. Non-test builds compile the recorders as no-ops,
//! so production carries no accounting state.

#[cfg(test)]
use std::cell::Cell;

#[cfg(test)]
thread_local! {
    static RULE_SCANS: Cell<usize> = const { Cell::new(0) };
    static DELEGATION_SCANS: Cell<usize> = const { Cell::new(0) };
}

/// Count one named-rule recipe inspected by a classification pass.
#[cfg(test)]
pub(super) fn record_rule_scan() {
    RULE_SCANS.with(|count| count.set(count.get() + 1));
}

/// Skip rule-scan counting outside test builds.
#[cfg(not(test))]
pub(super) const fn record_rule_scan() {}

/// Count one delegation entry inspected by a classification pass.
#[cfg(test)]
pub(super) fn record_delegation_scan() {
    DELEGATION_SCANS.with(|count| count.set(count.get() + 1));
}

/// Skip delegation-scan counting outside test builds.
#[cfg(not(test))]
pub(super) const fn record_delegation_scan() {}

/// Reset this thread's classification counts for a new pass.
#[cfg(test)]
pub(super) fn reset() {
    RULE_SCANS.with(|count| count.set(0));
    DELEGATION_SCANS.with(|count| count.set(0));
}

/// Skip count resetting outside test builds.
#[cfg(not(test))]
pub(super) const fn reset() {}

/// Report how many named-rule recipes this thread has inspected.
#[cfg(test)]
pub(super) fn rule_scans() -> usize {
    RULE_SCANS.with(Cell::get)
}

/// Report how many delegation entries this thread has inspected.
#[cfg(test)]
pub(super) fn delegation_scans() -> usize {
    DELEGATION_SCANS.with(Cell::get)
}
