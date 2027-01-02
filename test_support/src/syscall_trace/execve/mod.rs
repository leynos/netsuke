//! Read the programs a traced run started, and who started each one.
//!
//! Under `strace -f`, a process that spawns a child with a vfork-style clone
//! splits its `execve` across two lines: the first carries the arguments and
//! ends `<unfinished ...>`, and the second — sometimes interleaved with the
//! parent's own resumed line — carries only `resumed>) = 0`. Reading the first
//! line alone would record a program that never ran; reading only the resumed
//! line would lose its arguments. The reader therefore keeps both and pairs
//! them by process id.
//!
//! # Examples
//!
//! ```
//! use test_support::syscall_trace::execve::programs;
//!
//! let log = concat!(
//!     "1 execve(\"/bin/sh\", [\"/bin/sh\", \"-c\", \"true\"], 0x0 /* 1 vars */) = 0\n",
//!     "2 execve(\"/bin/echo\", [\"/bin/echo\", \"hi\"], 0x0 /* 1 vars */) = 0\n",
//! );
//! let runs = programs(log);
//! let started: Vec<&str> = runs.iter().map(|run| run.program.as_str()).collect();
//! assert_eq!(started, ["/bin/sh", "/bin/echo"]);
//! ```

use super::calls::{self, Call};
use super::strings::{argv_array, quoted};
use std::collections::HashMap;

/// One program a traced run started successfully.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedProgram {
    /// The process id that `execve` took over.
    pub pid: u32,
    /// The program path as it was passed to `execve`.
    pub program: String,
    /// The full argument vector, including the program as element zero.
    pub argv: Vec<String>,
}

/// A program a run tried to start, whether or not the attempt succeeded.
///
/// An attempt that failed still matters: a build that tries to run a missing
/// tool and ignores the error leaves no successful exec behind, so only the
/// failed attempt shows the code path was taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecAttempt {
    /// The process id that issued `execve`.
    pub pid: u32,
    /// The program path as it was passed to `execve`.
    pub program: String,
    /// The full argument vector, including the program as element zero.
    pub argv: Vec<String>,
    /// Whether `execve` returned success.
    pub succeeded: bool,
}

/// The parent of each process, keyed by child process id.
///
/// Built from `clone`/`clone3`/`fork`/`vfork` return values: the call runs in
/// the parent, and its return value is the child's id. Pairing the two lines of
/// a split call is required here as it is for `execve`, because a cloned child
/// and its resumed parent can be recorded out of order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProcessTree {
    /// Parent process id keyed by child process id.
    parents: HashMap<u32, u32>,
}

impl ProcessTree {
    /// Return the parent of `pid`, if the trace recorded one.
    #[must_use]
    pub fn parent_of(&self, pid: u32) -> Option<u32> {
        self.parents.get(&pid).copied()
    }

    /// Return the direct children of `parent`, sorted by process id.
    #[must_use]
    pub fn children_of(&self, parent: u32) -> Vec<u32> {
        let mut children: Vec<u32> = self
            .parents
            .iter()
            .filter(|(_, recorded)| **recorded == parent)
            .map(|(child, _)| *child)
            .collect();
        children.sort_unstable();
        children
    }

    /// Record that `parent` created `child`.
    fn insert(&mut self, child: u32, parent: u32) {
        self.parents.insert(child, parent);
    }
}

/// Return every program the trace started successfully, in trace order.
///
/// # Examples
///
/// ```
/// use test_support::syscall_trace::execve::programs;
///
/// assert!(programs("").is_empty());
/// ```
#[must_use]
pub fn programs(log: &str) -> Vec<StartedProgram> {
    attempts(log)
        .into_iter()
        .filter(|attempt| attempt.succeeded)
        .map(|attempt| StartedProgram {
            pid: attempt.pid,
            program: attempt.program,
            argv: attempt.argv,
        })
        .collect()
}

/// Return every `execve` the trace records, successful or not, in trace order.
#[must_use]
pub fn attempts(log: &str) -> Vec<ExecAttempt> {
    // A call whose result line was truncated away is not evidence of a
    // successful start, so only calls carrying a result are reported, and only
    // `= 0` counts as success. The order is the trace's own — the order the
    // programs actually started in — so it is not sorted by process id.
    calls::resolve(log)
        .into_iter()
        .filter(|call| call.name == "execve")
        .filter_map(|call| read_attempt(&call))
        .collect()
}

/// Build the process tree from a trace.
#[must_use]
pub fn process_tree(log: &str) -> ProcessTree {
    let mut tree = ProcessTree::default();
    for call in calls::resolve(log) {
        if !is_spawn(&call.name) {
            continue;
        }
        let Some(child) = call.result.as_deref().and_then(parse_pid) else {
            continue;
        };
        tree.insert(child, call.pid);
    }
    tree
}

/// Report whether `name` creates a child process.
fn is_spawn(name: &str) -> bool {
    matches!(name, "clone" | "clone3" | "fork" | "vfork")
}

/// Read one resolved call as an `execve` attempt.
fn read_attempt(call: &Call) -> Option<ExecAttempt> {
    let program = quoted(&call.arguments).into_iter().next()?;
    let argv = argv_array(&call.arguments).unwrap_or_else(|| vec![program.clone()]);
    let succeeded = call.result.as_deref().is_some_and(|result| result == "0");
    Some(ExecAttempt {
        pid: call.pid,
        program,
        argv,
        succeeded,
    })
}

/// Parse a returned process id, accepting the `-1 ECHILD` failure forms.
fn parse_pid(result: &str) -> Option<u32> {
    result.split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests;
