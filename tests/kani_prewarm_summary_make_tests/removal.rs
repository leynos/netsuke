//! Recipe tests for record removal and fixture placement.

use anyhow::{Result, ensure};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::{Prepared, RecordMode, combined, prepare};

#[test]
fn the_recipe_removes_a_prior_record() -> Result<()> {
    let prepared = prepare(RecordMode::Missing)?;
    let directory = Dir::open_ambient_dir(prepared.sandbox.home(), ambient_authority())?;
    directory.write("record.json", b"{\"schema\": \"stale\"}")?;

    let output = prepared.run(RecordMode::Missing, None)?;
    let text = combined(&output);

    ensure!(
        directory.read_to_string("record.json").is_err(),
        "the recipe must remove the prior record"
    );
    ensure!(
        text.contains("record=unavailable reason=missing"),
        "the summary must report the record as missing, got: {text}"
    );
    Ok(())
}

/// The record path and the phase log are test fixtures, not tracked files.
#[test]
fn the_fixture_paths_are_outside_the_checkout() -> Result<()> {
    let prepared = Prepared::new()?;
    let record = Utf8Path::new(prepared.record.as_str());
    ensure!(
        record.starts_with(prepared.sandbox.home()),
        "the record must live in the sandbox home, got {record}"
    );
    Ok(())
}
