//! Compile-time regression tests for the strict UTF-8 scratch contract.
//!
//! The line counter refuses to build when its scratch cannot hold one
//! four-byte scalar, because a smaller destination makes `encoding_rs` report
//! `OutputFull` without consuming input. That is a build-time claim, so this
//! suite compiles `scratch_guard.rs` with the workspace `rustc` through the
//! direct harness the repository prefers over `trybuild` (see "Harness
//! consequences" in `docs/polonius.md`).
//!
//! The guard is a module, not a crate root: its items are `pub(super)` because
//! production includes it under `strict_utf8`. Each half therefore compiles a
//! small wrapper that declares the module by `#[path]`, and the negative half
//! points that wrapper at a copy whose production scratch was changed to an
//! undersized value. The `const _: () = assert!` that then fires is the
//! production assertion itself, compiled from the same file.

use std::io;

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use test_support::ui_fixture::{compile_fixture, stderr};

/// The production assertion message the negative half must surface.
const ASSERTION_MESSAGE: &str =
    "the production UTF-8 scratch must hold at least one four-byte scalar";

/// The production scratch declaration the negative half replaces.
const PRODUCTION_DECL: &str = "pub(crate) const PRODUCTION_SCRATCH_BYTES: usize = 1024;";

/// An undersized production scratch declaration, below the four-byte minimum.
const UNDERSIZED_DECL: &str = "pub(crate) const PRODUCTION_SCRATCH_BYTES: usize = 3;";

/// Name of the wrapper crate each half compiles.
const WRAPPER: &str = "wrapper.rs";

/// Name of the mutation copy the negative half compiles.
const UNDERSIZED: &str = "scratch_guard_undersized.rs";

/// Verify an undersized copy of the guard fails the production assertion.
#[test]
fn strict_utf8_rejects_a_scratch_below_one_scalar() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = utf8_path(dir.path())?;
    let scratch = Dir::open_ambient_dir(&root, ambient_authority())?;
    write_undersized_copy(&scratch)?;
    scratch.write(WRAPPER, wrapper_for(&root.join(UNDERSIZED)))?;
    let output = compile_fixture(
        root.join(WRAPPER).as_std_path(),
        root.join("scratch-undersized").as_std_path(),
        &[],
    )?;

    if output.status.success() {
        return Err(io::Error::other(
            "an undersized production scratch must fail the guard's assertion",
        ));
    }
    let stderr = stderr(&output);
    if !["E0080", ASSERTION_MESSAGE]
        .into_iter()
        .all(|expected| stderr.contains(expected))
    {
        return Err(io::Error::other(format!(
            "the rejection must be the production assertion:\n{stderr}",
        )));
    }
    Ok(())
}

/// Verify the unmodified production guard compiles as the positive control.
#[test]
fn strict_utf8_accepts_the_production_scratch() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = utf8_path(dir.path())?;
    let scratch = Dir::open_ambient_dir(&root, ambient_authority())?;
    scratch.write(WRAPPER, wrapper_for(&guard_source()))?;
    let output = compile_fixture(
        root.join(WRAPPER).as_std_path(),
        root.join("scratch-production").as_std_path(),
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

/// Build a wrapper crate that includes the guard module at `guard`.
fn wrapper_for(guard: &Utf8Path) -> String {
    format!(
        concat!(
            "#[path = \"{guard}\"]\n",
            "mod scratch_guard;\n",
            "fn main() {{ let _ = scratch_guard::scratch_is_sufficient(4); }}\n",
        ),
        // Escape backslashes so a Windows path is a valid Rust string literal;
        // the generated wrapper is compiled on every platform.
        guard = guard.as_str().replace('\\', "\\\\"),
    )
}

/// Copy the real guard file into the scratch directory, undersizing it.
fn write_undersized_copy(scratch: &Dir) -> io::Result<()> {
    let original = read_guard_source()?;
    if original.matches(PRODUCTION_DECL).count() != 1 {
        return Err(io::Error::other(format!(
            "expected exactly one production declaration to replace:\n{PRODUCTION_DECL}",
        )));
    }
    let undersized = original.replace(PRODUCTION_DECL, UNDERSIZED_DECL);
    scratch.write(UNDERSIZED, undersized)
}

/// Return an absolute path to the production guard module.
fn guard_source() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/stdlib/path/bounded_read/scratch_guard.rs")
}

/// Read the production guard through a directory capability.
fn read_guard_source() -> io::Result<String> {
    let source = guard_source();
    let dir = source
        .parent()
        .ok_or_else(|| io::Error::other("guard source has no parent directory"))?;
    Dir::open_ambient_dir(dir, ambient_authority())?.read_to_string("scratch_guard.rs")
}

/// Convert a temporary path to UTF-8, refusing a non-UTF-8 one.
fn utf8_path(path: &std::path::Path) -> io::Result<Utf8PathBuf> {
    Utf8PathBuf::from_path_buf(path.to_path_buf())
        .map_err(|bad| io::Error::other(format!("temp path is not UTF-8: {bad:?}")))
}
