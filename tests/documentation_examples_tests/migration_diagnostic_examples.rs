//! Contracts for the diagnostics and configuration the migration guide quotes.
//!
//! The guide prints the message a reader will meet after upgrading, so each
//! quoted message is reproduced from the release and compared with its fence.
//! A message that is merely registered could drift from the product unnoticed.

use super::*;

/// Return the text of a one-line `text` fence.
fn documented_message(example_id: &str) -> Result<String> {
    let example = documented_example(example_id)?;
    ensure!(
        example.language == "text" && example.body.lines().count() == 1,
        "{example_id} should be a one-line text fence"
    );
    Ok(example.body.trim_end().to_owned())
}

/// Generate from `manifest` in JSON mode and return the first diagnostic.
fn first_diagnostic(manifest: &str, config: Option<&str>) -> Result<Value> {
    let workspace = tempfile::tempdir().context("create diagnostic workspace")?;
    test_fs::write(workspace.path().join("Netsukefile"), manifest)?;
    if let Some(contents) = config {
        test_fs::write(workspace.path().join(".netsuke.toml"), contents)?;
    }
    let run = run_netsuke_in(
        workspace.path(),
        &["--json", "--locale", "en-US", "generate"],
    )?;
    ensure!(
        !run.success,
        "the manifest should be rejected, but generated:\n{}",
        run.stdout
    );
    let document: Value =
        serde_json::from_str(&run.stderr).context("parse the diagnostic document")?;
    document
        .pointer("/diagnostics/0")
        .cloned()
        .context("the document should carry a diagnostic")
}

/// Collect a diagnostic's summary and causes with Fluent isolates removed.
fn diagnostic_text(diagnostic: &Value) -> Vec<String> {
    let causes = diagnostic
        .get("causes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    diagnostic
        .get("message")
        .into_iter()
        .chain(causes)
        .filter_map(Value::as_str)
        .map(normalize_fluent_isolates)
        .collect()
}

/// Build a one-target manifest declaring `version` verbatim.
fn manifest_declaring(version: &str) -> String {
    format!("netsuke_version: {version}\ntargets:\n  - name: hello\n    command: echo hello\n")
}

/// Each schema rejection prints the message its fence quotes and the remedy.
#[rstest]
#[case::missing(
    "migration-schema-version-missing-message",
    "targets:\n  - name: hello\n    command: echo hello\n".to_owned()
)]
#[case::not_canonical(
    "migration-schema-version-invalid-message",
    manifest_declaring("\"1.0.1\"")
)]
#[case::not_a_string("migration-schema-version-invalid-message", manifest_declaring("1"))]
#[case::unsupported(
    "migration-schema-version-unsupported-message",
    manifest_declaring("\"1.1.0\"")
)]
fn schema_rejection_prints_the_documented_message(
    #[case] example_id: &str,
    #[case] manifest: String,
) -> Result<()> {
    let documented = documented_message(example_id)?;
    let diagnostic = first_diagnostic(&manifest, None)?;
    let printed = diagnostic_text(&diagnostic);
    ensure!(
        printed.iter().any(|line| line == &documented),
        "{example_id} should match a printed cause, got {printed:?}"
    );
    let remedy = documented_message("migration-schema-version-remedy")?;
    ensure!(
        diagnostic.get("help").and_then(Value::as_str) == Some(remedy.as_str()),
        "the rejection should carry the documented remedy, got {diagnostic}"
    );
    ensure!(
        diagnostic.get("code").and_then(Value::as_str) == Some("netsuke::manifest::parse"),
        "the guide says the JSON code is netsuke::manifest::parse, got {diagnostic}"
    );
    Ok(())
}

/// The two ANSI-C rejections print the messages their fences quote.
#[rstest]
#[case::marker_inside_the_string(
    "migration-ansi-c-marker-message",
    "echo $'input: {{ ins }}' > {{ outs }}"
)]
#[case::escape_bearing_string("migration-ansi-c-escape-message", r"echo $'a\'b' > {{ outs }}")]
fn ansi_c_rejection_prints_the_documented_message(
    #[case] example_id: &str,
    #[case] script: &str,
) -> Result<()> {
    let manifest = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "targets:\n",
            "  - name: output.txt\n",
            "    sources: input.txt\n",
            "    script: |\n",
            "      {script}\n",
        ),
        script = script
    );
    let documented = documented_message(example_id)?;
    let printed = diagnostic_text(&first_diagnostic(&manifest, None)?);
    ensure!(
        printed.iter().any(|line| line == &documented),
        "{example_id} should match a printed cause, got {printed:?}"
    );
    Ok(())
}

/// A non-array project blocklist stops loading; the array form is accepted.
#[test]
fn project_blocklist_examples_are_refused_and_accepted_as_documented() -> Result<()> {
    let manifest = manifest_declaring("\"1.0.0\"");
    let before = documented_example("migration-project-blocklist-before")?;
    ensure!(before.language == "toml", "the blocklist example is TOML");
    let printed = diagnostic_text(&first_diagnostic(&manifest, Some(&before.body))?);
    let refusal = "Validation failed for 'env_block_var'";
    ensure!(
        printed.iter().any(|line| line.contains(refusal)),
        "a non-array blocklist should be refused by name, got {printed:?}"
    );
    let guide = test_fs::read_to_string("docs/v0-1-0-migration-guide.md")
        .context("read the migration guide")?;
    ensure!(
        guide.contains(refusal),
        "the migration guide should quote {refusal:?}"
    );

    let after = documented_example("migration-project-blocklist-after")?;
    let workspace = tempfile::tempdir().context("create blocklist workspace")?;
    test_fs::write(workspace.path().join("Netsukefile"), &manifest)?;
    test_fs::write(workspace.path().join(".netsuke.toml"), after.body)?;
    let run = run_netsuke_in(
        workspace.path(),
        &["--json", "--locale", "en-US", "generate"],
    )?;
    assert_success(&run, "array-form project blocklists")
}

/// The shared-list pair differs only by the quote the first entry leaves open.
///
/// The boundary check belongs to the PowerShell route, which is the default
/// only on Windows, so the pair is pinned by structure here: the "before"
/// entry must end inside a double-quoted string and the "after" entry must
/// close it, with nothing else changed.
#[test]
fn powershell_shared_list_examples_differ_only_by_the_open_quote() -> Result<()> {
    let before = documented_example("migration-powershell-shared-list-before")?;
    let after = documented_example("migration-powershell-shared-list-after")?;
    let open_entry = "      - Write-Output \"prefix\n";
    let closed_entry = "      - Write-Output \"prefix\"\n";
    ensure!(
        before.body.contains(open_entry) && !before.body.contains(closed_entry),
        "the before example should leave its first entry's quote open:\n{}",
        before.body
    );
    ensure!(
        before.body.replace(open_entry, closed_entry) == after.body,
        "the after example should only close the quote:\n{}",
        after.body
    );
    Ok(())
}

/// The Rust "after" snippets name fields the public types still declare, and
/// the "before" snippets name the ones that were removed.
#[rstest]
#[case::invalid_command(
    "migration-invalid-command-reason",
    "src/ir/graph/error.rs",
    "snippet",
    "reason: &'static str"
)]
#[case::ninja_request(
    "migration-ninja-request",
    "src/runner/process/request.rs",
    "cli: &",
    "pub options: &'a NinjaProcessOptions"
)]
fn rust_migration_snippets_track_the_public_types(
    #[case] pair_id: &str,
    #[case] source_path: &str,
    #[case] removed: &str,
    #[case] declared: &str,
) -> Result<()> {
    let before = documented_example(&format!("{pair_id}-before"))?;
    let after = documented_example(&format!("{pair_id}-after"))?;
    ensure!(
        before.language.starts_with("rust") && after.language.starts_with("rust"),
        "the {pair_id} pair should be Rust fences"
    );
    let source =
        test_fs::read_to_string(source_path).with_context(|| format!("read {source_path}"))?;
    ensure!(
        source.contains(declared),
        "{source_path} should still declare `{declared}`"
    );
    let field = declared
        .trim_start_matches("pub ")
        .split(':')
        .next()
        .context("a declaration names its field")?;
    ensure!(
        after.body.contains(field) && !after.body.contains(removed),
        "{pair_id}-after should use `{field}` and drop `{removed}`"
    );
    ensure!(
        before.body.contains(removed),
        "{pair_id}-before should show the removed `{removed}`"
    );
    Ok(())
}
