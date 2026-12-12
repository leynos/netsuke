//! Fast tests for bounded artefact sampling.
//!
//! Sampling decides whether "zero artefacts" is trustworthy, so these tests
//! prove what is counted and that every bound which stops the walk marks the
//! sample incomplete.

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use fs_set_times::{SystemTimeSpec, set_mtime};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::artefacts::{ArtefactLimits, sample};

/// Create a temporary target with a `deps` directory.
fn deps_fixture() -> Result<(tempfile::TempDir, Utf8PathBuf, Dir)> {
    let temp = tempfile::tempdir()?;
    let root = Utf8Path::from_path(temp.path())
        .context("temporary path is UTF-8")?
        .to_path_buf();
    let directory = Dir::open_ambient_dir(&root, ambient_authority())?;
    directory.create_dir_all("debug/deps")?;
    Ok((temp, root, directory))
}

#[test]
fn artefact_sampling_counts_only_deps_files() -> Result<()> {
    let (_temp, root, directory) = deps_fixture()?;
    directory.create_dir_all("debug/build/out")?;
    directory.write("debug/deps/a.rlib", b"a")?;
    directory.write("debug/deps/b.rmeta", b"b")?;
    directory.write("debug/build/out/generated", b"generated")?;
    directory.write("debug/unrelated", b"unrelated")?;

    let observed = sample(&root, ArtefactLimits::DEFAULT, UNIX_EPOCH)?;
    ensure!(
        observed.files == 2,
        "only files directly inside deps are artefacts, got {}",
        observed.files
    );
    ensure!(observed.complete, "the whole small tree was sampled");
    ensure!(
        observed.completed == 2,
        "files written after the epoch are completions, got {}",
        observed.completed
    );
    ensure!(
        observed.last_modified.is_some(),
        "a completion must carry its modification time"
    );

    let future = SystemTime::now() + Duration::from_secs(3_600);
    let none = sample(&root, ArtefactLimits::DEFAULT, future)?;
    ensure!(
        none.files == 2 && none.completed == 0,
        "files older than the run start are not completions, got {none:?}"
    );

    let bounded = sample(
        &root,
        ArtefactLimits {
            max_entries: 1,
            max_depth: 6,
        },
        UNIX_EPOCH,
    )?;
    ensure!(
        !bounded.complete,
        "a walk stopped at its entry cap must report incompleteness"
    );

    let shallow = sample(
        &root,
        ArtefactLimits {
            max_entries: 50_000,
            max_depth: 0,
        },
        UNIX_EPOCH,
    )?;
    ensure!(
        !shallow.complete,
        "a walk that cannot enter a directory must report incompleteness"
    );
    Ok(())
}

/// Set one fixture file's modification time to an absolute time.
fn set_modified_at(root: &Utf8Path, relative: &str, time: SystemTime) -> Result<()> {
    set_mtime(root.join(relative), SystemTimeSpec::Absolute(time))
        .context("set the fixture modification time")
}

/// Set one fixture file's modification time to an absolute Unix second.
fn set_modified(root: &Utf8Path, relative: &str, seconds: u64) -> Result<()> {
    set_modified_at(root, relative, UNIX_EPOCH + Duration::from_secs(seconds))
}

#[test]
fn completion_counts_a_replaced_artefact() -> Result<()> {
    let (_temp, root, directory) = deps_fixture()?;
    directory.write("debug/deps/a.rlib", b"old")?;
    set_modified(&root, "debug/deps/a.rlib", 1_000)?;
    let since = UNIX_EPOCH + Duration::from_secs(2_000);
    directory.write("debug/deps/a.rlib", b"new")?;
    set_modified(&root, "debug/deps/a.rlib", 3_000)?;

    let observed = sample(&root, ArtefactLimits::DEFAULT, since)?;

    ensure!(
        observed.files == 1,
        "the replaced artefact is still one file, got {observed:?}"
    );
    ensure!(
        observed.completed == 1,
        "a rewritten artefact must count as completed, got {observed:?}"
    );
    Ok(())
}

#[test]
fn completion_counts_an_addition_offset_by_a_deletion() -> Result<()> {
    let (_temp, root, directory) = deps_fixture()?;
    directory.write("debug/deps/a.rlib", b"a")?;
    directory.write("debug/deps/b.rlib", b"b")?;
    set_modified(&root, "debug/deps/a.rlib", 1_000)?;
    set_modified(&root, "debug/deps/b.rlib", 1_000)?;
    let since = UNIX_EPOCH + Duration::from_secs(2_000);
    directory.remove_file("debug/deps/a.rlib")?;
    directory.write("debug/deps/c.rlib", b"c")?;
    set_modified(&root, "debug/deps/c.rlib", 3_000)?;

    let observed = sample(&root, ArtefactLimits::DEFAULT, since)?;

    ensure!(
        observed.files == 2,
        "one deletion and one addition leave two files, got {observed:?}"
    );
    ensure!(
        observed.completed == 1,
        "the replacement must count even though the total is unchanged, got {observed:?}"
    );
    Ok(())
}

#[test]
fn a_pre_existing_start_second_artefact_is_ambiguous() -> Result<()> {
    let (_temp, root, directory) = deps_fixture()?;
    directory.write("debug/deps/a.rlib", b"old")?;
    let since = UNIX_EPOCH + Duration::from_secs(2_000) + Duration::from_millis(500);
    set_modified_at(
        &root,
        "debug/deps/a.rlib",
        UNIX_EPOCH + Duration::from_secs(2_000) + Duration::from_millis(100),
    )?;

    let observed = sample(&root, ArtefactLimits::DEFAULT, since)?;

    ensure!(
        observed.files == 1 && observed.completed == 0,
        "a pre-existing file is not a completion, got {observed:?}"
    );
    ensure!(
        !observed.complete,
        "a same-second pre-existing artefact is ambiguous, got {observed:?}"
    );
    Ok(())
}

#[test]
fn an_unopenable_target_is_an_error() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let directory = Dir::open_ambient_dir(root, ambient_authority())?;
    directory.write("target", b"not a directory")?;

    ensure!(
        sample(&root.join("target"), ArtefactLimits::DEFAULT, UNIX_EPOCH).is_err(),
        "a target that is not a directory must be an error"
    );
    Ok(())
}
