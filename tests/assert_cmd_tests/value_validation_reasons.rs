//! End-to-end coverage for the reason printed beneath a rejected option value.
//!
//! The generic `clap-error-value-validation` headline names only the argument
//! and value. These cases drive the real binary to prove that the validator's
//! own localized reason follows it, and that clap's untranslated parser text
//! does not.

use super::create_netsuke_command;
use anyhow::{Context, Result, ensure};
use rstest::rstest;
use tempfile::tempdir;
use test_support::fluent::normalize_fluent_isolates;

/// Run Netsuke in an empty workspace and return the rejection it prints.
///
/// # Errors
///
/// Return an error if the workspace or process cannot be set up, if the
/// arguments are accepted, or if stderr is not UTF-8.
fn rejection(args: &[&str]) -> Result<String> {
    let workspace = tempdir().context("create rejection workspace")?;
    let output = create_netsuke_command(workspace.path())
        .args(args)
        .output()
        .context("run rejected invocation")?;
    ensure!(
        !output.status.success(),
        "{args:?} must be rejected: {:?}",
        output.status
    );
    let stderr = String::from_utf8(output.stderr).context("diagnostic stderr is UTF-8")?;
    Ok(normalize_fluent_isolates(&stderr))
}

/// Each validator's translated reason, with any bounds, follows the headline.
#[rstest]
#[case::zero_en(
    "en-US",
    ["--jobs", "0"],
    [
        "Validation failed for --jobs <N>: 0",
        "Jobs must be between 1 and 64."
    ]
)]
#[case::above_maximum_en(
    "en-US",
    ["--jobs", "65"],
    [
        "Validation failed for --jobs <N>: 65",
        "Jobs must be between 1 and 64."
    ]
)]
#[case::not_a_number_en(
    "en-US",
    ["--jobs", "abc"],
    [
        "Validation failed for --jobs <N>: abc",
        "abc is not a valid number."
    ]
)]
#[case::zero_fr(
    "fr",
    ["--jobs", "0"],
    [
        "Échec de la validation de --jobs <N> : 0",
        "Le nombre de tâches doit être compris entre 1 et 64."
    ]
)]
#[case::above_maximum_fr(
    "fr",
    ["--jobs", "65"],
    [
        "Échec de la validation de --jobs <N> : 65",
        "Le nombre de tâches doit être compris entre 1 et 64."
    ]
)]
#[case::not_a_number_fr(
    "fr",
    ["--jobs", "abc"],
    [
        "Échec de la validation de --jobs <N> : abc",
        "abc n'est pas un nombre valide."
    ]
)]
#[case::scheme_fr(
    "fr",
    ["--fetch-allow-scheme", "1bad"],
    [
        "Échec de la validation de --fetch-allow-scheme <SCHEME> : 1bad",
        "Le schéma « 1bad » doit commencer par une lettre ASCII."
    ]
)]
#[case::multi_line_value(
    "en-US",
    ["--fetch-allow-scheme", "a\nb"],
    [
        "Validation failed for --fetch-allow-scheme <SCHEME>: a\nb",
        "Invalid scheme 'a\nb'."
    ]
)]
fn rejected_value_states_the_localized_reason(
    #[case] locale: &str,
    #[case] argument: [&str; 2],
    #[case] lines: [&str; 2],
) -> Result<()> {
    let ([flag, value], [headline, reason]) = (argument, lines);
    let stderr = rejection(&["--locale", locale, flag, value, "build"])?;
    let expected = format!("error: {headline}\n{reason}\n\nUsage: ");
    ensure!(
        stderr.starts_with(&expected),
        "expected {expected:?} to open the diagnostic, got: {stderr:?}"
    );
    Ok(())
}

/// The JSON document carries the reason as well as the headline.
#[rstest]
fn json_rejection_states_the_localized_reason() -> Result<()> {
    let stderr = rejection(&["--json", "--locale", "fr", "--jobs", "65", "build"])?;
    let expected = concat!(
        "Échec de la validation de --jobs <N> : 65\\n",
        "Le nombre de tâches doit être compris entre 1 et 64."
    );
    ensure!(
        stderr.contains(expected),
        "expected {expected:?} in the JSON diagnostic, got: {stderr}"
    );
    Ok(())
}

/// Clap's own parsers explain failures in English only, so nothing is added.
#[rstest]
fn clap_typed_rejection_adds_no_untranslated_reason() -> Result<()> {
    let stderr = rejection(&["--locale", "fr", "--manifest-fuel", "abc", "build"])?;
    let headline = "error: Échec de la validation de --manifest-fuel <FUEL> : abc\n";
    ensure!(
        stderr.starts_with(headline) && !stderr.contains("invalid digit"),
        "expected only the translated headline, got: {stderr:?}"
    );
    Ok(())
}

/// An empty value keeps the validator's own diagnostic, without a headline.
#[rstest]
#[case::scheme("--fetch-allow-scheme=", "Le schéma ne doit pas être vide.")]
fn empty_value_keeps_the_validator_diagnostic(
    #[case] argument: &str,
    #[case] reason: &str,
) -> Result<()> {
    let stderr = rejection(&["--locale", "fr", argument, "build"])?;
    let expected = format!("error: {reason}\n\nUsage: ");
    ensure!(
        stderr.starts_with(&expected),
        "expected {expected:?} to open the diagnostic, got: {stderr:?}"
    );
    Ok(())
}
