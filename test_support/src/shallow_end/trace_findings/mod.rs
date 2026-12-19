//! Read a completed trace into structured findings, and probe for a tracer.
//!
//! This split from the trace *runner* exists so the findings type, and the code
//! that reads a log into it, compile on every Unix host: the portable tier's
//! assertions do not depend on them, but the observation type carries an
//! optional findings value, and a type that existed only on Linux would force
//! every consumer to be gated. Only the `strace` invocation itself is Linux-only.

use crate::bounded_process::{self, COMPILE_DEADLINE};
use crate::syscall_trace::{self, execve, network, path_io};
use anyhow::{Context, Result};
use mockable::Env;
use std::process::Command;

/// Environment variable that turns an absent tracer into a failure rather than
/// a skip, mirroring `NETSUKE_REQUIRE_NINJA`.
pub const REQUIRE_STRACE_VARIABLE: &str = "NETSUKE_REQUIRE_STRACE";

/// The findings a trace run yields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceFindings {
    /// Every program the run started successfully, in trace order.
    pub programs: Vec<execve::StartedProgram>,
    /// The parent of each process the trace attributed.
    pub tree: execve::ProcessTree,
    /// Every path the run touched, with its resolved location and intent.
    pub paths: Vec<path_io::PathAttempt>,
    /// Every Internet-family connection the run attempted.
    pub network: Vec<network::NetworkAttempt>,
    /// The attempt findings from the shared reader, for the coarse closure
    /// assertion the Kani boundary test also uses.
    pub attempt_findings: Vec<String>,
}

impl TraceFindings {
    /// Read a completed trace log into findings.
    #[must_use]
    pub fn read(log: &str) -> Self {
        Self::read_from(log, None)
    }

    /// Read a completed trace log, seeding relative paths from `working_directory`.
    ///
    /// The traced root process starts in `working_directory`; a relative path it
    /// or a child issues before any `AT_FDCWD` annotation resolves against that
    /// directory rather than remaining ambiguous.
    #[must_use]
    pub fn read_from(log: &str, working_directory: Option<&std::path::Path>) -> Self {
        Self {
            programs: execve::programs(log),
            tree: execve::process_tree(log),
            paths: path_io::attempts_from(log, working_directory),
            network: network::attempts(log),
            attempt_findings: syscall_trace::attempts(log),
        }
    }

    /// Return the direct children of `parent` that are programs, by pid.
    #[must_use]
    pub fn programs_under(&self, parent: u32) -> Vec<&execve::StartedProgram> {
        self.tree
            .children_of(parent)
            .into_iter()
            .filter_map(|child| self.programs.iter().find(|program| program.pid == child))
            .collect()
    }
}

/// Report whether the tracer can attach to a real process.
///
/// A version probe proves only that `strace` is installed; a runner pool can
/// still refuse the `ptrace` call the trace needs. Attaching to `/bin/true`
/// exercises the operation the trace tier actually performs, so a refusal is
/// reported here rather than as an empty trace later.
///
/// # Errors
///
/// Returns an error when the tracer is unavailable. When
/// `NETSUKE_REQUIRE_STRACE=1` is set, it panics instead, so CI cannot silently
/// skip the tier.
///
/// # Panics
///
/// Panics when the tracer is unavailable and the injected environment sets
/// [`REQUIRE_STRACE_VARIABLE`] to `1`.
pub fn ensure_tracer_available(env: &impl Env) -> Result<()> {
    require_or_report(env, probe_tracer())
}

/// Turn a failed probe into either a hard failure or a skippable error.
///
/// Split out from [`ensure_tracer_available`] so a test can exercise the
/// requirement policy with an injected failed probe and a `MockEnv`, rather
/// than depending on `strace` being absent on the machine running the suite.
///
/// # Errors
///
/// Returns `error` when the tracer is not required. Panics when it is required.
///
/// # Panics
///
/// Panics when `error` is `Err` and the injected environment sets
/// [`REQUIRE_STRACE_VARIABLE`] to `1`.
fn require_or_report(env: &impl Env, outcome: Result<()>) -> Result<()> {
    match outcome {
        Ok(()) => Ok(()),
        Err(error) if tracer_is_required(env) => report_required_tracer_unavailable(&error),
        Err(error) => Err(error),
    }
}

/// Panic because a required tracer is unavailable.
///
/// Kept out of [`require_or_report`] so a fallible function does not contain a
/// direct panic, which the workspace lint policy forbids.
///
/// # Panics
///
/// Always panics with the probe error.
fn report_required_tracer_unavailable(error: &anyhow::Error) -> ! {
    panic!("strace is required for this test run: {error}")
}

/// Report whether the current test run requires a working tracer.
fn tracer_is_required(env: &impl Env) -> bool {
    env.os_string(REQUIRE_STRACE_VARIABLE)
        .is_some_and(|value| value == "1")
}

/// Probe the tracer by attaching it to a short-lived process.
fn probe_tracer() -> Result<()> {
    let tracer = crate::shallow_end::run::locate_host_utility("strace")
        .context("locate the syscall tracer")?;
    let mut command = Command::new(tracer.as_std_path());
    command
        .args(["-f", "-o", "/dev/null", "/bin/true"])
        .env_clear();
    let output = bounded_process::output_within(&mut command, COMPILE_DEADLINE)
        .context("probe strace availability")?;
    if output.status.success() {
        Ok(())
    } else {
        anyhow::bail!(
            "strace could not trace /bin/true: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
    }
}

#[cfg(test)]
mod tests;
