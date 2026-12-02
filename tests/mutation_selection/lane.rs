//! Read the ordinary mutation lane's own selection inputs.
//!
//! The contract observes the *lane*, so it needs the lane's arguments rather
//! than a private copy of them. They live in the caller workflow's `with:`
//! block. Reading them from there is the point: a broad `exclude-globs` entry
//! then shows up as missing ordinary mutants, however it is spelled, instead of
//! being compared against a list somebody has to remember to update.
//!
//! Only two inputs bear on selection: `exclude-globs` and `extra-args`. The
//! others provision a worker (`install-mold`) or run a preflight
//! (`setup-commands`) and cannot change what the tool enumerates.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

/// The caller workflow, repository-relative.
pub const CALLER_WORKFLOW: &str = ".github/workflows/mutation-testing.yml";

/// The lane's selection arguments, as the shared workflow would turn them into
/// command-line arguments.
#[derive(Debug, Clone, Default)]
pub struct Lane {
    /// `--exclude` globs, in caller order.
    pub exclude_globs: Vec<String>,
    /// Additional arguments appended verbatim, already lexed.
    pub extra_args: Vec<String>,
}

impl Lane {
    /// Read the lane from the caller workflow at `repo`.
    ///
    /// # Errors
    ///
    /// Returns an error when the workflow cannot be read or parsed, or when the
    /// `with:` block is missing, because a contract that cannot see the lane has
    /// nothing to say about it.
    pub fn read(repo: &Path) -> Result<Self> {
        load(repo)
    }

    /// The selection arguments for one `cargo mutants --list` invocation.
    ///
    /// `files` scopes the run to the file under test. Neither sharding nor a
    /// changed-file window is included: either could legitimately omit the
    /// subject, which would make an absence assertion meaningless.
    #[must_use]
    pub fn selection_args(&self, files: &[&str]) -> Vec<String> {
        let mut args = Vec::new();
        for file in files {
            args.push("--file".to_owned());
            args.push((*file).to_owned());
        }
        for glob in &self.exclude_globs {
            args.push("--exclude".to_owned());
            args.push(glob.clone());
        }
        args.extend(self.extra_args.iter().cloned());
        args
    }
}

/// The caller job's `with:` block as the workflow parser delivers it.
#[derive(Debug, Deserialize)]
struct Workflow {
    /// The single calling job.
    jobs: Jobs,
}

/// The workflow's jobs.
#[derive(Debug, Deserialize)]
struct Jobs {
    /// The mutation caller.
    mutation: Job,
}

/// One job.
#[derive(Debug, Deserialize)]
struct Job {
    /// The reusable workflow's inputs.
    with: With,
}

/// The caller's inputs, narrowed to those that affect selection.
#[derive(Debug, Deserialize)]
struct With {
    /// Comma-separated `--exclude` globs.
    #[serde(rename = "exclude-globs", default)]
    exclude_globs: String,
    /// Extra cargo-mutants arguments, shell-lexed by the shared workflow.
    #[serde(rename = "extra-args", default)]
    extra_args: String,
}

/// Read the lane from the caller workflow at `lane_root`.
fn load(lane_root: &Path) -> Result<Lane> {
    let path = lane_root.join(CALLER_WORKFLOW);
    let text = crate::mutation_selection::files::read(lane_root, CALLER_WORKFLOW)?;
    let workflow: Workflow = serde_saphyr::from_str(&text)
        .with_context(|| format!("parse {} as a workflow", path.display()))?;
    let with = workflow.jobs.mutation.with;

    let exclude_globs = with
        .exclude_globs
        .split(',')
        .map(str::trim)
        .filter(|glob| !glob.is_empty())
        .map(str::to_owned)
        .collect();
    let extra_args = lex(&with.extra_args)?;
    Ok(Lane {
        exclude_globs,
        extra_args,
    })
}

/// Split `text` into shell-like words.
///
/// The shared workflow lexes `extra-args` with Python's `shlex`, so quoting and
/// whitespace behave as a shell would. `shlex::split` returns `None` on an
/// unterminated quote, which is reported rather than silently truncated.
fn lex(text: &str) -> Result<Vec<String>> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    shlex::split(text).ok_or_else(|| {
        anyhow::anyhow!("the caller's extra-args contains an unterminated quote: {text}")
    })
}

#[cfg(test)]
mod tests {
    //! Unit tests for the caller's argument lexing.

    use super::lex;

    #[test]
    fn lex_splits_quoted_and_escaped_arguments() {
        let args = lex("--all-features '--exclude=a b' \"--file=c d\" e\\ f")
            .expect("a quoted argument list must lex");
        assert_eq!(
            args,
            ["--all-features", "--exclude=a b", "--file=c d", "e f"],
            "quoting and escaping must be preserved"
        );
    }

    #[test]
    fn lex_accepts_empty_input() {
        assert!(
            lex("   ").expect("blank input must lex").is_empty(),
            "blank input must produce no arguments"
        );
    }

    #[test]
    fn lex_rejects_an_unterminated_quote() {
        let error = lex("'unterminated").expect_err("an unterminated quote must fail");
        assert!(
            error.to_string().contains("unterminated"),
            "the error must name the unterminated quote: {error}"
        );
    }
}
