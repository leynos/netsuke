//! Tally the bytes examined by delimiter searches, for linear-work tests.
//!
//! The tally belongs to the calling thread, so parallel tests cannot disturb
//! one another. Production builds do not compile this module.

use std::cell::Cell;

thread_local! {
    static EXAMINED: Cell<usize> = const { Cell::new(0) };
}

/// Add the bytes one search examined.
pub(super) fn record(bytes: usize) {
    EXAMINED.with(|total| total.set(total.get().saturating_add(bytes)));
}

/// Run `work` and return the bytes its delimiter searches examined.
pub(super) fn examined_by(work: impl FnOnce()) -> usize {
    let before = EXAMINED.with(Cell::get);
    work();
    EXAMINED.with(Cell::get) - before
}
