//! The compile-time contract for the line counter's UTF-8 scratch buffer.
//!
//! `encoding_rs` documents that a UTF-8 destination must hold at least four
//! bytes; a smaller one can make the decoder report `OutputFull` without
//! consuming input, the infinite loop its own documentation warns about. The
//! decoder therefore reserves a fixed scratch and refuses to build when that
//! scratch cannot hold one four-byte scalar.
//!
//! The constants and the guard live in this one dependency-free file. The
//! production module includes it and the guard proves the real scratch; the
//! negative case in `tests/strict_utf8_scratch_ui_tests.rs` compiles a copy
//! whose production size is undersized, so the assertion that fires is this
//! same `assert!`, not a copy of its predicate.

/// Smallest scratch buffer that can accept one four-byte UTF-8 scalar.
///
/// `pub(crate)` so the including `strict_utf8` module can re-export it one
/// scope out to its siblings.
pub(crate) const MIN_SCRATCH_BYTES: usize = 4;

/// Scratch bytes the production caller reserves for discarded decoded output.
///
/// The value is fixed, so retained state cannot grow with the input. It is
/// large enough to amortize decoder calls over many scalars instead of paying
/// the four-byte minimum's call per character. `pub(crate)` for the same
/// re-export reason as [`MIN_SCRATCH_BYTES`].
pub(crate) const PRODUCTION_SCRATCH_BYTES: usize = 1024;

/// Whether `scratch` can hold at least one four-byte scalar.
///
/// This is the whole guard: the production assertion below fails the build
/// when it returns false for the real scratch, and the compile-fail fixture
/// asserts it returns false for an undersized one. Keeping it a `const fn`
/// lets both call sites be evaluated at compile time from the same body.
#[must_use]
pub(super) const fn scratch_is_sufficient(scratch: usize) -> bool {
    scratch >= MIN_SCRATCH_BYTES
}

// Refuse a production scratch the guard rejects. `scratch_is_sufficient` is
// `const`, so this is evaluated during compilation, before any code runs.
const _: () = assert!(
    scratch_is_sufficient(PRODUCTION_SCRATCH_BYTES),
    "the production UTF-8 scratch must hold at least one four-byte scalar"
);
