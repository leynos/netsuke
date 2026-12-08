//! Bounded-diagnostic tests for rejected shell definitions.
//!
//! A rejection diagnostic must name the offending field while never echoing an
//! argument vector, an offending value in full, or an ambient environment
//! value: those can carry operator secrets, and the message reaches both a
//! terminal and a machine consumer.
//!
//! The preview cases count emitted UTF-8 bytes. A quoted preview promises at
//! most 64 bytes including both quotes and the `…` marker; a bare field name
//! promises the same 64 bytes without a frame. Human and JSON modes decode to
//! the same message, so each case checks both.

use super::{
    OPERATOR_CONFIG, RELATIVE_EXECUTABLE, SENTINEL, Startup, definition_body,
    ensure_rejected_before_compilation, generate_with_operator_config, json_failure, stderr_of,
};
use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_json::Value;
use std::path::Path;

/// Mark a value that is visible only to the child process's environment.
const AMBIENT_MARKER: &str = "ambient-marker-value-that-must-not-be-printed";

/// Text a diagnostic prints immediately before quoting a rejected value.
const VALUE_IS: &str = "value is \"";

/// Text a diagnostic prints immediately before quoting the declaring file.
const DECLARED_IN: &str = "declared in \"";

/// Emitted-byte ceiling for one preview, including its quotes and marker.
///
/// Mirrors `PREVIEW_MAX_BYTES` in `src/cli/config/shells/preview.rs`.
const DIAGNOSTIC_BUDGET: usize = 64;

/// The visible marker a preview appends when it omits input.
const MARKER: char = '…';

#[rstest]
#[case::non_string_argument(
    "[[shells]]\nname = \"dash\"\nexecutable = \"dash\"\nargs = [\"super-secret-token\", 42]\n",
    "shells[0].args",
    "argument 1 must be a string",
    "super-secret-token"
)]
#[case::oversized_name(
    "[[shells]]\nname = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\nexecutable = \"dash\"\nargs = [\"-c\"]\n",
    "shells[0].name",
    "at most 63 bytes",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
)]
#[case::control_character_name(
    "[[shells]]\nname = \"dash\\u0007\"\nexecutable = \"dash\"\nargs = [\"-c\"]\n",
    "shells[0].name",
    "invalid shell name character",
    "\u{7}"
)]
fn diagnostics_are_bounded_and_never_echo_argument_vectors(
    #[case] definition: &str,
    #[case] key: &str,
    #[case] expected: &str,
    #[case] forbidden: &str,
) -> Result<()> {
    let startup = Startup::new()?;
    startup.write("user/netsuke/config.toml", definition)?;

    // An ambient value must never be echoed either. It is set only for the
    // child, so the assertion cannot be satisfied by the parent's environment.
    let output = startup
        .command(&["generate", "--output", SENTINEL])
        .env("AMBIENT_TEST_MARKER", AMBIENT_MARKER)
        .output()
        .context("run netsuke with an ambient marker")?;

    ensure_rejected_before_compilation(&startup, &output, key)?;
    let stderr = stderr_of(&output);
    ensure!(
        stderr.contains(expected),
        "diagnostic should contain {expected:?}, got: {stderr}"
    );
    ensure!(
        !stderr.contains(forbidden),
        "diagnostic should not echo {forbidden:?}, got: {stderr}"
    );
    ensure!(
        !stderr.contains(AMBIENT_MARKER),
        "diagnostic should not echo an ambient value, got: {stderr}"
    );
    Ok(())
}

/// Name the file that declared a rejected definition.
///
/// The same key and index can appear in several layers, so a diagnostic that
/// named only `shells[0].executable` would leave the operator guessing which
/// file to edit. The diagnostic renders the declaring path through the same
/// escaping and length bound as any other rejected text, and discovery reports
/// the canonical spelling of a path rather than the one the harness happened to
/// create, so the assertion compares against both: the quoted preview must be a
/// faithful escaped prefix of the canonical path, and, when the directory
/// holding the file lies inside the reachable part of the preview, it must also
/// name that directory.
#[test]
fn a_rejection_names_the_declaring_file() -> Result<()> {
    let startup = Startup::new()?;
    let output = generate_with_operator_config(&startup, RELATIVE_EXECUTABLE)?;

    ensure_rejected_before_compilation(&startup, &output, "shells[0].executable")?;
    let stderr = stderr_of(&output);
    let message = human_message(&stderr)?;
    let declaring = startup.path().join(OPERATOR_CONFIG);
    let canonical = dunce::canonicalize(&declaring)
        .with_context(|| format!("canonicalize {}", declaring.display()))?;
    let escaped = escaped_text(&canonical.to_string_lossy());
    let shown = quoted_preview(message, DECLARED_IN)?;
    let prefix = shown.strip_suffix(MARKER).unwrap_or(shown);

    ensure!(
        !prefix.is_empty() && escaped.starts_with(prefix),
        "diagnostic should quote an escaped prefix of {escaped}, got: {shown:?}"
    );
    let directory = Path::new(OPERATOR_CONFIG)
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .context("the operator configuration should sit in a named directory")?;
    // The preview holds a whole-character prefix of the escaped path and
    // reserves the marker and both quotes inside its budget. Only a directory
    // name inside that reachable prefix must be present; a longer temporary
    // root legitimately pushes it past the cut.
    let content_budget = DIAGNOSTIC_BUDGET - 2;
    let reachable_budget = content_budget.saturating_sub(MARKER.len_utf8());
    let reachable = byte_prefix(&escaped, reachable_budget);
    ensure!(
        !reachable.contains(directory) || prefix.contains(directory),
        "diagnostic should reach the configuration directory {directory:?}, got: {shown:?}"
    );
    Ok(())
}

/// Bound an overlong declaring path before it reaches the terminal.
///
/// A directory name is operator-supplied text, so it may be far longer than a
/// readable diagnostic should quote. The preview must truncate it, say so, and
/// stay within the emitted-byte budget in both human and JSON modes. Escaping
/// has its own unit tests beside the renderer, because a control character
/// cannot appear in a directory name on every platform.
#[test]
fn an_overlong_declaring_path_is_bounded() -> Result<()> {
    let startup = Startup::new()?;
    let untrusted = startup.write(
        &format!("{}/untrusted.toml", "x".repeat(90)),
        &definition_body("dash"),
    )?;
    let selector = untrusted.to_string_lossy().into_owned();

    let human_output = startup
        .command(&["--config", &selector, "generate", "--output", SENTINEL])
        .output()
        .context("run netsuke with an explicit selector")?;
    ensure_rejected_before_compilation(&startup, &human_output, "shells")?;
    let human = human_message(&stderr_of(&human_output))?.to_owned();

    let json_output = startup
        .command(&[
            "--config", &selector, "--json", "generate", "--output", SENTINEL,
        ])
        .output()
        .context("run netsuke with an explicit selector in JSON mode")?;
    ensure!(
        !json_output.status.success(),
        "JSON startup should still reject the definition"
    );
    let document = json_failure(&json_output)?;
    let json = json_message(&document)?.to_owned();

    ensure!(
        human == json,
        "human and JSON modes must decode to the same message:\nhuman: {human}\nJSON: {json}"
    );
    let preview = quoted_preview(&human, DECLARED_IN)?;
    ensure_quoted_preview_within_budget(preview)?;
    ensure!(
        preview.ends_with(MARKER),
        "diagnostic should mark a truncated path, got: {preview:?}"
    );
    Ok(())
}

/// Bound a long rejected executable value in both diagnostic modes.
#[test]
fn a_long_rejected_executable_is_previewed_within_budget() -> Result<()> {
    let startup = Startup::new()?;
    let executable = format!("bin/{}", "a".repeat(120));
    let definition =
        format!("[[shells]]\nname = \"dash\"\nexecutable = \"{executable}\"\nargs = [\"-c\"]\n");

    let (human, json) = messages_in_both_modes(&startup, &definition)?;
    ensure!(
        human == json,
        "human and JSON modes must decode to the same message:\nhuman: {human}\nJSON: {json}"
    );
    ensure!(
        human.contains(VALUE_IS),
        "diagnostic should quote the executable value, got: {human}"
    );

    let preview = quoted_preview(&human, VALUE_IS)?;
    ensure_quoted_preview_within_budget(preview)?;
    ensure!(
        preview.ends_with(MARKER),
        "an overlong executable must be marked, got: {preview:?}"
    );
    ensure!(
        !human.contains(&executable),
        "the full executable must not be echoed, got: {human}"
    );
    Ok(())
}

/// Bound a long unknown field name in both diagnostic modes.
#[test]
fn a_long_unknown_field_is_bounded_in_both_modes() -> Result<()> {
    let startup = Startup::new()?;
    let field = "z".repeat(100);
    let definition = format!(
        "[[shells]]\nname = \"dash\"\nexecutable = \"dash\"\nargs = [\"-c\"]\n{field} = true\n"
    );

    let (human, json) = messages_in_both_modes(&startup, &definition)?;
    ensure!(
        human == json,
        "human and JSON modes must decode to the same message:\nhuman: {human}\nJSON: {json}"
    );

    let key = validation_key(&human)?;
    let shown = key
        .strip_prefix("shells[0].")
        .with_context(|| format!("the key should name the unknown field, got: {key}"))?;
    ensure!(
        shown.len() <= DIAGNOSTIC_BUDGET,
        "the bare field preview must stay within {DIAGNOSTIC_BUDGET} bytes, got {}: {shown:?}",
        shown.len()
    );
    ensure!(
        shown.ends_with(MARKER),
        "the field preview must state the omission, got: {shown:?}"
    );
    ensure!(
        !human.contains(&field),
        "the full field name must not be echoed, got: {human}"
    );
    Ok(())
}

/// Escape a control character in an unknown field name in both modes.
#[test]
fn a_control_bearing_unknown_field_is_escaped_in_both_modes() -> Result<()> {
    let startup = Startup::new()?;
    let definition = "[[shells]]\nname = \"dash\"\nexecutable = \"dash\"\nargs = [\"-c\"]\n\"evil\\u0007field\" = true\n";

    let (human, json) = messages_in_both_modes(&startup, definition)?;
    ensure!(
        human == json,
        "human and JSON modes must decode to the same message:\nhuman: {human}\nJSON: {json}"
    );
    ensure!(
        validation_key(&human)? == "shells[0].evil\\u{7}field",
        "the field key should carry the visible escape spelling, got: {human}"
    );
    ensure!(
        !human.contains('\u{7}'),
        "a raw control must never reach the diagnostic, got: {human}"
    );
    Ok(())
}

/// Read the quoted preview that follows `prefix`, skipping escaped characters.
fn quoted_preview<'a>(text: &'a str, prefix: &str) -> Result<&'a str> {
    let (_, after) = text
        .split_once(prefix)
        .with_context(|| format!("diagnostic should contain {prefix:?}, got: {text}"))?;
    let end = unescaped_quote(after)
        .with_context(|| format!("diagnostic should close the preview after {prefix:?}"))?;
    after
        .get(..end)
        .with_context(|| format!("preview boundary {end} should split {after:?}"))
}

/// Return the byte index of the first quote a backslash does not escape.
///
/// Toggling on each backslash tracks whether the run before a quote is even or
/// odd. That skips an escaped delimiter such as `\"` while still finding the
/// closing quote after any number of literal backslashes.
fn unescaped_quote(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        match character {
            '\\' => escaped = !escaped,
            '"' if !escaped => return Some(index),
            _ => escaped = false,
        }
    }
    None
}

/// Return the longest whole-character prefix of `text` within `budget` bytes.
fn byte_prefix(text: &str, budget: usize) -> &str {
    let mut end = 0_usize;
    for (index, character) in text.char_indices() {
        let next = index + character.len_utf8();
        if next > budget {
            break;
        }
        end = next;
    }
    text.get(..end).unwrap_or_default()
}

/// Render text the way a diagnostic does before quoting it.
///
/// Control characters take their `escape_debug` spelling. Unlike the production
/// renderer this never truncates, because the caller allows for the bound
/// separately.
fn escaped_text(text: &str) -> String {
    text.chars().flat_map(char::escape_debug).collect()
}

/// Run `definition` in both diagnostic modes and return the decoded messages.
fn messages_in_both_modes(startup: &Startup, definition: &str) -> Result<(String, String)> {
    let human_output = generate_with_operator_config(startup, definition)?;
    ensure_rejected_before_compilation(startup, &human_output, "shells")?;
    let human = human_message(&stderr_of(&human_output))?.to_owned();

    let json_definition = format!("json = true\n{definition}");
    let json_output = generate_with_operator_config(startup, &json_definition)?;
    ensure!(
        !json_output.status.success(),
        "JSON startup should still reject the definition"
    );
    let document = json_failure(&json_output)?;
    let json = json_message(&document)?.to_owned();
    ensure!(
        !startup.sentinel_exists(),
        "neither mode should compile a manifest"
    );
    Ok((human, json))
}

/// Return the human-mode validation message from `stderr`.
fn human_message(stderr: &str) -> Result<&str> {
    stderr
        .lines()
        .find(|line| line.starts_with("Validation failed for "))
        .with_context(|| {
            format!("human diagnostic should carry a validation message, got: {stderr}")
        })
}

/// Return the first JSON diagnostic message from `document`.
fn json_message(document: &Value) -> Result<&str> {
    document
        .get("diagnostics")
        .and_then(Value::as_array)
        .and_then(|diagnostics| diagnostics.first())
        .and_then(|diagnostic| diagnostic.get("message"))
        .and_then(Value::as_str)
        .with_context(|| format!("JSON diagnostic should carry a message, got: {document}"))
}

/// Return the validation key a message names.
fn validation_key(message: &str) -> Result<&str> {
    let rest = message
        .strip_prefix("Validation failed for '")
        .with_context(|| format!("message should name a validation key, got: {message}"))?;
    rest.split_once('\'')
        .map(|(key, _)| key)
        .with_context(|| format!("message should close the validation key, got: {message}"))
}

/// Assert one quoted preview counts its frame inside the emitted-byte budget.
fn ensure_quoted_preview_within_budget(preview: &str) -> Result<()> {
    let total = preview.len() + 2;
    ensure!(
        total <= DIAGNOSTIC_BUDGET,
        "a quoted preview must include both quotes within {DIAGNOSTIC_BUDGET} bytes, got {total}: {preview:?}"
    );
    Ok(())
}
