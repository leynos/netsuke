//! Executable contracts for the v0.1.0 migration guide's examples.
//!
//! Each "Before" manifest must still behave as the guide says it does after
//! upgrading, and each "After" manifest must be accepted, so the guide cannot
//! recommend a rewrite the release rejects or describe a rejection that no
//! longer happens. The recipes are POSIX text, so the module is compiled only
//! where the POSIX route is the default.

use super::*;

/// Generate Ninja for a documented manifest in JSON mode.
///
/// JSON mode is used because it carries the cause chain as fields, and the
/// generated Ninja text as one value.
fn generate_documented_manifest(example_id: &str) -> Result<NetsukeRun> {
    let workspace = manifest_workspace(example_id)?;
    run_netsuke_in(
        workspace.path(),
        &["--json", "--locale", "en-US", "generate"],
    )
}

/// Extract the generated Ninja text from a successful JSON result document.
fn generated_ninja(run: &NetsukeRun, context: &str) -> Result<String> {
    assert_success(run, context)?;
    let document: Value =
        serde_json::from_str(&run.stdout).with_context(|| format!("parse {context} result"))?;
    document
        .pointer("/result/content")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .with_context(|| format!("{context} should carry the generated Ninja text"))
}

/// Collapse runs of whitespace so wrapped prose can be searched for a phrase.
fn normalize_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A manifest the guide says still builds, and the recipe text that proves it.
#[rstest]
// The old spelling is still accepted, but reaches the shell as variables.
#[case::script_dollar_in_before(
    "migration-script-dollar-in-before",
    &["$$in", "$$out"],
    &["input.txt >"]
)]
#[case::script_dollar_in_after(
    "migration-script-dollar-in-after",
    &["cat input.txt > output.txt"],
    &["$$in"]
)]
// A leftover `$$` is now escaped again, so the shell receives `$$PATH`.
#[case::shell_dollar_before("migration-shell-dollar-before", &["$$$$PATH"], &[])]
#[case::shell_dollar_after("migration-shell-dollar-after", &["\"$$PATH\""], &["$$$$"])]
#[case::backslash_marker_after(
    "migration-backslash-marker-after",
    &["greeting.txt > greeting.txt"],
    &["\\greeting.txt"]
)]
#[case::substitution_closer_after_quoted(
    "migration-substitution-closer-after-quoted",
    &["# trailing comment", "echo input.txt > output.txt"],
    &[]
)]
#[case::substitution_closer_after_escaped(
    "migration-substitution-closer-after-escaped",
    &["#literal", "echo input.txt > output.txt"],
    &[]
)]
#[case::heredoc_delimiter_after(
    "migration-heredoc-delimiter-after",
    &["$$DELIM", "> output.txt"],
    &[]
)]
#[case::schema_version_after("migration-schema-version-after", &["echo hello"], &[])]
// The marker now follows the closing quote, so it is encoded as a bare word.
#[case::ansi_c_marker_after(
    "migration-ansi-c-marker-after",
    &["input.txt > output.txt"],
    &[]
)]
fn migration_manifest_generates_the_documented_recipe(
    #[case] example_id: &str,
    #[case] present: &[&str],
    #[case] absent: &[&str],
) -> Result<()> {
    let run = generate_documented_manifest(example_id)?;
    let ninja = generated_ninja(&run, example_id)?;
    for needle in present {
        ensure!(
            ninja.contains(needle),
            "{example_id} should generate recipe text containing {needle:?}, got:\n{ninja}"
        );
    }
    for needle in absent {
        ensure!(
            !ninja.contains(needle),
            "{example_id} should not generate recipe text containing {needle:?}, got:\n{ninja}"
        );
    }
    Ok(())
}

/// A manifest the guide says is rejected, and the cause the guide quotes.
#[rstest]
#[case::backslash_marker_before(
    "migration-backslash-marker-before",
    "Invalid command interpolation:"
)]
#[case::substitution_closer_before(
    "migration-substitution-closer-before",
    "Ambiguous command substitution boundary at character"
)]
#[case::heredoc_delimiter_before(
    "migration-heredoc-delimiter-before",
    "unsupported heredoc delimiter syntax: expansion"
)]
#[case::order_only_cycle("migration-order-only-cycle", "Circular dependency detected:")]
#[case::schema_version_before(
    "migration-schema-version-before",
    "The manifest must declare 'netsuke_version'."
)]
#[case::ansi_c_marker_before(
    "migration-ansi-c-marker-before",
    "recipe marker inside a protected shell region"
)]
fn migration_manifest_is_rejected_with_the_quoted_cause(
    #[case] example_id: &str,
    #[case] quoted_cause: &str,
) -> Result<()> {
    let run = generate_documented_manifest(example_id)?;
    ensure!(
        !run.success,
        "{example_id} should be rejected, but generated:\n{}",
        run.stdout
    );
    let document: Value = serde_json::from_str(&run.stderr)
        .with_context(|| format!("parse {example_id} diagnostic document"))?;
    let causes = document
        .pointer("/diagnostics/0/causes")
        .and_then(Value::as_array)
        .with_context(|| format!("{example_id} diagnostic should carry causes"))?;
    ensure!(
        causes
            .iter()
            .filter_map(Value::as_str)
            .any(|cause| normalize_fluent_isolates(cause).contains(quoted_cause)),
        "{example_id} should be rejected with {quoted_cause:?}, got {causes:?}"
    );
    let guide = normalize_whitespace(
        &test_fs::read_to_string("docs/v0-1-0-migration-guide.md")
            .context("read the migration guide")?,
    );
    ensure!(
        guide.contains(quoted_cause),
        "the migration guide's error list should quote {quoted_cause:?}"
    );
    Ok(())
}

/// The default output for a rejected recipe prints the context line and the
/// cause beneath it, which is what lets the guide quote both without `--json`.
#[test]
fn rejected_recipe_prints_the_context_line_and_its_cause() -> Result<()> {
    let workspace = manifest_workspace("migration-backslash-marker-before")?;
    let run = run_netsuke_in(
        workspace.path(),
        &["--locale", "en-US", "--progress", "never", "generate"],
    )?;
    ensure!(!run.success, "the backslash example should be rejected");
    let stderr = normalize_fluent_isolates(&run.stderr);
    let guide = normalize_whitespace(
        &test_fs::read_to_string("docs/v0-1-0-migration-guide.md")
            .context("read the migration guide")?,
    );
    for printed in [
        "Failed to build graph from the manifest.",
        "Invalid command interpolation:",
    ] {
        ensure!(
            stderr.contains(printed),
            "the default output should print {printed:?}, got:\n{stderr}"
        );
        ensure!(
            guide.contains(printed),
            "the migration guide should quote {printed:?}"
        );
    }
    Ok(())
}

/// The guide repeats examples from the other documents; a repeated
/// example must not drift from the tested original.
#[rstest]
#[case(
    "migration-windows-bash-compatibility",
    "guide-windows-bash-compatibility"
)]
#[case("migration-environment-policy", "guide-manifest-environment-policy")]
#[case("migration-crates-io-install", "readme-crates-io-install")]
#[case("migration-order-only-cycle", "guide-order-only-cycle-manifest")]
#[case("migration-release-candidate-action", "guide-release-candidate-action")]
fn migration_example_matches_its_original(
    #[case] migration_id: &str,
    #[case] original_id: &str,
) -> Result<()> {
    let migration = documented_example(migration_id)?;
    let original = documented_example(original_id)?;
    ensure!(
        migration.language == original.language && migration.body == original.body,
        "{migration_id} should match {original_id}:\n{}\nversus\n{}",
        migration.body,
        original.body
    );
    Ok(())
}

#[test]
fn migration_command_examples_name_live_commands() -> Result<()> {
    let help = documented_example("migration-help-targets")?;
    ensure!(
        help.body == "netsuke help targets\n",
        "the help targets example drifted"
    );
    let workspace = manifest_workspace("guide-first-build-manifest")?;
    let run = run_netsuke_in(workspace.path(), &["help", "targets"])?;
    assert_success(&run, "migration help targets example")?;
    ensure!(
        run.stdout.contains("hello.txt"),
        "help targets should list the manifest's target, got:\n{}",
        run.stdout
    );

    let policy = documented_example("migration-environment-policy-commands")?;
    for flag in [
        "--env-allow-var CI",
        "--env-block-var AWS_SECRET_ACCESS_KEY",
    ] {
        ensure!(
            policy.body.contains(flag),
            "the environment policy commands should pass {flag}"
        );
    }
    let live_help = run_netsuke_in(Path::new("."), &["--locale", "en-US", "--help"])?;
    assert_success(&live_help, "top-level help")?;
    for flag in ["--env-allow-var", "--env-block-var"] {
        ensure!(
            live_help.stdout.contains(flag),
            "the CLI should still accept {flag}"
        );
    }

    let build_tools = documented_example("migration-install-build-tools")?;
    ensure!(
        build_tools.body.starts_with("make install-build-tools\n"),
        "the linker example should install through the make target"
    );
    let makefile = test_fs::read_to_string("Makefile").context("read Makefile")?;
    ensure!(
        makefile
            .lines()
            .any(|line| line.starts_with("install-build-tools:")),
        "the Makefile should still define install-build-tools"
    );
    Ok(())
}
