//! Behavioural contract for the doc-coverage recipe's toolchain resolution.
//!
//! The recipe must pass an explicit `DOC_COVERAGE_TOOLCHAIN` unchanged, read
//! the channel through the shared reader when it is empty, and stop before
//! Python when the reader refuses. A fake `uv` records the arguments the real
//! recipe hands it, so the tests observe the value rather than matching text.
//!
//! Linux-only because [`Sandbox`] resolves its coreutils allowlist eagerly and
//! that list names `sha256sum`.

#![cfg(all(unix, target_os = "linux"))]

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use rstest::rstest;
use std::io::ErrorKind;
use std::process::Output;
use test_support::build_tools::{MakeInvocation, Sandbox, combined};
use test_support::{fs, write_exec_with_content};

use super::{read_repo_file, target_recipe};

/// The threshold the recipe should pass through to `doc-coverage.py`.
const THRESHOLD: &str = "80";
/// An explicit channel that must bypass the reader.
const EXPLICIT_TOOLCHAIN: &str = "nightly-2030-05-06";

/// A sandbox holding a fake `uv` that records its arguments.
struct DocCoverageHarness {
    /// The hermetic `PATH` and `HOME`, and the Make utilities.
    sandbox: Sandbox,
    /// Where the fake `uv` writes its argument list.
    uv_log: Utf8PathBuf,
}

impl DocCoverageHarness {
    /// Build the fake `uv` and its private log path.
    fn new() -> Result<Self> {
        let sandbox = Sandbox::new()?;
        let uv_log = sandbox.home().join("uv-arguments");
        write_exec_with_content(
            sandbox.bin().as_std_path(),
            "uv",
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$@\" > \"$UV_LOG\"\n",
        )?;
        Ok(Self { sandbox, uv_log })
    }

    /// Run the real `doc-coverage` recipe without its pytest prerequisite.
    ///
    /// `-o doc-coverage-test` marks the prerequisite old, so the recipe's own
    /// shell body runs while the unrelated pytest suite stays out of the test.
    fn run(&self, toolchain: Option<&str>, rust_toolchain_file: &Utf8Path) -> Result<Output> {
        discard_log(&self.uv_log)?;
        let mut invocation = MakeInvocation::new("doc-coverage")
            .argument("-o")
            .argument("doc-coverage-test")
            .variable("RUST_TOOLCHAIN_FILE", rust_toolchain_file)
            .variable("DOC_COVERAGE_THRESHOLD", THRESHOLD)
            .environment("UV_LOG", &self.uv_log);
        invocation = match toolchain {
            Some(value) => invocation.variable("DOC_COVERAGE_TOOLCHAIN", value),
            None => invocation.variable("DOC_COVERAGE_TOOLCHAIN", ""),
        };
        self.sandbox
            .run_make(&invocation)
            .context("run the doc-coverage recipe")
    }

    /// Read the fake `uv` arguments, failing if Python never ran.
    fn uv_arguments(&self) -> Result<Vec<String>> {
        let text = fs::read_to_string(self.uv_log.as_std_path())
            .context("read the fake uv argument log")?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    /// Require the fake `uv` to have received one toolchain value.
    fn ensure_toolchain(&self, expected: &str) -> Result<()> {
        let arguments = self.uv_arguments()?;
        ensure!(
            arguments.windows(2).any(|pair| match pair {
                [flag, value] => flag.as_str() == "--toolchain" && value.as_str() == expected,
                _ => false,
            }),
            "the recipe should pass --toolchain {expected:?}, got {arguments:?}"
        );
        Ok(())
    }
}

/// Remove a previous run's argument log, tolerating its absence.
fn discard_log(log: &Utf8Path) -> Result<()> {
    match fs::remove_file(log.as_std_path()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("remove stale {log}")),
    }
}

/// Read the committed channel with an independent TOML parser.
fn pinned_channel() -> Result<String> {
    let manifest: toml::Value = read_repo_file(Utf8Path::new("rust-toolchain.toml"))?
        .parse()
        .context("parse rust-toolchain.toml")?;
    manifest
        .get("toolchain")
        .and_then(|toolchain| toolchain.get("channel"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .context("rust-toolchain.toml should pin a channel")
}

#[test]
fn explicit_doc_coverage_toolchain_bypasses_the_reader() -> Result<()> {
    let harness = DocCoverageHarness::new()?;
    let missing = harness.sandbox.home().join("missing-rust-toolchain.toml");
    let output = harness.run(Some(EXPLICIT_TOOLCHAIN), &missing)?;
    ensure!(
        output.status.success(),
        "an explicit toolchain must not need the file: {}",
        combined(&output)
    );
    harness.ensure_toolchain(EXPLICIT_TOOLCHAIN)
}

#[test]
fn empty_doc_coverage_toolchain_uses_the_reader_channel() -> Result<()> {
    let harness = DocCoverageHarness::new()?;
    let output = harness.run(None, Utf8Path::new("rust-toolchain.toml"))?;
    ensure!(
        output.status.success(),
        "the committed file should reach the fake uv: {}",
        combined(&output)
    );
    harness.ensure_toolchain(&pinned_channel()?)
}

#[rstest]
#[case::missing(None, "cannot read toolchain file")]
#[case::invalid_channel(
    Some("[toolchain]\nchannel = \"stable\"\n"),
    "invalid channel \"stable\""
)]
fn a_refused_toolchain_file_stops_before_python(
    #[case] contents: Option<&str>,
    #[case] diagnostic: &str,
) -> Result<()> {
    let harness = DocCoverageHarness::new()?;
    let path = match contents {
        Some(text) => {
            let path = harness.sandbox.home().join("invalid-rust-toolchain.toml");
            fs::write(path.as_std_path(), text)?;
            path
        }
        None => harness.sandbox.home().join("missing-rust-toolchain.toml"),
    };
    let output = harness.run(None, &path)?;
    ensure!(
        !output.status.success(),
        "the recipe should stop on a refused file: {}",
        combined(&output)
    );
    let diagnostic_text = combined(&output);
    ensure!(
        diagnostic_text.contains("toolchain:"),
        "the failure should carry the reader diagnostic: {diagnostic_text}"
    );
    ensure!(
        diagnostic_text.contains(diagnostic),
        "the failure should name {diagnostic:?}: {diagnostic_text}"
    );
    ensure!(
        !harness.uv_log.as_std_path().exists(),
        "the Python script must not run after a refused toolchain file"
    );
    Ok(())
}

#[test]
fn doc_coverage_recipe_keeps_the_guard_and_reader_fallback() -> Result<()> {
    let makefile = read_repo_file(Utf8Path::new("Makefile"))?;
    let recipe = target_recipe(&makefile, "doc-coverage")
        .context("Makefile should declare a doc-coverage target")?;
    ensure!(
        recipe.contains("if [ -z \"$$toolchain\" ]; then"),
        "the recipe must keep the empty-toolchain branch: {recipe:?}"
    );
    ensure!(
        recipe.contains("|| exit $$?"),
        "the recipe must keep the reader failure guard: {recipe:?}"
    );
    Ok(())
}
