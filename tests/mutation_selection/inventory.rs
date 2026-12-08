//! Observe what `cargo-mutants` actually selects, and attribute it.
//!
//! The tool is the oracle. This module runs it with `--list --json`, parses the
//! structured records, and attributes each record to the designated
//! implementation whose lines contain the record's mutation site. It does not
//! reproduce any part of the tool's selection logic: a record is either in the
//! output or it is not.
//!
//! `--list` enumerates without compiling or running a mutant, which is what
//! makes this usable as a pre-merge check: it answers "what would the lane
//! mutate?" in seconds. It does **not** establish that a mutant is killed, nor
//! that any Kani proof holds; those remain the mutation lane's and the proof
//! lane's business.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use test_support::bounded_process::limited::output_within_limited;

use super::subject::containing;

/// One mutation `cargo-mutants` reported, reduced to what the contract needs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Record {
    /// Line of the mutation site relative to the first line of the
    /// implementation containing it.
    ///
    /// Relative rather than absolute because the counterfactual is a different
    /// copy of the same file: removing an exclusion attribute shifts every line
    /// below it, and comparing absolute lines would report a difference where
    /// only the offset moved.
    pub offset: usize,
    /// The replacement the tool would apply, which distinguishes the several
    /// mutations a single method can carry.
    pub replacement: String,
}

/// The tool's JSON record. Only the fields the contract reads.
#[derive(Debug, Deserialize)]
struct Raw {
    /// 1-based start position of the mutation site.
    span: Position,
    /// The replacement text.
    replacement: String,
}

/// A start position in the tool's JSON.
#[derive(Debug, Deserialize)]
struct Position {
    /// Start of the mutation site.
    start: LineColumn,
}

/// A line and column pair.
#[derive(Debug, Deserialize)]
struct LineColumn {
    /// 1-based line.
    line: usize,
}

/// The selection a `--list` run observed, grouped by designated subject.
#[derive(Debug, Default)]
pub struct Inventory {
    /// Records attributed to each subject label.
    pub by_label: Vec<(&'static str, Vec<Record>)>,
}

impl Inventory {
    /// The records attributed to `label`.
    #[must_use]
    pub fn of(&self, label: &str) -> &[Record] {
        self.by_label
            .iter()
            .find(|(name, _)| *name == label)
            .map_or(&[], |(_, records)| records.as_slice())
    }
}

/// Run `cargo mutants --list --json` in `root` and attribute its output.
///
/// `selection_args` are the lane's own selection arguments — the `--file`,
/// `--exclude` and feature flags it would use — so the observation is of the
/// lane, not of a private configuration.
///
/// # Errors
///
/// Returns an error when the tool is absent, exits unsuccessfully, exceeds the
/// deadline, or emits output that is not the expected JSON array. An empty
/// array is *not* an error here: whether it satisfies the contract is the
/// caller's decision, and an empty inventory is exactly what a defect looks
/// like.
pub fn observe(root: &Path, selection_args: &[String]) -> Result<Inventory> {
    observe_with(Command::new("cargo"), root, selection_args)
}

/// Run a pre-built command as the mutation probe.
///
/// The `mutants` subcommand and the `--list --json` probe are appended here,
/// in the same function the production path uses, so the recording test
/// observes the invocation shape rather than a private copy of it. The seam
/// takes a whole command rather than a program path because the recorder is a
/// script run through an interpreter, which needs no executable bit; the
/// capability filesystem has no way to set one. The program name itself
/// (`cargo`) and its `PATH` lookup are not exercised by an explicitly invoked
/// shell, which is why this seam covers argument construction only.
///
/// # Errors
///
/// As [`observe`].
pub fn observe_with(
    mut command: Command,
    root: &Path,
    selection_args: &[String],
) -> Result<Inventory> {
    command
        .arg("mutants")
        .arg("--list")
        .arg("--json")
        .args(selection_args)
        .current_dir(root);

    let stdout = run_probe(
        command,
        root,
        OBSERVE_DEADLINE,
        super::catalogue::STREAM_LIMIT,
    )?;
    let text = String::from_utf8(stdout).context("cargo-mutants emitted non-UTF-8 JSON")?;
    parse(&text, root)
}

/// Run a configured probe and return its standard output.
///
/// The deadline and the per-stream cap are the caller's, because the wider
/// exclusion check shares one elapsed budget across several probes. A failed
/// exit is an observation error that carries the tool's own diagnostic, not a
/// policy finding: a crash or a missing tool is not evidence about exclusions.
///
/// # Errors
///
/// Returns an error when the command cannot be started, outlives `deadline`,
/// writes more than `stream_limit` bytes to either stream, or exits
/// unsuccessfully.
pub(super) fn run_probe(
    mut command: Command,
    root: &Path,
    deadline: Duration,
    stream_limit: usize,
) -> Result<Vec<u8>> {
    let output = output_within_limited(&mut command, deadline, stream_limit)
        .with_context(|| format!("run the mutation probe in {}", root.display()))?;
    ensure!(
        output.status.success(),
        "the mutation probe failed in {}: {}",
        root.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output.stdout)
}

/// How long one `--list` invocation may take.
///
/// Enumeration parses the tree and asks Cargo for metadata; it compiles
/// nothing. The bound is generous enough for a cold metadata run on a loaded
/// host and short enough that a hung tool fails the target rather than the CI
/// job.
const OBSERVE_DEADLINE: Duration = Duration::from_secs(180);

/// Parse the tool's JSON array and attribute every record.
fn parse(json: &str, root: &Path) -> Result<Inventory> {
    let raw: Vec<Raw> = serde_json::from_str(json).with_context(|| {
        format!(
            "cargo-mutants did not emit a JSON array of mutants in {}",
            root.display()
        )
    })?;
    let subjects = super::subject::locate(&read_graph(root)?)?;

    let mut by_label: Vec<(&'static str, Vec<Record>)> = subjects
        .iter()
        .map(|subject| (subject.label, Vec::new()))
        .collect();
    for record in raw {
        let line = record.span.start.line;
        let entry = Record {
            offset: containing(&subjects, line).map_or(line, |subject| line - subject.start),
            replacement: record.replacement,
        };
        // A mutation outside every designated implementation is simply not
        // part of this contract: the subject table pins fourteen
        // implementations, not the file's whole inventory.
        if let Some(subject) = containing(&subjects, line)
            && let Some((_, records)) = by_label
                .iter_mut()
                .find(|(label, _)| *label == subject.label)
        {
            records.push(entry);
        }
    }
    for (_, records) in &mut by_label {
        records.sort();
    }
    Ok(Inventory { by_label })
}

/// Read the graph module from `root`.
fn read_graph(root: &Path) -> Result<String> {
    super::files::read(root, super::GRAPH_MODULE)
}
