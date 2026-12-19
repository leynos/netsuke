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
    /// tree the run's filesystem closure compares. The shim delegates to
    /// `real_ninja`, whose absolute path is what keeps the real tool reachable
    /// once `PATH` holds only `bin`.
    ///
    /// # Errors
    ///
    /// Returns an error when the shim cannot be written or its directories
    /// cannot be created.
    pub fn install(bin: &Utf8Path, log: &Utf8Path, real_ninja: &Utf8Path) -> Result<Self> {
        test_fs::create_dir_all(log.as_std_path())
            .with_context(|| format!("create Ninja log directory {log}"))?;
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

/// Build the shim's POSIX shell script.
///
/// The script is deliberately written with absolute paths to every utility it
/// uses, because the run's `PATH` holds only `bin/`, which contains this shim
/// and a utility allowlist. Referring to a utility by name would make the shim
/// depend on the allowlist it is meant to be independent of.
fn shim_script(log: &Utf8Path, real_ninja: &Utf8Path) -> String {
    format!(
        r#"#!/bin/sh
set -u
log={log}
real={real}
index=0
while [ -e "$log/invocation-$index.argv" ]; do
  index=$((index + 1))
done
prefix="$log/invocation-$index"
printf '%s\000' "$@" > "$prefix.argv"
printf '%s\n' "$PWD" > "$prefix.cwd"
printf '%s' "${{SHALLOW_END_WITNESS-}}" > "$prefix.witness"
# Parse Netsuke's argument shape: `[-j N] -f BUILD_FILE [-- targets...]`.
# A `for` loop over "$@" iterates a copy without consuming the original, so the
# real Ninja still receives every word at the final exec. The `-f` value is read
# by tracking that the previous argument was `-f`, which keeps `-j`'s job count
# from being mistaken for the build file.
build_file=""
targets=""
expect_build_file=0
seen_separator=0
for argument in "$@"; do
  if [ "$seen_separator" -eq 1 ]; then
    targets="$targets
$argument"
    continue
  fi
  if [ "$expect_build_file" -eq 1 ]; then
    build_file=$argument
    expect_build_file=0
    continue
  fi
  case "$argument" in
    -f) expect_build_file=1 ;;
    --) seen_separator=1 ;;
    *) ;;
  esac
done
if [ -n "$build_file" ] && [ -f "$build_file" ]; then
  /bin/cp "$build_file" "$prefix.build"
  # Ask the real Ninja for the command plan it would run. Both streams go to
  # the log: Netsuke parses Ninja's standard output, so the shim must not add
  # anything to it. `targets` is deliberately unquoted so the shell splits it
  # back into the words Netsuke passed.
  if [ -n "$targets" ]; then
    # shellcheck disable=SC2086
    if "$real" -f "$build_file" -t commands $targets > "$prefix.plan" 2>> "$prefix.plan.err"; then :; else
      /bin/rm -f "$prefix.plan"
    fi
  else
    if "$real" -f "$build_file" -t commands > "$prefix.plan" 2>> "$prefix.plan.err"; then :; else
      /bin/rm -f "$prefix.plan"
    fi
  fi
else
  : > "$prefix.build"
fi
exec "$real" "$@"
"#,
        log = shell_single_quote(log.as_str()),
        real = shell_single_quote(real_ninja.as_str()),
    )
}

/// Quote a path so a POSIX shell reads it as one literal word.
fn shell_single_quote(value: &str) -> String {
    let escaped = value.replace('\'', "'\\''");
    format!("'{escaped}'")
}

#[cfg(all(test, unix))]
mod tests;
