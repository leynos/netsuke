//! Compile-time regression tests for the strict UTF-8 scratch contract.
//!
//! The line counter refuses to build when its scratch cannot hold one
//! four-byte scalar, because a smaller destination makes `encoding_rs` report
//! `OutputFull` without consuming input. That is a build-time claim, so this
//! suite compiles the guard with the workspace `rustc` through the direct
//! harness the repository prefers over `trybuild` (see "Harness consequences"
//! in `docs/polonius.md`). Two fixtures pin both directions: one passes the
//! real production size, and one passes a size below the minimum.

use std::{io, path::PathBuf};

use test_support::ui_fixture::{compile_fixture, stderr};

/// Verify an undersized scratch is rejected by the production guard.
#[test]
fn strict_utf8_rejects_a_scratch_below_one_scalar() -> io::Result<()> {
    let output_dir = tempfile::tempdir()?;
    let output = compile_fixture(
        &fixture("strict_utf8_scratch_compile_fail.rs"),
        &output_dir.path().join("strict-utf8-scratch-fail"),
        &[],
    )?;

    if output.status.success() {
        return Err(io::Error::other(
            "a strict UTF-8 scratch below one four-byte scalar must not compile",
        ));
    }
    let stderr = stderr(&output);
    if !is_scratch_assertion_failure(&stderr) {
        return Err(io::Error::other(format!(
            "the rejection must be the scratch-size assertion:\n{stderr}",
        )));
    }
    Ok(())
}

/// Verify the real production size passes the same guard.
///
/// This is the positive control: without it, a fixture that failed for any
/// unrelated reason could stand in for a working guard.
#[test]
fn strict_utf8_accepts_the_production_scratch() -> io::Result<()> {
    let output_dir = tempfile::tempdir()?;
    let output = compile_fixture(
        &fixture("strict_utf8_scratch_compile_pass.rs"),
        &output_dir.path().join("strict-utf8-scratch-pass"),
        &[],
    )?;

    if !output.status.success() {
        return Err(io::Error::other(format!(
            "the real production scratch must satisfy the guard:\n{}",
            stderr(&output),
        )));
    }
    Ok(())
}

/// Return the absolute path of one checked-in UI fixture.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/ui")
        .join(name)
}

/// Recognize the compiler diagnostic proving the scratch assertion fired.
fn is_scratch_assertion_failure(stderr: &str) -> bool {
    [
        "E0080",
        "production UTF-8 scratch must hold at least one four-byte scalar",
    ]
    .into_iter()
    .all(|expected| stderr.contains(expected))
}
