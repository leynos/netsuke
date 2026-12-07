//! Translation between parsed CLI state and the Ninja process adapter.
//!
//! This module owns the one-way `Cli` to `NinjaProcessOptions` translation and
//! the public compatibility wrappers. Runner command handlers and callers with
//! a `Cli` use these wrappers; process requests remain parser-independent and
//! callers without CLI state construct `NinjaProcessOptions` directly.

use super::super::process::NinjaInvocationError;
use super::super::process::command_list_targets::CommandListTargetIndex;
use super::super::{BuildTargets, CommandEnv, StderrMode, process};
use crate::cli::Cli;
use camino::Utf8Path;
use std::io;

/// Translate CLI state into the narrow options consumed by the process layer.
///
/// # Errors
///
/// Returns [`io::ErrorKind::InvalidInput`] when the job count lies outside the
/// supported `1..=64` range.
pub(in crate::runner) fn ninja_process_options(
    cli: &Cli,
) -> io::Result<process::NinjaProcessOptions> {
    let working_dir = cli.directory.clone();
    let jobs = cli.jobs.map(process::NinjaJobCount::try_new).transpose()?;
    Ok(process::NinjaProcessOptions { working_dir, jobs })
}

/// Translate CLI state into options bound to a verified working directory.
///
/// The runner resolves the working directory once, judges generated state
/// against it, and then binds the child process to the same path. Passing the
/// resolved path rather than the CLI spelling means a link retargeted after
/// resolution cannot move Ninja to a tree the judgment never saw.
///
/// # Errors
///
/// Returns [`io::ErrorKind::InvalidInput`] when the job count lies outside the
/// supported `1..=64` range.
pub(in crate::runner) fn ninja_process_options_in(
    cli: &Cli,
    working_dir: &Utf8Path,
) -> io::Result<process::NinjaProcessOptions> {
    let mut options = ninja_process_options(cli)?;
    options.working_dir = Some(working_dir.to_owned());
    Ok(options)
}

/// Invoke the Ninja executable with the provided CLI settings.
///
/// This compatibility wrapper translates parser state at the orchestration
/// boundary before delegating to the process adapter.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if Ninja cannot execute successfully.
pub fn run_ninja(
    program: &Utf8Path,
    cli: &Cli,
    build_file: &Utf8Path,
    targets: &BuildTargets<'_>,
) -> std::io::Result<()> {
    let options = ninja_process_options(cli)?;
    process::run_ninja_with(&process::NinjaBuildRequest {
        program,
        options: &options,
        build_file,
        targets,
        env: &CommandEnv::inherit(),
        stderr_mode: StderrMode::from_json_enabled(cli.json),
    })
}

/// Invoke Ninja while retaining target names for command-list failure reports.
///
/// The silent build path returns the typed failure so the runner can
/// distinguish a launch failure from an unsuccessful exit.
///
/// # Errors
///
/// Returns a typed failure when Ninja cannot be spawned, a child stream is
/// unavailable, or Ninja exits unsuccessfully.
pub(in crate::runner) fn run_ninja_with_command_list_targets(
    request: process::NinjaBuildRequest<'_>,
    command_list_targets: &CommandListTargetIndex,
) -> Result<(), NinjaInvocationError> {
    process::run_ninja_with_command_list_targets(request, None, command_list_targets)
}

/// Invoke a Ninja tool with the provided CLI settings.
///
/// This compatibility wrapper translates parser state at the orchestration
/// boundary before delegating to the process adapter.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if Ninja cannot execute successfully.
pub fn run_ninja_tool(
    program: &Utf8Path,
    cli: &Cli,
    build_file: &Utf8Path,
    tool: &str,
) -> std::io::Result<()> {
    run_ninja_tool_typed(program, cli, build_file, tool)
        .map_err(NinjaInvocationError::into_io_error)
}

/// Invoke a Ninja tool and keep the typed failure for the silent clean path.
///
/// # Errors
///
/// Returns a typed failure when option validation, the launch, a child stream,
/// or Ninja's exit status fails.
pub(in crate::runner) fn run_ninja_tool_typed(
    program: &Utf8Path,
    cli: &Cli,
    build_file: &Utf8Path,
    tool: &str,
) -> Result<(), NinjaInvocationError> {
    let options = ninja_process_options(cli)?;
    process::run_ninja_tool_with_typed(&process::NinjaToolRequest {
        program,
        options: &options,
        build_file,
        tool,
        env: &CommandEnv::inherit(),
        stderr_mode: StderrMode::from_json_enabled(cli.json),
    })
}

#[cfg(test)]
mod tests {
    //! Unit tests for CLI-to-process option translation.

    use super::*;
    use anyhow::{Result, ensure};
    use std::io::ErrorKind;

    #[test]
    fn ninja_process_options_rejects_out_of_range_job_counts() -> Result<()> {
        // 0 and 65 sit just outside the supported 1..=64 bound; the CLI's own
        // boundary tests assert the same values.
        for jobs in [0, 65] {
            let cli = Cli {
                jobs: Some(jobs),
                ..Cli::default()
            };
            let Err(error) = ninja_process_options(&cli) else {
                anyhow::bail!("job count {jobs} should be rejected");
            };
            ensure!(
                error.kind() == ErrorKind::InvalidInput,
                "job count {jobs} returned {:?}, not InvalidInput",
                error.kind()
            );
        }
        Ok(())
    }

    #[test]
    fn ninja_process_options_preserves_a_valid_job_count() -> Result<()> {
        let cli = Cli {
            jobs: Some(8),
            ..Cli::default()
        };
        let options = ninja_process_options(&cli)?;
        let expected = process::NinjaJobCount::try_new(8)?;
        ensure!(
            options.jobs == Some(expected),
            "a present valid job count should be preserved, got {:?}",
            options.jobs
        );
        Ok(())
    }

    #[test]
    fn ninja_process_options_in_binds_the_verified_directory() -> Result<()> {
        let cli = Cli {
            directory: Some(camino::Utf8PathBuf::from("link/to/workspace")),
            jobs: Some(4),
            ..Cli::default()
        };
        let verified = Utf8Path::new("/resolved/workspace");
        let options = ninja_process_options_in(&cli, verified)?;
        ensure!(
            options.working_dir.as_deref() == Some(verified),
            "the verified directory should replace the CLI spelling, got {:?}",
            options.working_dir
        );
        let expected_jobs = process::NinjaJobCount::try_new(4)?;
        ensure!(
            options.jobs == Some(expected_jobs),
            "binding the directory should preserve the job count, got {:?}",
            options.jobs
        );
        Ok(())
    }
}
