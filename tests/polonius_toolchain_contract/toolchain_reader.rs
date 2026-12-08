//! Fixture matrix for the one strict toolchain-channel reader.
//!
//! Three consumers read the application pin: the resolver composite action,
//! `scripts/read-toolchain-channel.sh` directly, and `pinned_toolchain` in
//! `scripts/build-tools-common.sh`. They must agree on every document — the
//! same channel when it is valid, and a refusal from all three when it is not
//! — because a consumer that accepts a document another rejects provisions a
//! compiler no other path selected.
//!
//! The cases run the real resolver body, the real reader and the real
//! `pinned_toolchain` under Bash rather than matching their text.

#![cfg(unix)]

use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use cap_std::ambient_authority;
use cap_std::fs_utf8::Dir;
use rstest::rstest;
use serde_yaml::Value as YamlValue;
use std::process::{Command, Output};

use crate::makefile::read_repo_file;

mod toolchain_fixtures;
use toolchain_fixtures::{
    BOUNDARY_WHITESPACE, CHANNEL, CHANNEL_IN_ANOTHER_TABLE, CHANNEL_LESS,
    CHANNEL_ONLY_IN_ANOTHER_TABLE, COMMENTS, COMPONENTS_INLINE, COMPONENTS_MULTILINE, CRLF,
    DAY_OUT_OF_RANGE, DOTTED_KEY, DUPLICATE_CHANNEL, DUPLICATE_CHANNEL_ARRAY, DUPLICATE_TABLE,
    EMPTY, ESCAPED_QUOTE_COMMENT, MALFORMED_HEADER, MALFORMED_VALUE, MISSING, MONTH_OUT_OF_RANGE,
    MULTILINE_STRING, NO_TOOLCHAIN_TABLE, OTHER_KEYS, PLAIN, QUOTED_BRACKETS, SINGLE_QUOTED,
    STABLE, TRAILING_TEXT, UNDATED_NIGHTLY, UNQUOTED,
};

/// The resolver body read from its composite action.
fn resolver_script() -> Result<String> {
    let path = Utf8Path::new(".github/actions/resolve-toolchain/action.yml");
    let action: YamlValue =
        serde_yaml::from_str(&read_repo_file(path)?).context("parse resolve-toolchain action")?;
    action
        .get("runs")
        .and_then(|runs| runs.get("steps"))
        .and_then(YamlValue::as_sequence)
        .and_then(|steps| {
            steps
                .iter()
                .find_map(|step| step.get("run").and_then(YamlValue::as_str))
        })
        .map(str::to_owned)
        .context("resolve-toolchain should run a script")
}

/// Stage a scratch workspace holding the shared reader and, when supplied, a
/// `rust-toolchain.toml` fixture.
fn staged_scratch(document: Option<&str>) -> Result<tempfile::TempDir> {
    let scratch = tempfile::tempdir().context("create a scratch directory")?;
    let root = Utf8Path::from_path(scratch.path()).context("scratch path should be UTF-8")?;
    let dir =
        Dir::open_ambient_dir(root, ambient_authority()).context("open the scratch directory")?;
    dir.create_dir("scripts")?;
    dir.write(
        "scripts/read-toolchain-channel.sh",
        read_repo_file(Utf8Path::new("scripts/read-toolchain-channel.sh"))?,
    )?;
    dir.write(
        "scripts/build-tools-common.sh",
        read_repo_file(Utf8Path::new("scripts/build-tools-common.sh"))?,
    )?;
    if let Some(contents) = document {
        dir.write("rust-toolchain.toml", contents)?;
    }
    Ok(scratch)
}

/// Run the resolver body in a staged workspace and read what it exported.
///
/// Returns whether it succeeded and what it appended to `GITHUB_ENV`, read
/// after failures too. The body resolves the reader from `$PWD`, which is the
/// scratch directory here, so the fixture is the only file it can read.
fn run_resolver(script: &str, document: Option<&str>) -> Result<(bool, String)> {
    let scratch = staged_scratch(document)?;
    let root = Utf8Path::from_path(scratch.path()).context("scratch path should be UTF-8")?;
    let dir =
        Dir::open_ambient_dir(root, ambient_authority()).context("open the scratch directory")?;
    dir.write("github-env", "")?;
    let status = Command::new("bash")
        .arg("-c")
        .arg(script)
        .current_dir(scratch.path())
        .env("GITHUB_ENV", scratch.path().join("github-env"))
        .status()
        .context("run the resolver with bash")?;
    Ok((status.success(), dir.read_to_string("github-env")?))
}

/// Run one of the two directory-based consumers in a staged workspace.
fn run_consumer(run: &str, document: Option<&str>) -> Result<Output> {
    let scratch = staged_scratch(document)?;
    Command::new("bash")
        .arg("-c")
        .arg(run)
        .current_dir(scratch.path())
        .env("RUST_TOOLCHAIN_FILE", "rust-toolchain.toml")
        .output()
        .context("run a toolchain consumer")
}

/// The two directory-based consumers, each with the shell body that runs it.
const CONSUMERS: [(&str, &str); 2] = [
    (
        "reader",
        "bash scripts/read-toolchain-channel.sh rust-toolchain.toml",
    ),
    (
        "pinned_toolchain",
        ". scripts/build-tools-common.sh; pinned_toolchain",
    ),
];

/// Run both directory-based consumers over one document.
fn consumer_outputs(document: Option<&str>) -> Result<Vec<(&'static str, Output)>> {
    CONSUMERS
        .iter()
        .map(|(name, run)| Ok((*name, run_consumer(run, document)?)))
        .collect()
}

#[rstest]
#[case::plain(PLAIN)]
#[case::boundary_whitespace(BOUNDARY_WHITESPACE)]
#[case::comments(COMMENTS)]
#[case::components_inline(COMPONENTS_INLINE)]
#[case::components_multiline(COMPONENTS_MULTILINE)]
#[case::crlf(CRLF)]
#[case::channel_in_another_table(CHANNEL_IN_ANOTHER_TABLE)]
#[case::quoted_brackets(QUOTED_BRACKETS)]
#[case::escaped_quote_comment(ESCAPED_QUOTE_COMMENT)]
#[case::other_keys(OTHER_KEYS)]
fn every_consumer_resolves_a_valid_document(#[case] document: &str) -> Result<()> {
    let (succeeded, exported) = run_resolver(&resolver_script()?, Some(document))?;
    ensure!(
        succeeded,
        "the resolver should accept `{document:?}`, exported `{exported:?}`"
    );
    ensure!(
        exported == format!("NETSUKE_RUST_TOOLCHAIN={CHANNEL}\n"),
        "the resolver should export {CHANNEL}, exported `{exported:?}`"
    );

    for (name, output) in consumer_outputs(Some(document))? {
        let stdout = String::from_utf8_lossy(&output.stdout);
        ensure!(
            output.status.success(),
            "{name} should accept `{document:?}`, stderr `{}`",
            String::from_utf8_lossy(&output.stderr)
        );
        ensure!(
            stdout.trim() == CHANNEL,
            "{name} should print {CHANNEL}, printed `{}`",
            stdout.trim()
        );
    }
    Ok(())
}

#[rstest]
#[case::missing(MISSING)]
#[case::channel_less(CHANNEL_LESS)]
#[case::no_toolchain_table(NO_TOOLCHAIN_TABLE)]
#[case::duplicate_table(DUPLICATE_TABLE)]
#[case::duplicate_channel(DUPLICATE_CHANNEL)]
#[case::duplicate_channel_array(DUPLICATE_CHANNEL_ARRAY)]
#[case::channel_only_in_another_table(CHANNEL_ONLY_IN_ANOTHER_TABLE)]
#[case::dotted_key(DOTTED_KEY)]
#[case::multiline_string(MULTILINE_STRING)]
#[case::single_quoted(SINGLE_QUOTED)]
#[case::unquoted(UNQUOTED)]
#[case::empty(EMPTY)]
#[case::stable(STABLE)]
#[case::undated_nightly(UNDATED_NIGHTLY)]
#[case::month_out_of_range(MONTH_OUT_OF_RANGE)]
#[case::day_out_of_range(DAY_OUT_OF_RANGE)]
#[case::trailing_text(TRAILING_TEXT)]
#[case::malformed_header(MALFORMED_HEADER)]
#[case::malformed_value(MALFORMED_VALUE)]
fn every_consumer_refuses_an_invalid_document(#[case] document: Option<&str>) -> Result<()> {
    let (succeeded, exported) = run_resolver(&resolver_script()?, document)?;
    ensure!(
        !succeeded && exported.is_empty(),
        "the resolver should refuse `{document:?}` and export nothing, got \
         success={succeeded} exported={exported:?}"
    );

    for (name, output) in consumer_outputs(document)? {
        ensure!(
            !output.status.success(),
            "{name} should refuse `{document:?}`, printed `{}`",
            String::from_utf8_lossy(&output.stdout)
        );
    }
    Ok(())
}

#[test]
fn the_reader_needs_only_bash_builtins() -> Result<()> {
    let scratch = staged_scratch(Some(PLAIN))?;
    let output = Command::new("/bin/bash")
        .args(["scripts/read-toolchain-channel.sh", "rust-toolchain.toml"])
        .current_dir(scratch.path())
        .env("PATH", "/nonexistent")
        .env("HOME", scratch.path())
        .output()
        .context("run the reader without external utilities")?;
    ensure!(
        output.status.success(),
        "the reader should not need PATH utilities, stderr `{}`",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(
        String::from_utf8_lossy(&output.stdout).trim() == CHANNEL,
        "the reader should print {CHANNEL} without PATH utilities"
    );
    Ok(())
}

#[test]
fn the_reader_agrees_with_the_committed_toml_document() -> Result<()> {
    let manifest: toml::Value = read_repo_file(Utf8Path::new("rust-toolchain.toml"))?
        .parse()
        .context("parse rust-toolchain.toml")?;
    let expected = manifest
        .get("toolchain")
        .and_then(|toolchain| toolchain.get("channel"))
        .and_then(toml::Value::as_str)
        .context("rust-toolchain.toml should pin a channel")?;

    let output = Command::new("bash")
        .args(["scripts/read-toolchain-channel.sh", "rust-toolchain.toml"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .context("run the shared reader over the committed file")?;
    ensure!(
        output.status.success(),
        "the shared reader should accept the committed file, stderr `{}`",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(
        String::from_utf8_lossy(&output.stdout).trim() == expected,
        "the reader should agree with the toml crate: reader `{}`, toml `{expected}`",
        String::from_utf8_lossy(&output.stdout).trim()
    );
    Ok(())
}
