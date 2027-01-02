//! Assert the parent-based process closure of a traced shallow-end run.
//!
//! D-13 defines the closure by parent, not by a global allowlist: Netsuke's
//! direct children are exactly one Ninja; Ninja's direct children are exactly
//! one `/bin/sh -c <command>` per edge, with byte-equal command strings; and
//! descendants of a recipe shell are recorded recipe work, not probes. Checking
//! the parent chain is what catches a probe that happens to use an allowlisted
//! program name.
//!
//! Scope and reuse policy: local to the shallow-end acceptance crate. The
//! expected command set comes from the fixture's declaration.

use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;
use test_support::shallow_end::{ShallowEndObservation, TraceFindings};
use test_support::syscall_trace::execve::{ProcessTree, StartedProgram};

/// Assert the trace's process tree satisfies the D-13 closure.
///
/// # Errors
///
/// Returns an error naming the unexpected child, the process that is not a
/// recipe descendant, or the missing/extra recipe command.
pub fn assert_process_closure(
    observation: &ShallowEndObservation,
    expected_commands: &[&str],
) -> Result<()> {
    let Some(trace) = &observation.trace else {
        return Ok(());
    };
    let netsuke = root_netsuke(trace)?;
    let ninja = assert_single_ninja_child(trace, netsuke.pid)?;
    let recipe_pids = assert_ninja_shell_children(trace, ninja.pid, expected_commands)?;
    assert_descendants_are_recipe_work(trace, netsuke.pid, ninja.pid, &recipe_pids)?;
    Ok(())
}

/// Return the program entry of the traced Netsuke process.
fn root_netsuke(trace: &TraceFindings) -> Result<&StartedProgram> {
    trace
        .programs
        .iter()
        .find(|program| basename(&program.program) == "netsuke")
        .context("the trace should record Netsuke as the root program")
}

/// Assert Netsuke's only direct child is one Ninja, returning its program.
fn assert_single_ninja_child(trace: &TraceFindings, netsuke_pid: u32) -> Result<&StartedProgram> {
    let children: Vec<&StartedProgram> = trace
        .tree
        .children_of(netsuke_pid)
        .into_iter()
        .filter_map(|pid| first_program(trace, pid))
        .collect();
    let [ninja] = children.as_slice() else {
        anyhow::bail!(
            "Netsuke should have exactly one direct child (Ninja), but started {children:?}"
        );
    };
    ensure!(
        basename(&ninja.program) == "ninja",
        "Netsuke's only direct child should be Ninja, but was {:?}",
        ninja.program
    );
    Ok(*ninja)
}

/// Assert Ninja's direct children are the declared recipe shells.
fn assert_ninja_shell_children(
    trace: &TraceFindings,
    ninja_pid: u32,
    expected_commands: &[&str],
) -> Result<BTreeSet<u32>> {
    let mut recipe_pids = BTreeSet::new();
    let mut actual_commands = Vec::new();
    for pid in trace.tree.children_of(ninja_pid) {
        let program = first_program(trace, pid)
            .with_context(|| format!("Ninja's direct child {pid} should be a recorded program"))?;
        ensure!(
            program.program == "/bin/sh",
            "Ninja's child {pid} should be /bin/sh, but was {:?}",
            program.program
        );
        let [_, flag, command] = program.argv.as_slice() else {
            anyhow::bail!(
                "Ninja's child {pid} should run `/bin/sh -c <command>`, but ran {:?}",
                program.argv
            );
        };
        ensure!(
            flag.as_str() == "-c",
            "Ninja's child {pid} should run `/bin/sh -c <command>`, but ran {:?}",
            program.argv
        );
        actual_commands.push(command.clone());
        recipe_pids.insert(pid);
    }
    let mut actual: Vec<&str> = actual_commands.iter().map(String::as_str).collect();
    actual.sort_unstable();
    let mut expected: Vec<&str> = expected_commands.to_vec();
    expected.sort_unstable();
    ensure!(
        actual == expected,
        "Ninja's recipe commands should be {expected:?}, but were {actual:?}"
    );
    Ok(recipe_pids)
}

/// Assert every other program descends from a recipe shell.
fn assert_descendants_are_recipe_work(
    trace: &TraceFindings,
    netsuke_pid: u32,
    ninja_pid: u32,
    recipe_pids: &BTreeSet<u32>,
) -> Result<()> {
    for program in &trace.programs {
        let pid = program.pid;
        if pid == netsuke_pid {
            continue;
        }
        if pid == ninja_pid {
            continue;
        }
        if recipe_pids.contains(&pid) {
            continue;
        }
        ensure!(
            descends_from(recipe_pids, &trace.tree, pid),
            "the run started {:?} (pid {pid}), which is not a descendant of a recipe shell",
            program.program
        );
    }
    Ok(())
}

/// Report whether `pid` has a recipe shell somewhere among its ancestors.
fn descends_from(recipe_pids: &BTreeSet<u32>, tree: &ProcessTree, pid: u32) -> bool {
    let mut current = tree.parent_of(pid);
    while let Some(parent) = current {
        if recipe_pids.contains(&parent) {
            return true;
        }
        current = tree.parent_of(parent);
    }
    false
}

/// Return the first program recorded for `pid`.
fn first_program(trace: &TraceFindings, pid: u32) -> Option<&StartedProgram> {
    trace.programs.iter().find(|program| program.pid == pid)
}

/// Return the final path component of `path`, or `path` itself.
fn basename(path: &str) -> &str {
    camino::Utf8Path::new(path).file_name().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    //! Unit cases for recipe-command multiplicity checks.

    use super::assert_process_closure;
    use camino::Utf8PathBuf;
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    use test_support::shallow_end::{ShallowEndObservation, TraceFindings, TreeDelta};

    /// Build a synthetic trace with `shell_commands` as Ninja's recipe shells.
    fn observation_with_shells(shell_commands: &[&str]) -> ShallowEndObservation {
        let mut log = String::from(concat!(
            "10 execve(\"/usr/bin/netsuke\", [\"netsuke\", \"build\"], ",
            "0x7fff /* 1 vars */) = 0\n",
            "10 clone(child_stack=NULL, flags=CLONE_CHILD_CLEARTID|SIGCHLD, ",
            "child_tidptr=0x7f8) = 20\n",
            "20 execve(\"/usr/bin/ninja\", [\"ninja\", \"-f\", \"/tmp/netsuke.ninja\"], ",
            "0x7fff /* 1 vars */) = 0\n",
        ));
        for (index, command) in shell_commands.iter().enumerate() {
            let child = 30 + index;
            writeln!(
                log,
                "20 clone(child_stack=NULL, flags=CLONE_CHILD_CLEARTID|SIGCHLD, \
                 child_tidptr=0x7f8) = {child}"
            )
            .expect("writing to a String cannot fail");
            writeln!(
                log,
                "{child} execve(\"/bin/sh\", [\"/bin/sh\", \"-c\", \"{command}\"], \
                 0x7fff /* 1 vars */) = 0"
            )
            .expect("writing to a String cannot fail");
        }
        ShallowEndObservation {
            status: ExitStatus::from_raw(0),
            stdout: String::new(),
            stderr: String::new(),
            ninja: Vec::new(),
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
            trace: Some(TraceFindings::read(&log)),
        }
    }

    #[test]
    fn a_duplicated_recipe_shell_command_is_rejected() {
        let command = "echo 'report' > report.txt";
        let observation = observation_with_shells(&[command, command]);
        let error = assert_process_closure(&observation, &[command])
            .expect_err("a duplicated recipe shell command must fail the closure");
        assert!(
            error.to_string().contains(command),
            "the failure should name the duplicated command {command:?}, got {error}"
        );
    }

    #[test]
    fn a_missing_duplicate_recipe_shell_command_is_rejected() {
        let command = "echo 'report' > report.txt";
        let observation = observation_with_shells(&[command]);
        let error = assert_process_closure(&observation, &[command, command])
            .expect_err("a missing duplicate recipe shell command must fail the closure");
        assert!(
            error.to_string().contains(command),
            "the failure should name the missing command {command:?}, got {error}"
        );
    }

    #[test]
    fn equal_recipe_shell_command_multiplicity_is_accepted() {
        let command = "echo 'report' > report.txt";
        let observation = observation_with_shells(&[command, command]);
        assert_process_closure(&observation, &[command, command])
            .expect("matching recipe shell command multiplicity should pass");
    }
}
