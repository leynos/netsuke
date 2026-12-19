//! Run a command under `strace` and read the kernel's record back.
//!
//! The portable tier sees only what a shim chooses to record; this tier sees
//! what the kernel saw. That difference is the point: a program started by
//! absolute path, a write to a path that was later deleted, or a connection to
//! an address all leave evidence in the trace and none in the shim.
//!
//! Compilation is Linux-only because `strace`'s output format and the availability
//! of the tracer are Linux facts. The findings type and its reader live in
//! [`super::trace_findings`] so a consumer can name the observation on every
//! platform; only the invocation is gated here.

use super::trace_findings::TraceFindings;
use crate::bounded_process::{self, COMPILE_DEADLINE};
use crate::fs as test_fs;
use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};
use std::process::{Command, ExitStatus};

/// The syscall filter the trace run uses.
///
/// `%file` includes every path-bearing call, including `execve` and `chdir`;
/// `%network` covers Internet sockets. The explicit additions are the
/// directory-descriptor change `fchdir` (not in `%file`) and the spawn calls
/// used to attribute each program to its parent.
const TRACE_FILTER: &str = "%file,%network,fchdir,clone,clone3,fork,vfork";

/// The result of a traced run.
#[derive(Debug)]
pub struct TracedRun {
    /// The traced child's exit status.
    pub status: ExitStatus,
    /// The traced child's standard output.
    pub stdout: Vec<u8>,
    /// The traced child's standard error.
    pub stderr: Vec<u8>,
    /// The findings read from the trace log.
    pub findings: TraceFindings,
}

/// The command and environment one traced run receives.
#[derive(Debug, Clone, Copy)]
pub struct TracedRunRequest<'a> {
    /// Absolute path to the traced program.
    pub program: &'a Utf8Path,
    /// Arguments passed after the program path.
    pub arguments: &'a [String],
    /// Environment name/value pairs handed to the child.
    pub environment: &'a [(String, String)],
    /// Working directory the traced program starts in.
    pub working_directory: &'a Utf8Path,
    /// Directory the trace log is written under.
    pub log_directory: &'a Utf8Path,
}

/// Run the requested command under `strace`, writing the trace under its log
/// directory.
///
/// The child is wrapped by absolute path, because `strace` would otherwise
/// search the child's `PATH` for it, and the child's `PATH` is the run's
/// isolated `bin/`, which does not contain `netsuke`. Strings are not truncated
/// (`-s 65536`) and file descriptors are decoded (`-y`), so a recorded path is
/// the full one and a descriptor can be resolved to its directory.
///
/// # Errors
///
/// Returns an error when the trace cannot be spawned, when it outlives the
/// deadline, or when its log cannot be read.
pub fn run_traced(request: TracedRunRequest<'_>) -> Result<TracedRun> {
    let log = unique_log_path(request.log_directory)?;
    let tracer = crate::shallow_end::run::locate_host_utility("strace")
        .context("locate the syscall tracer")?;
    let mut command = Command::new(tracer.as_std_path());
    command
        .arg("-f")
        .arg("-qq")
        .arg("-y")
        .arg("-s")
        .arg("65536")
        .arg("-e")
        .arg("signal=none")
        .arg("-e")
        .arg(format!("trace={TRACE_FILTER}"))
        .arg("-o")
        .arg(log.as_std_path())
        .arg(request.program.as_std_path())
        .args(request.arguments)
        .current_dir(request.working_directory.as_std_path())
        .env_clear();
    for (name, value) in request.environment {
        command.env(name, value);
    }
    let output = bounded_process::output_within(&mut command, COMPILE_DEADLINE)
        .context("run the traced command")?;
    let text =
        test_fs::read_to_string(&log).with_context(|| format!("read the syscall trace {log}"))?;
    Ok(TracedRun {
        status: output.status,
        stdout: output.stdout,
        stderr: output.stderr,
        findings: TraceFindings::read_from(&text, Some(request.working_directory.as_std_path())),
    })
}

/// Return a log path that no earlier run wrote, so two runs never interleave.
fn unique_log_path(directory: &Utf8Path) -> Result<Utf8PathBuf> {
    test_fs::create_dir_all(directory.as_std_path())
        .with_context(|| format!("create trace log directory {directory}"))?;
    let mut index = 0;
    loop {
        let candidate = directory.join(format!("trace-{index}.strace"));
        if !test_fs::exists(&candidate) {
            return Ok(candidate);
        }
        index += 1;
    }
}

#[cfg(test)]
mod tests;
