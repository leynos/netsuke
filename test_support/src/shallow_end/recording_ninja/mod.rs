//! A Ninja shim that records what Netsuke asked Ninja to do, then delegates.
//!
//! The portable observation tier cannot see the kernel, so it has to stand
//! where Netsuke's child does. This shim is installed as `NETSUKE_NINJA`: it
//! writes the argument vector, working directory, and witness variable it
//! received, copies the build file Netsuke generated, asks the real Ninja for
//! the command plan (`-t commands`), and then `exec`s the real Ninja with the
//! original argument vector, so the build still runs for real.
//!
//! Scope and reuse policy: test-only, reached through [`super`]. The shim writes
//! under a caller-supplied log directory the caller places outside every
//! observed tree; it never judges what it recorded. Policy — which argv shape,
//! which commands, which witness — belongs to the test crate.

use crate::exec::write_exec_with_content;
use crate::fs as test_fs;
use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};

/// The POSIX shell template installed as the shim, with path placeholders.
const SHIM_TEMPLATE: &str = include_str!("shim.sh");

/// The environment variable a run sets to prove the child environment survived.
///
/// RFC 0025 section 2 requires a plain command to retain its ambient
/// environment. The variable is checked through Ninja rather than assigned
/// anywhere, so it proves the environment reached the child unchanged.
pub const WITNESS_VARIABLE: &str = "SHALLOW_END_WITNESS";

/// The name of the shim on `PATH` and in `bin/`.
const SHIM_NAME: &str = "ninja";

/// One recorded Ninja invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NinjaInvocation {
    /// The arguments after the program name, exactly as Netsuke passed them.
    pub argv: Vec<String>,
    /// The working directory Ninja was started in.
    pub working_directory: String,
    /// The witness variable's value, if the shim saw it.
    pub witness: Option<String>,
    /// The build file Netsuke generated, as it was when Ninja started.
    pub build_file: String,
    /// The commands the real Ninja planned, one per line, in `-t` order.
    ///
    /// Empty when the shim could not obtain a plan, which a caller distinguishes
    /// from an empty plan by the recorded `plan_status`.
    pub planned_commands: Vec<String>,
    /// Whether `ninja -t commands` succeeded.
    pub plan_succeeded: bool,
}

/// A shim installed for one run, pointing at one log directory.
#[derive(Debug, Clone)]
pub struct RecordingNinja {
    /// Directory the shim writes its records into, outside every observed tree.
    log_directory: Utf8PathBuf,
}

impl RecordingNinja {
    /// Install the shim into `bin` and point it at `log` and `real_ninja`.
    ///
    /// `bin` is the directory the run's `PATH` names, so the shim is found as
    /// `ninja`. `log` holds the records; the caller places it outside every
    /// tree the run's filesystem closure compares. Existing `invocation-*`
    /// records in `log` are removed so each installation starts a fresh
    /// recording namespace. The shim delegates to `real_ninja`, whose absolute
    /// path is what keeps the real tool reachable once `PATH` holds only `bin`.
    ///
    /// # Errors
    ///
    /// Returns an error when the shim cannot be written, stale records cannot
    /// be removed, or its directories cannot be created.
    pub fn install(bin: &Utf8Path, log: &Utf8Path, real_ninja: &Utf8Path) -> Result<Self> {
        test_fs::create_dir_all(log.as_std_path())
            .with_context(|| format!("create Ninja log directory {log}"))?;
        clear_previous_records(log)?;
        let script = shim_script(log, real_ninja);
        write_exec_with_content(bin.as_std_path(), SHIM_NAME, &script)
            .context("write recording Ninja shim")?;
        Ok(Self {
            log_directory: log.to_owned(),
        })
    }

    /// Return every invocation the shim recorded, in order.
    ///
    /// # Errors
    ///
    /// Returns an error when the record file exists but cannot be read, so an
    /// unreadable record is never mistaken for "the shim never ran".
    pub fn invocations(&self) -> Result<Vec<NinjaInvocation>> {
        let mut invocations = Vec::new();
        let mut index = 0;
        loop {
            let prefix = self.log_directory.join(format!("invocation-{index}"));
            let argv_path = prefix.with_extension("argv");
            if !test_fs::exists(&argv_path) {
                break;
            }
            invocations.push(Self::read_invocation(&prefix)?);
            index += 1;
        }
        Ok(invocations)
    }

    /// Read one recorded invocation from its files sharing `prefix`.
    fn read_invocation(prefix: &Utf8Path) -> Result<NinjaInvocation> {
        let argv = read_nul_separated(&prefix.with_extension("argv"))?;
        let working_directory = test_fs::read_to_string(prefix.with_extension("cwd"))
            .with_context(|| format!("read Ninja working directory {prefix}"))?;
        let witness = test_fs::read_to_string(prefix.with_extension("witness"))
            .ok()
            .map(|value| value.trim_end_matches('\n').to_owned());
        let build_file = test_fs::read_to_string(prefix.with_extension("build"))
            .with_context(|| format!("read recorded build file {prefix}"))?;
        let plan_path = prefix.with_extension("plan");
        let plan = test_fs::read_to_string(&plan_path).ok();
        let planned_commands = plan.as_deref().map_or_else(Vec::new, plan_commands);
        Ok(NinjaInvocation {
            argv,
            working_directory: working_directory.trim_end_matches('\n').to_owned(),
            witness,
            build_file,
            planned_commands,
            plan_succeeded: plan.is_some(),
        })
    }
}

/// Read a file whose entries are separated by NUL bytes.
fn read_nul_separated(path: &Utf8Path) -> Result<Vec<String>> {
    let bytes = test_fs::read(path).with_context(|| format!("read Ninja argv {path}"))?;
    Ok(bytes
        .split(|byte| *byte == 0)
        .filter(|field| !field.is_empty())
        .map(|field| String::from_utf8_lossy(field).into_owned())
        .collect())
}

/// Split a `ninja -t commands` log into its command lines.
fn plan_commands(plan: &str) -> Vec<String> {
    plan.lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Remove records a previous installation wrote into `log`.
fn clear_previous_records(log: &Utf8Path) -> Result<()> {
    let entries = test_fs::walk::read_dir(log.as_std_path())
        .with_context(|| format!("list Ninja log directory {log}"))?;
    for entry in entries {
        if entry.name.starts_with("invocation-") {
            let path = log.join(&entry.name);
            test_fs::remove_file(path.as_std_path())
                .with_context(|| format!("remove previous Ninja record {path}"))?;
        }
    }
    Ok(())
}

/// Build the shim's POSIX shell script from the external template.
///
/// The template is deliberately written with absolute paths to every utility
/// it uses, because the run's `PATH` holds only `bin/`, which contains this
/// shim and a utility allowlist. Referring to a utility by name would make the
/// shim depend on the allowlist it is meant to be independent of.
fn shim_script(log: &Utf8Path, real_ninja: &Utf8Path) -> String {
    substitute_placeholders(
        SHIM_TEMPLATE,
        &shell_single_quote(log.as_str()),
        &shell_single_quote(real_ninja.as_str()),
    )
}

/// Replace `@LOG@` and `@REAL@` in one pass over the template.
///
/// A path supplied for one placeholder may itself contain the other
/// placeholder's text. Replacing them in sequence would rewrite the inserted
/// path, so the template is scanned once and inserted text is never rescanned.
fn substitute_placeholders(template: &str, log: &str, real: &str) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, replacement, after)) = next_placeholder(rest, log, real) {
        out.push_str(before);
        out.push_str(replacement);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Return the earliest placeholder in `rest`, as its prefix, replacement, and
/// suffix.
fn next_placeholder<'a>(
    rest: &'a str,
    log: &'a str,
    real: &'a str,
) -> Option<(&'a str, &'a str, &'a str)> {
    match (rest.split_once("@LOG@"), rest.split_once("@REAL@")) {
        (None, None) => None,
        (Some((before, after)), None) => Some((before, log, after)),
        (None, Some((before, after))) => Some((before, real, after)),
        (Some((log_before, log_after)), Some((real_before, real_after))) => {
            if log_before.len() <= real_before.len() {
                Some((log_before, log, log_after))
            } else {
                Some((real_before, real, real_after))
            }
        }
    }
}

/// Quote a path so a POSIX shell reads it as one literal word.
fn shell_single_quote(value: &str) -> String {
    let escaped = value.replace('\'', "'\\''");
    format!("'{escaped}'")
}

#[cfg(all(test, unix))]
mod tests;
