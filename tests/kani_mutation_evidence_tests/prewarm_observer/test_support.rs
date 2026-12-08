//! Shared clock fixtures for the observer's fast tests.
//!
//! The observation seam takes a function pointer rather than a captured
//! closure, so the fixtures are function pointers too: production installs the
//! system clock, and these install deterministic values. They are constants
//! rather than functions because the fixed clocks never fail; the fallible
//! signature belongs to the seam, not to the fixture.

use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Result;

/// A deterministic clock used by the fast tests.
pub(super) const FIXED_CLOCK: fn() -> Result<u64> = || Ok(1_700_000_000);

/// Successive values for the one test that checks elapsed time.
pub(super) static CLOCK_TICKS: AtomicU64 = AtomicU64::new(0);

/// A clock that yields one value per read, so elapsed time is deterministic.
pub(super) const STEPPING_CLOCK: fn() -> Result<u64> =
    || Ok(CLOCK_TICKS.fetch_add(1, Ordering::SeqCst));
