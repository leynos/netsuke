//! The real production scratch must compile.
//!
//! This fixture includes the production `scratch_guard.rs` and confirms the
//! production guard accepts the real scratch size, so it is the positive
//! control for the compile-fail fixture beside it: together they show the
//! guard rejects an undersized scratch and accepts the shipped one.

#![allow(
    dead_code,
    reason = "the fixture is compiled, never run; only the included guard matters"
)]

#[path = "../../src/stdlib/path/bounded_read/scratch_guard.rs"]
mod scratch_guard;

// The production guard, applied to the real scratch, must hold.
const _: () = assert!(
    scratch_guard::scratch_is_sufficient(scratch_guard::PRODUCTION_SCRATCH_BYTES),
    "the real production scratch must satisfy the guard"
);

fn main() {}