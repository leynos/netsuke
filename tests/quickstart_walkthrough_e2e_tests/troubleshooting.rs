//! Contracts for the quick start's troubleshooting section.
//!
//! The section quotes diagnostics and promises what the default output shows
//! beneath them, so each failure is reproduced and compared with the text.

use super::*;
use rstest::rstest;

/// A manifest whose YAML does not parse, at line 4, column 14.
const MALFORMED_YAML: &str =
    "netsuke_version: \"1.0.0\"\ntargets:\n  - name: a\n    command: [unclosed\n";

/// The troubleshooting headings and the causes the default output prints.
///
/// Each case reproduces a failure and requires every quoted fragment both in
/// the live human-readable output and in the quick start, so the guide cannot
/// promise a cause the default output no longer prints.
#[rstest]
#[case::missing_manifest(
    None,
    &["Manifest 'Netsukefile' not found in the current directory."],
    &["Manifest 'Netsukefile' not found in the current directory."]
)]
#[case::structure_failure_keeps_the_context_line(
    Some("netsuke_version: \"1.0.0\"\ntargets:\n  - name: a\n    comand: x\n"),
    &["Failed to load manifest at Netsukefile.", "unknown field `comand`"],
    &["\"Failed to load manifest at …\" line"]
)]
#[case::graph_failure_prints_its_cause(
    Some("netsuke_version: \"1.0.0\"\ntargets:\n  - name: hello.o\n    rule: missing\n"),
    &[
        "Failed to build graph from the manifest.",
        "Rule 'missing' referenced by target 'hello.o' was not found.",
    ],
    &[
        "Failed to build graph from the manifest.",
        "Rule 'missing' referenced by target 'hello.o' was not found.",
    ]
)]
fn troubleshooting_headings_quote_live_diagnostics(
    #[case] manifest: Option<&str>,
    #[case] printed: &[&str],
    #[case] documented: &[&str],
) -> Result<()> {
    let workspace = tempfile::tempdir().context("create troubleshooting workspace")?;
    if let Some(contents) = manifest {
        test_fs::write(workspace.path().join("Netsukefile"), contents)?;
    }
    let run = run_walkthrough(workspace.path(), &["build"])?;
    ensure!(!run.success, "the troubleshooting case should fail");
    let stderr = normalize_fluent_isolates(&run.stderr);
    for fragment in printed {
        ensure!(
            stderr.contains(fragment),
            "the default output should print '{fragment}', got:\n{stderr}"
        );
    }
    let quickstart = read_quickstart()?;
    for fragment in documented {
        ensure!(
            quickstart.contains(fragment),
            "docs/quickstart.md should quote '{fragment}'"
        );
    }
    Ok(())
}

/// Read the quick start with wrapped prose collapsed onto one line.
fn read_quickstart() -> Result<String> {
    let text = test_fs::read_to_string("docs/quickstart.md").context("read docs/quickstart.md")?;
    Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[test]
fn yaml_mistake_is_drawn_as_a_snippet_in_place_of_the_context_line() -> Result<()> {
    let workspace = tempfile::tempdir().context("create YAML troubleshooting workspace")?;
    test_fs::write(workspace.path().join("Netsukefile"), MALFORMED_YAML)?;
    let run = run_walkthrough(workspace.path(), &["build"])?;
    ensure!(!run.success, "a malformed manifest should fail");
    let stderr = normalize_fluent_isolates(&run.stderr);
    ensure!(
        stderr.contains("Netsukefile:4:14") && stderr.contains("command: [unclosed"),
        "the default output should quote the offending line with its position, got:\n{stderr}"
    );
    ensure!(
        !stderr.contains("Failed to load manifest"),
        "the snippet should replace the context line, got:\n{stderr}"
    );
    ensure!(
        read_quickstart()?.contains("so it replaces the \"Failed to load manifest at …\" line"),
        "docs/quickstart.md should say the snippet replaces the context line"
    );
    Ok(())
}

#[test]
fn json_mode_reports_the_same_cause_as_a_document() -> Result<()> {
    assert_commands("quickstart-json-diagnostic", "netsuke --json build\n")?;
    assert_commands(
        "quickstart-select-manifest",
        "netsuke --file path/to/manifest.yml build\n",
    )?;
    let workspace = tempfile::tempdir().context("create JSON troubleshooting workspace")?;
    test_fs::write(workspace.path().join("Netsukefile"), MALFORMED_YAML)?;
    let run = run_walkthrough(workspace.path(), &["--json", "build"])?;
    ensure!(
        !run.success,
        "a malformed manifest should fail in JSON mode"
    );
    let document: serde_json::Value =
        serde_json::from_str(&run.stderr).context("parse the JSON diagnostic document")?;
    let causes = document
        .pointer("/diagnostics/0/causes")
        .and_then(serde_json::Value::as_array)
        .context("the diagnostic should carry a causes array")?;
    ensure!(
        causes
            .iter()
            .filter_map(serde_json::Value::as_str)
            .any(|cause| cause.contains("line") && cause.contains("column")),
        "the causes should locate the YAML mistake, got: {causes:?}"
    );
    Ok(())
}

/// Return the single line a documented `text` output fence holds.
fn documented_output_line(example_id: &str) -> Result<String> {
    let example = documented_example(example_id)?;
    ensure!(
        example.language == "text" && example.body.lines().count() == 1,
        "{example_id} should be a one-line text fence"
    );
    Ok(example.body.trim_end().to_owned())
}

#[test]
fn missing_ninja_reports_the_documented_diagnostic() -> Result<()> {
    let workspace = tempfile::tempdir().context("create missing-Ninja workspace")?;
    install_manifest(workspace.path(), "quickstart-first-manifest")?;
    // No PATH override: the helper's isolated, empty directory is searched,
    // so Ninja cannot be found.
    let run =
        run_netsuke_in_with_env(workspace.path(), &["build"], &[("NETSUKE_LOCALE", "en-US")])?;
    ensure!(!run.success, "a build without Ninja should fail");
    let stderr = normalize_fluent_isolates(&run.stderr);
    let documented = documented_output_line("quickstart-ninja-spawn-failure-output")?;
    ensure!(
        stderr.contains(&documented) && stderr.contains("netsuke::runner::ninja_spawn_failed"),
        "the failure should print '{documented}' under its code, got:\n{stderr}"
    );
    ensure!(
        read_quickstart()?.contains("### \"Could not start the Ninja program\""),
        "docs/quickstart.md should head the section with the diagnostic"
    );
    Ok(())
}

/// The override examples name `NETSUKE_NINJA`, so prove the variable decides
/// which program Netsuke starts: the diagnostic names the overridden path.
#[test]
fn ninja_override_examples_select_the_program_netsuke_starts() -> Result<()> {
    assert_commands(
        "quickstart-ninja-override",
        "NETSUKE_NINJA=/opt/ninja/bin/ninja netsuke build\n",
    )?;
    assert_commands(
        "quickstart-ninja-restore-executable",
        "chmod +x /path/to/ninja\n",
    )?;
    let powershell = documented_example("quickstart-ninja-override-powershell")?;
    ensure!(
        powershell.language == "powershell"
            && powershell.body
                == "$env:NETSUKE_NINJA = 'C:\\tools\\ninja\\ninja.exe'\nnetsuke build\n",
        "the PowerShell override example drifted: {:?}",
        powershell.body
    );
    let workspace = tempfile::tempdir().context("create override workspace")?;
    install_manifest(workspace.path(), "quickstart-first-manifest")?;
    let run = run_netsuke_in_with_env(
        workspace.path(),
        &["build"],
        &[
            ("NETSUKE_LOCALE", "en-US"),
            ("NETSUKE_NINJA", "/opt/ninja/bin/absent-ninja"),
        ],
    )?;
    let stderr = normalize_fluent_isolates(&run.stderr);
    ensure!(
        !run.success
            && stderr.contains("Could not start the Ninja program `/opt/ninja/bin/absent-ninja`."),
        "NETSUKE_NINJA should select the program Netsuke starts, got:\n{stderr}"
    );
    Ok(())
}

#[test]
fn failed_recipe_reports_the_documented_summary() -> Result<()> {
    let Some(workspace) = walkthrough_workspace() else {
        return Ok(());
    };
    test_fs::write(
        workspace.path().join("Netsukefile"),
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "targets:\n",
            "  - name: hello.txt\n",
            "    command: \"false\"\n",
            "defaults:\n",
            "  - hello.txt\n",
        ),
    )?;
    let run = run_walkthrough(workspace.path(), &["build"])?;
    ensure!(!run.success, "a failing recipe should fail the build");
    let stderr = normalize_fluent_isolates(&run.stderr);
    let documented = documented_output_line("quickstart-ninja-build-failure-output")?;
    ensure!(
        stderr.contains(&documented) && stderr.contains("netsuke::runner::ninja_failed"),
        "the failure should print '{documented}' under its code, got:\n{stderr}"
    );
    // A failing tool run is not reproducible without breaking Ninja itself,
    // so the tool wording is pinned to the message catalogue that renders it.
    let tool = documented_output_line("quickstart-ninja-tool-failure-output")?;
    let catalogue = test_fs::read_to_string("locales/en-US/messages.ftl")
        .context("read the en-US message catalogue")?;
    ensure!(
        tool.starts_with("Ninja tool `clean` reported a failure ")
            && catalogue.contains("= Ninja tool `{ $tool }` reported a failure { $status }."),
        "the en-US catalogue should render '{tool}'"
    );
    Ok(())
}
