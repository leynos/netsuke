//! A scratch below one four-byte scalar must be rejected by the guard.
//!
//! This fixture includes the production `scratch_guard.rs` and calls its
//! `scratch_is_sufficient` guard with an undersized value, so the code it
//! exercises is the production guard body, not a copy: removing that function
//! breaks the fixture, and the assertion below fires only because the guard
//! rejects the value. A passing `main` therefore proves the negative case; the
//! compile-fail driver asserts the compiler rejected it. The file holds no
//! runtime work and is compiled only by the UI driver.

#![allow(
    dead_code,
    reason = "the fixture is compiled, never run; only the included guard matters"
)]

#[path = "../../src/stdlib/path/bounded_read/scratch_guard.rs"]
mod scratch_guard;

// Demand that the production guard accept a scratch one byte below the
// minimum. The correct guard rejects it, so this assertion fails to compile,
// which is the negative control: a guard that accepted any larger-or-equal
// zero would let the fixture compile and the driver fail.
const _: () = assert!(
    scratch_guard::scratch_is_sufficient(scratch_guard::MIN_SCRATCH_BYTES - 1),
    "the production UTF-8 scratch must hold at least one four-byte scalar"
);

fn main() {}