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

use anyhow::{Context, Result, ensure};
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

    /// The lane's selection arguments over the whole corpus.
    #[must_use]
    pub fn corpus_args(&self) -> Vec<String> {
        self.selection_args(&[])
    }

    /// The same corpus with every exclusion removed.
    ///
    /// The wider check compares this counterfactual with [`Self::corpus_args`].
    /// A source it cannot neutralize is refused rather than silently left in
    /// place, because an exclusion this observation cannot see would make the
    /// guarantee unsound.
    ///
    /// # Errors
    ///
    /// Returns an error when an exclusion argument has no value, or when
    /// `extra-args` names a configuration file that may itself carry
    /// exclusions.
    pub fn counterfactual_args(&self) -> Result<Vec<String>> {
        let mut args = Vec::new();
        let mut words = self.extra_args.iter();
        while let Some(word) = words.next() {
            if word == "--config" || word.starts_with("--config=") {
                anyhow::bail!(
                    "the lane's extra-args names a cargo-mutants configuration \
                     file, which the wider exclusion check does not neutralize: \
                     {word}"
                );
            }
            if takes_separate_exclusion_value(word) {
                exclusion_value(word, &mut words)?;
                continue;
            }
            if is_inline_exclusion(word) {
                continue;
            }
            args.push(word.clone());
        }
        Ok(args)
    }
}

/// Consume a separate-value exclusion flag's value and check it is usable.
///
/// # Errors
///
/// Returns an error when the flag is the last argument or its value is blank.
fn exclusion_value<'a>(flag: &str, words: &mut std::slice::Iter<'a, String>) -> Result<&'a String> {
    let value = words
        .next()
        .with_context(|| format!("the lane's extra-args exclusion `{flag}` has no value"))?;
    ensure!(
        !value.trim().is_empty(),
        "the lane's extra-args exclusion `{flag}` has an empty value"
    );
    Ok(value)
}

/// True when `word` is an exclusion flag whose value is the next argument.
fn takes_separate_exclusion_value(word: &str) -> bool {
    matches!(word, "--exclude" | "--exclude-re" | "-e" | "-E")
}

/// True when `word` carries an exclusion value inline.
fn is_inline_exclusion(word: &str) -> bool {
    if word.starts_with("--exclude=") || word.starts_with("--exclude-re=") {
        return true;
    }
    if word.len() <= 2 {
        return false;
    }
    // Clap accepts an attached short-option value, so `-efoo` is `--exclude
    // foo`. The long forms were handled above; anything else beginning `-e` or
    // `-E` is an attached exclusion.
    word.starts_with("-e") || word.starts_with("-E")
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
    //! Unit tests for the caller's argument lexing and counterfactual.

    use super::{Lane, is_inline_exclusion, lex, takes_separate_exclusion_value};

    /// A lane with no file exclusions and the given extra arguments.
    fn lane(extra: &[&str]) -> Lane {
        Lane {
            exclude_globs: Vec::new(),
            extra_args: extra.iter().map(|word| (*word).to_owned()).collect(),
        }
    }

    #[test]
    fn the_counterfactual_keeps_features_and_drops_every_exclusion() {
        let lane = lane(&[
            "--all-features",
            "--exclude",
            "src/a.rs",
            "-e",
            "src/b.rs",
            "--exclude-re=name",
            "-Eother",
            "--features",
            "legacy-digests",
        ]);
        let args = lane
            .counterfactual_args()
            .expect("the exclusions all have values");

        assert_eq!(
            args,
            ["--all-features", "--features", "legacy-digests"],
            "only the non-exclusion arguments may remain"
        );
    }

    #[test]
    fn the_counterfactual_rejects_a_valueless_exclusion() {
        let error = lane(&["--exclude"])
            .counterfactual_args()
            .expect_err("a trailing exclusion has no value");
        assert!(
            error.to_string().contains("no value"),
            "the failure must name the missing value: {error}"
        );
    }

    #[test]
    fn the_counterfactual_refuses_a_configuration_file() {
        let error = lane(&["--config", "mutants.toml"])
            .counterfactual_args()
            .expect_err("a configuration file may carry exclusions");
        assert!(
            error.to_string().contains("configuration"),
            "the failure must name the configuration: {error}"
        );
    }

    #[test]
    fn exclusion_forms_are_recognized() {
        assert!(takes_separate_exclusion_value("--exclude"));
        assert!(takes_separate_exclusion_value("-E"));
        assert!(is_inline_exclusion("--exclude-re=pattern"));
        assert!(is_inline_exclusion("-efile"));
        assert!(
            !takes_separate_exclusion_value("--features"),
            "a feature flag is not an exclusion"
        );
        assert!(
            !is_inline_exclusion("--file=src/a.rs"),
            "a file scope is not an exclusion"
        );
    }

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
