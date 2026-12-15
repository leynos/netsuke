//! Executable contracts for the manifest examples in the v0.1.0 migration guide.
//!
//! A migration guide teaches by contrast: a "before" recipe that the release
//! refuses, the message a user then sees, and the "after" recipe that clears
//! it. Each half is run through the current binary here, so the guide cannot
//! promise a rejection, a message, or a fix that the release does not deliver.

use super::documentation_example_assertions::assert_success;
use super::documentation_examples::documented_example;
use anyhow::{Context, Result, ensure};
use mockable::{DefaultEnv, Env};
use rstest::rstest;
use serde_json::Value;
use tempfile::tempdir;
use test_support::fluent::normalize_fluent_isolates;
use test_support::fs as test_fs;
use test_support::netsuke::{NetsukeRun, run_netsuke_in_with_env};

/// Identifiers of the manifest, message, and fragment examples checked here.
pub const EXAMPLE_IDS: &[&str] = &[
    "migration-ansi-c-after",
    "migration-ansi-c-before",
    "migration-ansi-c-escape-message",
    "migration-backslash-marker-before",
    "migration-backslash-marker-message",
    "migration-backslash-marker-pair",
    "migration-backslash-marker-quoted",
    "migration-case-hash-escaped-fix",
    "migration-case-hash-quoted-fix",
    "migration-case-hash-rejected",
    "migration-path-markers-manifest",
    "migration-powershell-list-after",
    "migration-powershell-list-before",
    "migration-protected-region-message",
    "migration-schema-after",
    "migration-schema-before",
    "migration-schema-help-message",
    "migration-schema-mismatch-message",
    "migration-schema-missing-message",
    "migration-schema-noncanonical-message",
    "migration-windows-recipe-syntax",
];

/// Stable identifier of one documented example.
#[derive(Clone, Copy, Debug)]
struct ExampleId(&'static str);

impl ExampleId {
    /// Identify the guide sections that depend on POSIX lexical rules.
    fn uses_posix_syntax(self) -> bool {
        [
            "migration-ansi-c-",
            "migration-backslash-marker-",
            "migration-case-hash-",
            "migration-path-markers-",
            "migration-protected-region-",
        ]
        .iter()
        .any(|prefix| self.0.starts_with(prefix))
    }
}

/// Complete text of a Netsukefile handed to the binary.
struct Manifest(String);

/// Text a refusal's first cause must contain.
#[derive(Clone, Copy, Debug)]
struct CauseFragment(&'static str);

/// A `netsuke_version` line, or nothing, placed at the top of a manifest.
#[derive(Clone, Copy, Debug)]
struct SchemaDeclaration(&'static str);

/// One single-site edit applied to a documented example.
#[derive(Clone, Copy, Debug)]
struct Rewrite<'a> {
    /// Text that must occur exactly once in the example.
    from: &'a str,
    /// Text that replaces it.
    to: &'a str,
}

impl Manifest {
    /// Load the body of a documented example as a manifest.
    ///
    /// # Errors
    ///
    /// Returns an error when the example is absent.
    fn documented(example: ExampleId) -> Result<Self> {
        Ok(Self(documented_example(example.0)?.body))
    }
}

/// The first diagnostic of a failed `netsuke --json generate` run.
struct Rejection {
    /// First entry of the diagnostic's cause chain, isolates removed.
    cause: String,
    /// Help text attached to the diagnostic, isolates removed.
    help: String,
}

/// Generate each manifest with the shell whose syntax the guide illustrates.
///
/// On Windows only the POSIX examples need the documented Bash route. Bash
/// resolution probes the real executable, so pass the host PATH to that child
/// alone. The PowerShell list examples exercise the Windows default.
///
/// # Errors
///
/// Report fixture setup, missing search path or child process errors.
fn generate_example(
    manifest: &Manifest,
    example: ExampleId,
    arguments: &[&str],
) -> Result<NetsukeRun> {
    let context = example.0;
    let workspace = tempdir().with_context(|| format!("create workspace for {context}"))?;
    test_fs::write(workspace.path().join("Netsukefile"), &manifest.0)
        .with_context(|| format!("write Netsukefile for {context}"))?;
    if cfg!(windows) && example.uses_posix_syntax() {
        let path = DefaultEnv
            .string("PATH")
            .context("Bash requires a search path")?;
        run_netsuke_in_with_env(
            workspace.path(),
            arguments,
            &[("NETSUKE_WINDOWS_SHELL", "bash"), ("PATH", &path)],
        )
    } else {
        run_netsuke_in_with_env(workspace.path(), arguments, &[])
    }
}

/// Generate Ninja for `manifest` and return the diagnostic that refuses it.
///
/// # Errors
///
/// Returns an error when the manifest is accepted, or when the failure does
/// not carry a JSON diagnostic with a cause.
fn rejection_for(manifest: &Manifest, example: ExampleId) -> Result<Rejection> {
    let context = example.0;
    let run = generate_example(manifest, example, &["--json", "generate"])?;
    ensure!(
        !run.success,
        "{context} should be rejected; stdout:\n{}",
        run.stdout
    );
    let document: Value = serde_json::from_str(&run.stderr)
        .with_context(|| format!("parse JSON diagnostics for {context}: {}", run.stderr))?;
    let diagnostic = document
        .pointer("/diagnostics/0")
        .with_context(|| format!("{context} should report a diagnostic"))?;
    let text_at = |pointer: &str| {
        diagnostic
            .pointer(pointer)
            .and_then(Value::as_str)
            .map_or_else(String::new, normalize_fluent_isolates)
    };
    Ok(Rejection {
        cause: text_at("/causes/0"),
        help: text_at("/help"),
    })
}

/// Assert that `manifest` generates Ninja without a diagnostic.
///
/// # Errors
///
/// Returns an error carrying the captured output when generation fails.
fn assert_accepted(manifest: &Manifest, example: ExampleId) -> Result<()> {
    let run = generate_example(manifest, example, &["--progress", "never", "generate"])?;
    assert_success(&run, example.0)
}

/// Return the one line of a documented message example.
///
/// # Errors
///
/// Returns an error when the example is missing or is not a `text` fence.
fn documented_message(message: ExampleId) -> Result<String> {
    let example_id = message.0;
    let example = documented_example(example_id)?;
    ensure!(
        example.language == "text",
        "{example_id} should be a text fence, got '{}'",
        example.language
    );
    Ok(example.body.trim_end().to_owned())
}

/// Replace exactly one occurrence of `from` in a documented example's body.
///
/// The rewrites the guide describes are single-site edits, so a helper that
/// silently replaced nothing, or several sites, would let a test pass against
/// a manifest other than the one the guide describes.
///
/// # Errors
///
/// Returns an error when `from` does not occur exactly once.
fn rewritten_example(example: ExampleId, rewrite: Rewrite<'_>) -> Result<Manifest> {
    let Manifest(body) = Manifest::documented(example)?;
    ensure!(
        body.matches(rewrite.from).count() == 1,
        "{} should contain exactly one '{}'",
        example.0,
        rewrite.from
    );
    Ok(Manifest(body.replacen(rewrite.from, rewrite.to, 1)))
}

/// Every "after" manifest must be accepted exactly as the guide prints it.
#[rstest]
#[case(ExampleId("migration-schema-after"))]
#[case(ExampleId("migration-powershell-list-after"))]
#[case(ExampleId("migration-path-markers-manifest"))]
#[case(ExampleId("migration-ansi-c-after"))]
#[case(ExampleId("migration-backslash-marker-pair"))]
#[case(ExampleId("migration-backslash-marker-quoted"))]
fn documented_fix_generates_ninja(#[case] example: ExampleId) -> Result<()> {
    assert_accepted(&Manifest::documented(example)?, example)
}

/// Every "before" manifest must still be refused, for the stated reason.
///
/// PowerShell reports the open command-list region directly. POSIX parsing
/// diagnoses the same example as unparseable shell syntax.
#[rstest]
#[case(
    ExampleId("migration-schema-before"),
    CauseFragment("declares manifest schema 0.1, but this Netsuke supports schema 1.0.")
)]
#[case(
    ExampleId("migration-powershell-list-before"),
    CauseFragment(if cfg!(windows) {
        "PowerShell command-list entry 1 ends inside double_quoted_string"
    } else {
        "Invalid command interpolation: unparseable shell syntax"
    })
)]
#[case(
    ExampleId("migration-case-hash-rejected"),
    CauseFragment("Ambiguous command substitution boundary")
)]
#[case(
    ExampleId("migration-ansi-c-before"),
    CauseFragment("recipe marker inside a protected shell region")
)]
#[case(
    ExampleId("migration-backslash-marker-before"),
    CauseFragment("escape sequence before a recipe marker")
)]
fn documented_before_manifest_is_rejected(
    #[case] example: ExampleId,
    #[case] expected: CauseFragment,
) -> Result<()> {
    let rejection = rejection_for(&Manifest::documented(example)?, example)?;
    ensure!(
        rejection.cause.contains(expected.0),
        "{} should be rejected with '{}', got '{}'",
        example.0,
        expected.0,
        rejection.cause
    );
    Ok(())
}

/// Each schema message must be the text printed for the fault it documents.
#[rstest]
#[case::missing(ExampleId("migration-schema-missing-message"), SchemaDeclaration(""))]
#[case::noncanonical(
    ExampleId("migration-schema-noncanonical-message"),
    SchemaDeclaration("netsuke_version: \"1.0.1\"\n")
)]
#[case::mismatch(
    ExampleId("migration-schema-mismatch-message"),
    SchemaDeclaration("netsuke_version: \"1.1.0\"\n")
)]
fn schema_message_matches_the_binary(
    #[case] message: ExampleId,
    #[case] declaration: SchemaDeclaration,
) -> Result<()> {
    let manifest = Manifest(format!(
        "{}targets:\n  - name: hello\n    command: echo hello\n",
        declaration.0
    ));
    let rejection = rejection_for(&manifest, message)?;
    let documented = documented_message(message)?;
    ensure!(
        rejection.cause == documented,
        "{} drifted\ndocumented: {documented}\nactual: {}",
        message.0,
        rejection.cause
    );
    let help = documented_message(ExampleId("migration-schema-help-message"))?;
    ensure!(
        rejection.help == help,
        "the schema help text drifted\ndocumented: {help}\nactual: {}",
        rejection.help
    );
    Ok(())
}

/// Each recipe-marker message must be printed by the fault it documents.
///
/// The triggers are the guide's own accepted manifests with the one fault the
/// section describes introduced, so each message is tied to its cause.
#[rstest]
#[case::backslash(
    ExampleId("migration-backslash-marker-message"),
    ExampleId("migration-path-markers-manifest"),
    Rewrite { from: "> {{ outs }}", to: "> \\{{ outs }}" }
)]
#[case::protected_region(
    ExampleId("migration-protected-region-message"),
    ExampleId("migration-ansi-c-after"),
    Rewrite { from: "$'input: '{{ ins }}", to: "$'input: {{ ins }}'" }
)]
#[case::escape_bearing(
    ExampleId("migration-ansi-c-escape-message"),
    ExampleId("migration-ansi-c-after"),
    Rewrite { from: "$'input: '", to: "$'input:\\t'" }
)]
fn marker_message_matches_the_binary(
    #[case] message: ExampleId,
    #[case] accepted: ExampleId,
    #[case] fault: Rewrite<'static>,
) -> Result<()> {
    let rejection = rejection_for(&rewritten_example(accepted, fault)?, message)?;
    let documented = documented_message(message)?;
    ensure!(
        rejection.cause == documented,
        "{} drifted\ndocumented: {documented}\nactual: {}",
        message.0,
        rejection.cause
    );
    Ok(())
}

/// Both one-line rewrites must clear the `)#` rejection they are offered for.
#[rstest]
#[case(ExampleId("migration-case-hash-quoted-fix"))]
#[case(ExampleId("migration-case-hash-escaped-fix"))]
fn case_hash_rewrite_clears_the_rejection(#[case] fix: ExampleId) -> Result<()> {
    let Manifest(replacement) = Manifest::documented(fix)?;
    let manifest = rewritten_example(
        ExampleId("migration-case-hash-rejected"),
        Rewrite {
            from: "      echo \"$(case x in x) :;; esac)# trailing comment\"\n",
            to: &replacement,
        },
    )?;
    assert_accepted(&manifest, fix)
}

/// Both spellings in the Windows recipe comparison must be valid recipes.
///
/// The fence is a fragment holding a POSIX `command` and its PowerShell
/// rewrite, so each is placed in a manifest of its own.
#[test]
fn windows_recipe_comparison_holds_two_valid_commands() -> Result<()> {
    let comparison = ExampleId("migration-windows-recipe-syntax");
    let Manifest(fragment) = Manifest::documented(comparison)?;
    let commands = fragment
        .lines()
        .filter(|line| line.starts_with("command: "))
        .collect::<Vec<_>>();
    ensure!(
        commands.len() == 2,
        "the comparison should hold a before and an after command, found {commands:?}"
    );
    for command in commands {
        let manifest = Manifest(format!(
            "netsuke_version: \"1.0.0\"\ntargets:\n  - name: out.txt\n    sources: input.txt\n    {command}\n"
        ));
        assert_accepted(&manifest, comparison)?;
    }
    Ok(())
}
