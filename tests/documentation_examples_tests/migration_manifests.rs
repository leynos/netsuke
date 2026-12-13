//! Executable contracts for the manifest examples in the v0.1.0 migration guide.
//!
//! A migration guide teaches by contrast: a "before" recipe that the release
//! refuses, the message a user then sees, and the "after" recipe that clears
//! it. Each half is run through the current binary here, so the guide cannot
//! promise a rejection, a message, or a fix that the release does not deliver.

use super::documentation_example_assertions::assert_success;
use super::documentation_examples::{documented_example, manifest_workspace};
use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_json::Value;
use tempfile::tempdir;
use test_support::fluent::normalize_fluent_isolates;
use test_support::fs as test_fs;
use test_support::netsuke::run_netsuke_in;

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

/// The first diagnostic of a failed `netsuke --json generate` run.
struct Rejection {
    /// First entry of the diagnostic's cause chain, isolates removed.
    cause: String,
    /// Help text attached to the diagnostic, isolates removed.
    help: String,
}

/// Generate Ninja for `manifest` and return the diagnostic that refuses it.
///
/// # Errors
///
/// Returns an error when the manifest is accepted, or when the failure does
/// not carry a JSON diagnostic with a cause.
fn rejection_for(manifest: &str, context: &str) -> Result<Rejection> {
    let workspace = tempdir().with_context(|| format!("create workspace for {context}"))?;
    test_fs::write(workspace.path().join("Netsukefile"), manifest)
        .with_context(|| format!("write Netsukefile for {context}"))?;
    let run = run_netsuke_in(workspace.path(), &["--json", "generate"])?;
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
fn assert_accepted(manifest: &str, context: &str) -> Result<()> {
    let workspace = tempdir().with_context(|| format!("create workspace for {context}"))?;
    test_fs::write(workspace.path().join("Netsukefile"), manifest)
        .with_context(|| format!("write Netsukefile for {context}"))?;
    let run = run_netsuke_in(workspace.path(), &["--progress", "never", "generate"])?;
    assert_success(&run, context)
}

/// Return the one line of a documented message example.
///
/// # Errors
///
/// Returns an error when the example is missing or is not a `text` fence.
fn documented_message(example_id: &str) -> Result<String> {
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
fn rewritten_example(example_id: &str, from: &str, to: &str) -> Result<String> {
    let example = documented_example(example_id)?;
    ensure!(
        example.body.matches(from).count() == 1,
        "{example_id} should contain exactly one '{from}'"
    );
    Ok(example.body.replacen(from, to, 1))
}

/// Every "after" manifest must be accepted exactly as the guide prints it.
#[rstest]
#[case("migration-schema-after")]
#[case("migration-powershell-list-after")]
#[case("migration-path-markers-manifest")]
#[case("migration-ansi-c-after")]
#[case("migration-backslash-marker-pair")]
#[case("migration-backslash-marker-quoted")]
fn documented_fix_generates_ninja(#[case] example_id: &str) -> Result<()> {
    let workspace = manifest_workspace(example_id)?;
    let run = run_netsuke_in(workspace.path(), &["--progress", "never", "generate"])?;
    assert_success(&run, example_id)
}

/// Every "before" manifest must still be refused, for the stated reason.
///
/// The open PowerShell string is refused by whichever recipe shell the host
/// selects, so only the shared prefix of that message is asserted.
#[rstest]
#[case(
    "migration-schema-before",
    "declares manifest schema 0.1, but this Netsuke supports schema 1.0."
)]
#[case("migration-powershell-list-before", "Invalid command interpolation: ")]
#[case(
    "migration-case-hash-rejected",
    "Ambiguous command substitution boundary"
)]
#[case(
    "migration-ansi-c-before",
    "recipe marker inside a protected shell region"
)]
#[case(
    "migration-backslash-marker-before",
    "escape sequence before a recipe marker"
)]
fn documented_before_manifest_is_rejected(
    #[case] example_id: &str,
    #[case] expected_cause: &str,
) -> Result<()> {
    let example = documented_example(example_id)?;
    let rejection = rejection_for(&example.body, example_id)?;
    ensure!(
        rejection.cause.contains(expected_cause),
        "{example_id} should be rejected with '{expected_cause}', got '{}'",
        rejection.cause
    );
    Ok(())
}

/// Each schema message must be the text printed for the fault it documents.
#[rstest]
#[case::missing("migration-schema-missing-message", "")]
#[case::noncanonical(
    "migration-schema-noncanonical-message",
    "netsuke_version: \"1.0.1\"\n"
)]
#[case::mismatch("migration-schema-mismatch-message", "netsuke_version: \"1.1.0\"\n")]
fn schema_message_matches_the_binary(
    #[case] example_id: &str,
    #[case] declaration: &str,
) -> Result<()> {
    let manifest = format!("{declaration}targets:\n  - name: hello\n    command: echo hello\n");
    let rejection = rejection_for(&manifest, example_id)?;
    let documented = documented_message(example_id)?;
    ensure!(
        rejection.cause == documented,
        "{example_id} drifted\ndocumented: {documented}\nactual: {}",
        rejection.cause
    );
    let help = documented_message("migration-schema-help-message")?;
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
    "migration-backslash-marker-message",
    "migration-path-markers-manifest",
    "> {{ outs }}",
    "> \\{{ outs }}"
)]
#[case::protected_region(
    "migration-protected-region-message",
    "migration-ansi-c-after",
    "$'input: '{{ ins }}",
    "$'input: {{ ins }}'"
)]
#[case::escape_bearing(
    "migration-ansi-c-escape-message",
    "migration-ansi-c-after",
    "$'input: '",
    "$'input:\\t'"
)]
fn marker_message_matches_the_binary(
    #[case] message_id: &str,
    #[case] accepted_id: &str,
    #[case] from: &str,
    #[case] to: &str,
) -> Result<()> {
    let manifest = rewritten_example(accepted_id, from, to)?;
    let rejection = rejection_for(&manifest, message_id)?;
    let documented = documented_message(message_id)?;
    ensure!(
        rejection.cause == documented,
        "{message_id} drifted\ndocumented: {documented}\nactual: {}",
        rejection.cause
    );
    Ok(())
}

/// Both one-line rewrites must clear the `)#` rejection they are offered for.
#[rstest]
#[case("migration-case-hash-quoted-fix")]
#[case("migration-case-hash-escaped-fix")]
fn case_hash_rewrite_clears_the_rejection(#[case] example_id: &str) -> Result<()> {
    let rewrite = documented_example(example_id)?;
    let manifest = rewritten_example(
        "migration-case-hash-rejected",
        "      echo \"$(case x in x) :;; esac)# trailing comment\"\n",
        &rewrite.body,
    )?;
    assert_accepted(&manifest, example_id)
}

/// Both spellings in the Windows recipe comparison must be valid recipes.
///
/// The fence is a fragment holding a POSIX `command` and its PowerShell
/// rewrite, so each is placed in a manifest of its own.
#[test]
fn windows_recipe_comparison_holds_two_valid_commands() -> Result<()> {
    let example = documented_example("migration-windows-recipe-syntax")?;
    let commands = example
        .body
        .lines()
        .filter(|line| line.starts_with("command: "))
        .collect::<Vec<_>>();
    ensure!(
        commands.len() == 2,
        "the comparison should hold a before and an after command, found {commands:?}"
    );
    for command in commands {
        let manifest = format!(
            "netsuke_version: \"1.0.0\"\ntargets:\n  - name: out.txt\n    sources: input.txt\n    {command}\n"
        );
        assert_accepted(&manifest, command)?;
    }
    Ok(())
}
