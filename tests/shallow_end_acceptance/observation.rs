//! Assertions over one shallow-end observation.
//!
//! Each helper answers one RM-b question — did the run make one Ninja call with
//! the expected plan, did it write only its declared outputs, did it print only
//! default diagnostics, did it reach no network — and reports the evidence that
//! decided it. They take the whole observation so a failure can name what was
//! seen rather than only what was expected.
//!
//! Scope and reuse policy: local to the shallow-end acceptance crate. The
//! permitted-path and permitted-utility sets are the fixture's declarations,
//! supplied by the caller, so the policy that distinguishes a declared effect
//! from contagion stays here rather than in the harness.

use super::diagnostics;
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use std::collections::BTreeMap;
use test_support::shallow_end::{
    ShallowEndObservation, ShallowEndWorkspace, TreeEntry, WITNESS_VALUE,
};

/// The paths a shallow-end run always adds to its workspace, beyond its outputs.
///
/// `.ninja_log` is Ninja's own record of what it ran; Netsuke sets no `builddir`,
/// so Ninja writes it in the build root. It is an axiom of the tier (A-2), not a
/// Netsuke effect.
pub const NINJA_LOG: &str = ".ninja_log";

/// Generated-state scaffolding a run may create for an executable action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateScaffolding {
    /// The fixture declares no executable action, so no generated-state path is
    /// permitted.
    None,
    /// Ninja prepares the empty `.netsuke` and `.netsuke/phony` parent
    /// directories for an ADR-0084 hidden output of an executable action.
    ExecutablePhony,
}

impl StateScaffolding {
    /// Return the empty directories this policy permits.
    const fn directories(self) -> &'static [&'static str] {
        match self {
            Self::None => &[],
            Self::ExecutablePhony => &[".netsuke", ".netsuke/phony"],
        }
    }
}

/// Assert the run succeeded and the workspace delta is its declared outputs
/// plus Ninja's log and any permitted generated-state scaffolding.
///
/// Every other observed tree — `HOME`, the four XDG directories, and `TMPDIR` —
/// must be unchanged: Netsuke writes only its declared outputs, removes its
/// temporary build file, and creates no generated runtime state except the
/// empty directories `scaffolding` permits. Those directories exist only for
/// Ninja's ADR-0084 executable-phony hidden-output scaffolding; a file beneath
/// them is still a violation.
///
/// # Errors
///
/// Returns an error naming the status, the standard error, an unexpected path,
/// generated runtime state, a permitted scaffolding path that is not a
/// directory, or an observed tree that changed.
pub fn assert_filesystem_closure(
    observation: &ShallowEndObservation,
    declared_outputs: &[&str],
    scaffolding: StateScaffolding,
) -> Result<()> {
    observation.ensure_succeeded()?;
    let delta = &observation.delta;
    assert_no_generated_runtime_state(delta, scaffolding)?;

    let mut expected: BTreeMap<Utf8PathBuf, usize> = declared_outputs
        .iter()
        .map(|path| (Utf8PathBuf::from(path), 1))
        .collect();
    expected.insert(Utf8PathBuf::from(NINJA_LOG), 1);
    let mut added: BTreeMap<Utf8PathBuf, usize> = delta
        .added_paths()
        .into_iter()
        .map(|path| (path, 1))
        .collect();
    for directory in scaffolding.directories() {
        let path = Utf8PathBuf::from(directory);
        if let Some(entry) = delta.added.get(&path) {
            ensure!(
                *entry == TreeEntry::Directory,
                "the permitted generated-state path {directory} should be a directory, but recorded {entry:?}"
            );
            added.remove(&path);
        }
    }
    ensure!(
        added == expected,
        "the workspace should add exactly {expected:?}, but added {added:?}"
    );
    ensure!(
        delta.removed_paths().is_empty(),
        "the run removed paths {:?}, but a build should remove nothing",
        delta.removed_paths()
    );
    ensure!(
        delta.modified_paths().is_empty(),
        "the run modified paths {:?}, but a build should modify only paths it adds",
        delta.modified_paths()
    );

    for observed in &observation.other_trees {
        ensure!(
            observed.delta.is_empty(),
            "the observed tree {} should be unchanged, but changed: added {:?}, modified {:?}, removed {:?}",
            observed.name,
            observed.delta.added_paths(),
            observed.delta.modified_paths(),
            observed.delta.removed_paths()
        );
    }
    Ok(())
}

/// Assert the workspace created no generated runtime state outside the
/// permitted scaffolding directories.
///
/// The permitted entries must be the empty `.netsuke` and `.netsuke/phony`
/// parent directories Ninja prepares for ADR-0084 hidden outputs. They never
/// excuse a file or any other `.netsuke` path.
///
/// # Errors
///
/// Returns an error naming the state path that appeared.
pub fn assert_no_generated_runtime_state(
    delta: &test_support::shallow_end::TreeDelta,
    scaffolding: StateScaffolding,
) -> Result<()> {
    let allowed = scaffolding.directories();
    let offending: Vec<String> = delta
        .added_paths()
        .into_iter()
        .filter(|path| {
            let text = path.as_str();
            is_generated_state_path(text) && !allowed.contains(&text)
        })
        .map(|path| path.to_string())
        .collect();
    ensure!(
        offending.is_empty(),
        "the run created generated runtime state at {}",
        offending.join(", ")
    );
    Ok(())
}

/// Report whether `path` is Netsuke's generated runtime state directory or a
/// path below it.
#[must_use]
pub fn is_generated_state_path(path: &str) -> bool {
    path == ".netsuke" || path.starts_with(".netsuke/")
}

/// Assert the run made no proxy request and attempted no Internet connection.
///
/// # Errors
///
/// Returns an error naming the recorded request or the traced address.
pub fn assert_no_network(observation: &ShallowEndObservation) -> Result<()> {
    ensure!(
        observation.proxy_requests == 0,
        "the run should send no proxy request, but the tripwire recorded {}",
        observation.proxy_requests
    );
    if let Some(trace) = &observation.trace {
        ensure!(
            trace.network.is_empty(),
            "the trace should show no Internet connection, but recorded {:?}",
            trace.network
        );
    }
    Ok(())
}

/// Assert the default diagnostics hold only allowlisted lines.
///
/// # Errors
///
/// Returns an error quoting the first rejected standard-error line.
pub fn assert_default_diagnostics(observation: &ShallowEndObservation) -> Result<()> {
    if let Some(rejected) = diagnostics::first_rejected(&observation.stderr) {
        anyhow::bail!("{rejected}\nfull standard error:\n{}", observation.stderr);
    }
    Ok(())
}

/// Assert the portable tier recorded one Ninja invocation of the expected shape.
///
/// OBL-2 fixes the invocation: one call, `-f <TMPDIR>/netsuke.XXXXXX.ninja`,
/// with no `-j`, no `--`, the workspace as working directory, and the witness
/// variable forwarded unchanged.
///
/// # Errors
///
/// Returns an error naming the count, argv, working directory, witness, or plan
/// status that differed.
pub fn assert_portable_invocation(
    observation: &ShallowEndObservation,
    workspace: &ShallowEndWorkspace,
) -> Result<()> {
    ensure!(
        observation.ninja.len() == 1,
        "the portable tier should record exactly one Ninja invocation, got {}",
        observation.ninja.len()
    );
    let invocation = observation
        .ninja
        .first()
        .context("the portable tier should record one Ninja invocation")?;
    let [flag, build_file] = invocation.argv.as_slice() else {
        anyhow::bail!(
            "Ninja should be invoked as `-f <BUILD_FILE>`, got {:?}",
            invocation.argv
        );
    };
    ensure!(
        flag.as_str() == "-f",
        "Ninja should be invoked as `-f <BUILD_FILE>`, got {:?}",
        invocation.argv
    );
    let build_path = Utf8Path::new(build_file.as_str());
    ensure!(
        build_path.starts_with(workspace.tmp()),
        "the Ninja build file should live under TMPDIR {}, got {build_path}",
        workspace.tmp()
    );
    ensure!(
        build_path.file_name().is_some_and(|name| {
            name.starts_with("netsuke.")
                && Utf8Path::new(name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("ninja"))
        }),
        "the Ninja build file should be a temporary netsuke.*.ninja, got {build_path}"
    );
    ensure!(
        invocation.working_directory == workspace.workspace().as_str(),
        "Ninja should run in the workspace {}, got {}",
        workspace.workspace(),
        invocation.working_directory
    );
    ensure!(
        invocation.witness.as_deref() == Some(WITNESS_VALUE),
        "Ninja should see the witness variable {WITNESS_VALUE:?}, got {:?}",
        invocation.witness
    );
    ensure!(
        invocation.plan_succeeded,
        "the shim should have recorded a successful `ninja -t commands` plan"
    );
    Ok(())
}

/// Assert Ninja planned exactly `expected`, preserving command multiplicity.
///
/// The plan is compared as sorted vectors rather than a set because
/// `ninja -t commands` orders by depth-first traversal, which is an
/// implementation detail; execution order belongs to the trace tier. Sorted
/// vectors keep duplicates, so an extra hidden edge repeating a command fails.
///
/// # Errors
///
/// Returns an error when the recorded plan is absent or differs.
pub fn assert_planned_commands(
    observation: &ShallowEndObservation,
    expected: &[&str],
) -> Result<()> {
    let invocation = observation
        .ninja
        .first()
        .context("the portable tier should record one Ninja invocation")?;
    let mut planned: Vec<&str> = invocation
        .planned_commands
        .iter()
        .map(String::as_str)
        .collect();
    planned.sort_unstable();
    let mut expected_sorted: Vec<&str> = expected.to_vec();
    expected_sorted.sort_unstable();
    ensure!(
        planned == expected_sorted,
        "the plan should be {expected_sorted:?}, but Ninja planned {planned:?}"
    );
    Ok(())
}

/// Assert a declared output holds exactly `expected`.
///
/// # Errors
///
/// Returns an error when the file is absent or holds different content.
pub fn assert_output_contents(workspace: &Utf8Path, output: &str, expected: &str) -> Result<()> {
    let path = workspace.join(output);
    let actual = test_support::fs::read_to_string(&path)
        .with_context(|| format!("read the declared output {path}"))?;
    ensure!(
        actual == expected,
        "the output {output} should hold {expected:?}, but held {actual:?}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Unit cases for planned-command multiplicity checks.

    use super::assert_planned_commands;
    use camino::Utf8PathBuf;
    use std::collections::BTreeMap;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    use test_support::shallow_end::{NinjaInvocation, ShallowEndObservation, TreeDelta};

    /// Build an observation whose single Ninja invocation planned `planned`.
    fn observation_with_plan(planned: &[&str]) -> ShallowEndObservation {
        ShallowEndObservation {
            status: ExitStatus::from_raw(0),
            stdout: String::new(),
            stderr: String::new(),
            ninja: vec![NinjaInvocation {
                argv: Vec::new(),
                working_directory: String::new(),
                witness: None,
                build_file: String::new(),
                planned_commands: planned
                    .iter()
                    .map(|command| (*command).to_owned())
                    .collect(),
                plan_succeeded: true,
            }],
            delta: TreeDelta {
                root: Utf8PathBuf::from("/workspace"),
                added: BTreeMap::new(),
                modified: BTreeMap::new(),
                removed: Vec::new(),
            },
            other_trees: Vec::new(),
            proxy_requests: 0,
            proxy_request_lines: Vec::new(),
            proxy_port: 0,
            trace: None,
        }
    }

    #[test]
    fn an_extra_copy_of_a_planned_command_is_rejected() {
        let command = "echo 'report' > report.txt";
        let observation = observation_with_plan(&[command, command]);
        let error = assert_planned_commands(&observation, &[command])
            .expect_err("a duplicated planned command must fail the comparison");
        assert!(
            error.to_string().contains(command),
            "the failure should name the duplicated command {command:?}, got {error}"
        );
    }

    #[test]
    fn a_missing_duplicate_of_a_planned_command_is_rejected() {
        let command = "echo 'report' > report.txt";
        let observation = observation_with_plan(&[command]);
        let error = assert_planned_commands(&observation, &[command, command])
            .expect_err("a missing duplicate planned command must fail the comparison");
        assert!(
            error.to_string().contains(command),
            "the failure should name the missing command {command:?}, got {error}"
        );
    }

    #[test]
    fn equal_planned_command_multiplicity_is_accepted() {
        let command = "echo 'report' > report.txt";
        let observation = observation_with_plan(&[command, command]);
        assert_planned_commands(&observation, &[command, command])
            .expect("matching planned command multiplicity should pass");
    }
}
