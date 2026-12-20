//! OBL-8: building an unrelated target is indistinguishable across fixtures.
//!
//! RFC 0025 section 9 requires that an unrelated invocation "starts no probes and
//! creates no state records", and ADR-0093 requires an end-to-end
//! unrelated-invocation case per admitted feature. The test annotates
//! `mixed-aggregate` with one per-node opt-in on `shout.txt`, then builds
//! `report.txt` and compares the whole observation with the same invocation on
//! the plain `three-command` project. If opting a node in changed any neighbour's
//! observable behaviour, the two observations would differ.
//!
//! Scope and reuse policy: local to the shallow-end acceptance crate.

use super::observation;
use anyhow::{Result, ensure};
use camino::Utf8Path;
use test_support::shallow_end::{ShallowEndObservation, TreeEntry};
use test_support::syscall_trace::execve::StartedProgram;

/// The fields of two observations that OBL-8 requires to be equal.
///
/// `.ninja_log` is compared by presence only, because its content records timing
/// and command ordering that legitimately differ between two runs. The build file
/// text is not compared, because it legitimately contains the opted-in edge.
#[derive(Debug)]
pub struct Comparable {
    /// The normalized Ninja argv.
    pub argv: Vec<String>,
    /// The commands Ninja planned.
    pub planned: Vec<String>,
    /// The run's standard output.
    pub stdout: String,
    /// The run's standard error.
    pub stderr: String,
    /// The workspace delta's added paths with their kind, file digest, or
    /// symlink target.
    pub delta_added: Vec<(String, String)>,
    /// The workspace delta's removed paths.
    pub delta_removed: Vec<String>,
    /// Whether `.ninja_log` is present.
    pub ninja_log_present: bool,
    /// Whether any proxy request was recorded.
    pub proxy_requests: usize,
    /// The traced programs, normalized, when the trace tier ran.
    pub trace_programs: Option<Vec<Vec<String>>>,
    /// The number of traced Internet connection attempts, when traced.
    pub trace_network: Option<usize>,
}

impl Comparable {
    /// Project an observation onto the fields OBL-8 compares.
    ///
    /// # Errors
    ///
    /// Returns an error when the portable tier recorded no Ninja invocation.
    pub fn of(observation: &ShallowEndObservation) -> Result<Self> {
        let invocation = observation.ninja.first();
        if observation.trace.is_none() && invocation.is_none() {
            anyhow::bail!("the portable tier should record one Ninja invocation");
        }
        let ninja_log_present = observation
            .delta
            .added
            .contains_key(Utf8Path::new(".ninja_log"));
        let delta_added = observation
            .delta
            .added
            .iter()
            .filter(|(path, _)| path.as_str() != ".ninja_log")
            .map(|(path, entry)| (path.to_string(), entry_signature(entry)))
            .collect();
        let trace_programs = observation.trace.as_ref().map(|trace| {
            let mut programs: Vec<Vec<String>> =
                trace.programs.iter().map(normalized_program).collect();
            programs.sort();
            programs
        });
        let trace_network = observation.trace.as_ref().map(|trace| trace.network.len());
        Ok(Self {
            argv: invocation.map_or_else(Vec::new, |recorded| {
                recorded
                    .argv
                    .iter()
                    .map(|argument| normalize_argument(argument))
                    .collect()
            }),
            planned: invocation.map_or_else(Vec::new, |recorded| recorded.planned_commands.clone()),
            stdout: observation.stdout.clone(),
            stderr: observation.stderr.clone(),
            delta_added,
            delta_removed: observation
                .delta
                .removed_paths()
                .iter()
                .map(ToString::to_string)
                .collect(),
            ninja_log_present,
            proxy_requests: observation.proxy_requests,
            trace_programs,
            trace_network,
        })
    }
}

/// Assert two observations are indistinguishable in the OBL-8 fields.
///
/// # Errors
///
/// Returns an error naming the first field that differs, or naming a generated
/// runtime-state path the feature did not declare.
pub fn assert_indistinguishable(
    plain: &ShallowEndObservation,
    annotated: &ShallowEndObservation,
    declared_state_paths: &[&str],
) -> Result<()> {
    for observation in [plain, annotated] {
        assert_no_undeclared_state(observation, declared_state_paths)?;
        ensure!(
            observation.delta.modified_paths().is_empty(),
            "the unrelated run should not modify existing workspace paths, but modified {:?}",
            observation.delta.modified_paths()
        );
    }
    let plain_view = Comparable::of(plain)?;
    let annotated_view = Comparable::of(annotated)?;
    ensure_same(
        "the Ninja argument vectors",
        &plain_view.argv,
        &annotated_view.argv,
    )?;
    ensure_same(
        "the planned commands",
        &plain_view.planned,
        &annotated_view.planned,
    )?;
    ensure_same(
        "standard output",
        &plain_view.stdout,
        &annotated_view.stdout,
    )?;
    ensure_same("standard error", &plain_view.stderr, &annotated_view.stderr)?;
    ensure_same(
        "the proxy request counts",
        &plain_view.proxy_requests,
        &annotated_view.proxy_requests,
    )?;
    ensure_same(
        "the added paths or kinds",
        &plain_view.delta_added,
        &annotated_view.delta_added,
    )?;
    ensure_same(
        "the removed paths",
        &plain_view.delta_removed,
        &annotated_view.delta_removed,
    )?;
    ensure_same(
        "the presence of .ninja_log",
        &plain_view.ninja_log_present,
        &annotated_view.ninja_log_present,
    )?;
    ensure_same(
        "the traced program sets",
        &plain_view.trace_programs,
        &annotated_view.trace_programs,
    )?;
    ensure_same(
        "the traced network attempt counts",
        &plain_view.trace_network,
        &annotated_view.trace_network,
    )?;
    Ok(())
}

/// Require one OBL-8 field to match in the plain and annotated runs.
fn ensure_same<T: PartialEq + std::fmt::Debug>(
    field: &str,
    plain: &T,
    annotated: &T,
) -> Result<()> {
    ensure!(
        plain == annotated,
        "{field} should match: plain {plain:?} versus annotated {annotated:?}"
    );
    Ok(())
}

/// Assert a run created no generated runtime state outside the declared paths.
fn assert_no_undeclared_state(
    observation: &ShallowEndObservation,
    declared_state_paths: &[&str],
) -> Result<()> {
    for path in observation.delta.added_paths() {
        let text = path.as_str();
        if !observation::is_generated_state_path(text) {
            continue;
        }
        ensure!(
            declared_state_paths
                .iter()
                .any(|declared| { text == *declared || text.starts_with(&format!("{declared}/")) }),
            "the run created undeclared generated runtime state at {text}"
        );
    }
    for observed in &observation.other_trees {
        ensure!(
            observed.delta.is_empty(),
            "the observed tree {} should be unchanged, but changed: {:?}",
            observed.name,
            observed.delta.added_paths()
        );
    }
    Ok(())
}

/// Return a stable comparable signature for a tree entry.
///
/// File content digests and symlink targets are included so an annotated run
/// that changes an added output's bytes or link destination differs from the
/// plain run even when both add the same paths.
fn entry_signature(entry: &TreeEntry) -> String {
    match entry {
        TreeEntry::File(digest) => format!("file:{digest}"),
        TreeEntry::Directory => "directory".to_owned(),
        TreeEntry::Symlink(target) => format!("symlink:{target}"),
        TreeEntry::Other => "other".to_owned(),
    }
}

/// Normalize one Ninja argument for comparison across workspaces.
fn normalize_argument(argument: &str) -> String {
    if Utf8Path::new(argument)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("ninja"))
    {
        "[BUILD_FILE]".to_owned()
    } else {
        argument.to_owned()
    }
}

/// Normalize one traced program for comparison across workspaces.
fn normalized_program(program: &StartedProgram) -> Vec<String> {
    program
        .argv
        .iter()
        .enumerate()
        .map(|(index, argument)| {
            if index == 0 {
                display_path(argument)
            } else if Utf8Path::new(argument)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ninja"))
            {
                "[BUILD_FILE]".to_owned()
            } else {
                argument.clone()
            }
        })
        .collect()
}

/// Return the display name of a program path.
fn display_path(path: &str) -> String {
    if path == "/bin/sh" {
        return "/bin/sh".to_owned();
    }
    Utf8Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), str::to_owned)
}
