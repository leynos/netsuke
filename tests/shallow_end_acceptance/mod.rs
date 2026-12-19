//! Support modules for the shallow-end acceptance suite.
//!
//! The crate root holds the `rstest` cases; these modules hold the policy they
//! assert against: which paths and processes each fixture declares, how a
//! default run's diagnostics are checked, how the trace tier's closure is
//! enforced, and the negative controls that show each tier actually observes
//! what it claims to.

/// Report whether a case should skip because no real Ninja is available.
///
/// A missing Ninja is skippable only while `NETSUKE_REQUIRE_NINJA` is unset;
/// when it is required the shared probe panics inside
/// [`test_support::shallow_end::ensure_ninja_available`] instead.
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable Ninja must report the skip in captured test output"
)]
pub fn skip_without_ninja() -> bool {
    match test_support::shallow_end::ensure_ninja_available() {
        Ok(()) => false,
        Err(error) => {
            eprintln!("skipping the shallow-end run: {error}");
            true
        }
    }
}

pub mod controls;
pub mod diagnostics;
pub mod observation;
#[cfg(target_os = "linux")]
pub mod process_closure;
pub mod snapshot;
#[cfg(target_os = "linux")]
pub mod trace_closure;
pub mod unrelated;
