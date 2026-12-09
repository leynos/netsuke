//! Test-only accounting for directory-classification work.
//!
//! Focused tests reset the counts, run a classification with a counting
//! observer, and read the counts to prove that a shared delegation branch is
//! classified once rather than once per path. Every item here is test-only, so
//! production carries no accounting state.

#[cfg(test)]
use std::cell::Cell;

#[cfg(test)]
use super::classify::ScanObserver;

/// A scan observer that records counts in this thread's test counters.
#[cfg(test)]
pub(super) struct CountingScanObserver;

#[cfg(test)]
impl ScanObserver for CountingScanObserver {
    fn rule_scanned(&mut self) {
        record_rule_scan();
    }

    fn delegation_scanned(&mut self) {
        record_delegation_scan();
    }
}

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

/// Count one delegation entry inspected by a classification pass.
#[cfg(test)]
pub(super) fn record_delegation_scan() {
    DELEGATION_SCANS.with(|count| count.set(count.get() + 1));
}

/// Reset this thread's classification counts for a new pass.
#[cfg(test)]
pub(super) fn reset() {
    RULE_SCANS.with(|count| count.set(0));
    DELEGATION_SCANS.with(|count| count.set(0));
}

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
