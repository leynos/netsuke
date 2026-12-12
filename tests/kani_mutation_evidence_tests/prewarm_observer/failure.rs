//! Join the drained output streams into the failure text.
//!
//! The observer's job on a failing compile is to hand the caller the same text
//! the unobserved compile path produced. This unit formats that text from the
//! two bounded captures; it owns no observation state and performs no I/O.

use std::sync::Mutex;

use super::assemble::StreamCapture;
use super::config::lock;
use crate::compile_guard::failure_output;

/// Join the drained streams into the failure text `compile_kani_tree` returns.
#[must_use]
pub(super) fn failure_text(stdout: &Mutex<StreamCapture>, stderr: &Mutex<StreamCapture>) -> String {
    let stdout_guard = lock(stdout);
    let stderr_guard = lock(stderr);
    let mut text = failure_output(stdout_guard.retained(), stderr_guard.retained());
    if stdout_guard.retained_truncated() || stderr_guard.retained_truncated() {
        text.push_str("\n[prewarm observer: retained output was truncated at its size cap]");
    }
    text
}
