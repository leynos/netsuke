//! Fast tests for bounded artefact sampling.
//!
//! Sampling decides whether "zero artefacts" is trustworthy, so these tests
//! prove what is counted and that every bound which stops the walk marks the
//! sample incomplete.

use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::artefacts::{ArtefactLimits, sample};

#[test]
fn artefact_sampling_counts_only_deps_files() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = Utf8Path::from_path(temp.path()).context("temporary path is UTF-8")?;
    let directory = Dir::open_ambient_dir(root, ambient_authority())?;
    directory.create_dir_all("debug/deps")?;
    directory.create_dir_all("debug/build/out")?;
    directory.write("debug/deps/a.rlib", b"a")?;
    directory.write("debug/deps/b.rmeta", b"b")?;
    directory.write("debug/build/out/generated", b"generated")?;
    directory.write("debug/unrelated", b"unrelated")?;

    let observed = sample(root, ArtefactLimits::DEFAULT);
    ensure!(
        observed.files == 2,
        "only files directly inside deps are artefacts, got {}",
        observed.files
    );
    ensure!(observed.complete, "the whole small tree was sampled");

    let bounded = sample(
        root,
        ArtefactLimits {
            max_entries: 1,
            max_depth: 6,
        },
    );
    ensure!(
        !bounded.complete,
        "a walk stopped at its entry cap must report incompleteness"
    );

    let shallow = sample(
        root,
        ArtefactLimits {
            max_entries: 50_000,
            max_depth: 0,
        },
    );
    ensure!(
        !shallow.complete,
        "a walk that cannot enter a directory must report incompleteness"
    );
    Ok(())
}
