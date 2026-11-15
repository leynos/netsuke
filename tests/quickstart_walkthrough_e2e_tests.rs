//! End-to-end contract for the quick-start walkthrough.
//!
//! The quick start is the first document a newcomer follows, so every step is
//! executed here against the published text: the manifests are loaded from
//! `docs/quickstart.md`, built with a real Ninja, and the outputs and messages
//! the guide promises are asserted. The troubleshooting headings quote
//! diagnostics, so those are reproduced too.

#![cfg(unix)]

pub mod documentation_examples;

#[path = "documentation_examples/assertions.rs"]
mod documentation_example_assertions;

#[path = "quickstart_walkthrough_e2e_tests/troubleshooting.rs"]
mod troubleshooting;

use anyhow::{Context, Result, ensure};
use documentation_example_assertions::assert_success;
use documentation_examples::documented_example;
use std::path::Path;
use tempfile::TempDir;
use test_support::fluent::normalize_fluent_isolates;
use test_support::fs as test_fs;
use test_support::netsuke::{NetsukeRun, run_netsuke_in_with_env};
use test_support::ninja::ninja_integration_workspace;

#[expect(
    clippy::disallowed_methods,
    reason = "end-to-end adapter forwarding the host executable search path into an isolated child process"
)]
fn host_executable_path() -> Result<String> {
    std::env::var("PATH").context("read host PATH")
}

/// Run `netsuke` in `workspace` with the host tools the walkthrough needs.
fn run_walkthrough(workspace: &Path, args: &[&str]) -> Result<NetsukeRun> {
    let path = host_executable_path()?;
    run_netsuke_in_with_env(
        workspace,
        args,
        &[
            ("NETSUKE_NINJA", "ninja"),
            ("PATH", path.as_str()),
            ("NETSUKE_LOCALE", "en-US"),
        ],
    )
}

/// Replace the workspace `Netsukefile` with a documented manifest.
fn install_manifest(workspace: &Path, example_id: &str) -> Result<()> {
    let example = documented_example(example_id)?;
    ensure!(
        example.language == "yaml",
        "{example_id} should be a YAML manifest"
    );
    test_fs::write(workspace.join("Netsukefile"), example.body)
        .with_context(|| format!("write {example_id} as the Netsukefile"))
}

/// Assert that a shell fence still lists exactly the commands the test runs.
fn assert_commands(example_id: &str, expected: &str) -> Result<()> {
    let example = documented_example(example_id)?;
    ensure!(
        example.language == "sh" && example.body == expected,
        "{example_id} drifted from the executed walkthrough: {:?}",
        example.body
    );
    Ok(())
}

/// Read a file the walkthrough tells the reader to `cat`.
fn read_output(workspace: &Path, name: &str) -> Result<String> {
    test_fs::read_to_string(workspace.join(name)).with_context(|| format!("read {name}"))
}

/// Probe for Ninja, returning `None` so a host without it skips the walkthrough.
fn walkthrough_workspace() -> Option<TempDir> {
    ninja_integration_workspace().ok()
}

#[test]
fn first_build_reports_the_documented_output() -> Result<()> {
    let Some(workspace) = walkthrough_workspace() else {
        return Ok(());
    };
    assert_commands(
        "quickstart-check-prerequisites",
        "netsuke --version\nninja --version\n",
    )?;
    assert_commands(
        "quickstart-create-project",
        "mkdir hello-netsuke\ncd hello-netsuke\n",
    )?;
    assert_commands("quickstart-first-build", "netsuke\n")?;
    assert_commands("quickstart-first-build-result", "cat hello.txt\n")?;
    install_manifest(workspace.path(), "quickstart-first-manifest")?;

    let version = run_walkthrough(workspace.path(), &["--version"])?;
    assert_success(&version, "netsuke --version")?;

    let first = run_walkthrough(workspace.path(), &[])?;
    assert_success(&first, "quick-start first build")?;
    let output = normalize_fluent_isolates(&format!("{}{}", first.stdout, first.stderr));
    let documented = documented_example("quickstart-first-build-output")?;
    for line in documented.body.lines() {
        ensure!(
            output.contains(line),
            "the first build should print '{line}', got:\n{output}"
        );
    }
    ensure!(
        read_output(workspace.path(), "hello.txt")? == "Hello from Netsuke!\n",
        "the first build should write the documented greeting"
    );

    let second = run_walkthrough(workspace.path(), &[])?;
    assert_success(&second, "quick-start repeated build")?;
    ensure!(
        second.stdout.contains("ninja: no work to do."),
        "an unchanged project should report no work, got:\n{}",
        second.stdout
    );
    Ok(())
}

#[test]
fn variables_step_writes_the_documented_greeting() -> Result<()> {
    let Some(workspace) = walkthrough_workspace() else {
        return Ok(());
    };
    assert_commands("quickstart-variables-build", "netsuke\ncat greeting.txt\n")?;
    install_manifest(workspace.path(), "quickstart-variables-manifest")?;

    let run = run_walkthrough(workspace.path(), &[])?;
    assert_success(&run, "quick-start variables build")?;
    ensure!(
        read_output(workspace.path(), "greeting.txt")? == "Hello, World!\n",
        "the variables step should render both variables into the greeting"
    );
    Ok(())
}

#[test]
fn foreach_step_builds_one_output_per_input_and_rebuilds_incrementally() -> Result<()> {
    let Some(workspace) = walkthrough_workspace() else {
        return Ok(());
    };
    assert_commands(
        "quickstart-create-inputs",
        "echo \"Content A\" > input_a.txt\necho \"Content B\" > input_b.txt\n",
    )?;
    assert_commands(
        "quickstart-foreach-build",
        "netsuke\ncat output_input_a.out\ncat output_input_b.out\n",
    )?;
    assert_commands(
        "quickstart-inspect-commands",
        "netsuke graph\nnetsuke generate\n",
    )?;
    // The earlier step's output stays in the directory, as it does for a
    // reader, so the pattern must not pick it up.
    test_fs::write(workspace.path().join("greeting.txt"), "Hello, World!\n")?;
    test_fs::write(workspace.path().join("input_a.txt"), "Content A\n")?;
    test_fs::write(workspace.path().join("input_b.txt"), "Content B\n")?;
    install_manifest(workspace.path(), "quickstart-foreach-manifest")?;

    let run = run_walkthrough(workspace.path(), &[])?;
    assert_success(&run, "quick-start foreach build")?;
    ensure!(
        read_output(workspace.path(), "output_input_a.out")? == "CONTENT A\n"
            && read_output(workspace.path(), "output_input_b.out")? == "CONTENT B\n",
        "each input should be upper-cased into its own output"
    );

    test_fs::write(workspace.path().join("input_a.txt"), "Changed A\n")?;
    let rebuild = run_walkthrough(workspace.path(), &[])?;
    assert_success(&rebuild, "quick-start incremental rebuild")?;
    let progress = normalize_fluent_isolates(&rebuild.stdout);
    ensure!(
        progress.contains("[1/1] Building output_input_a.out")
            && !progress.contains("output_input_b.out"),
        "editing one input should rebuild only its output, got:\n{progress}"
    );

    let graph = run_walkthrough(workspace.path(), &["graph"])?;
    assert_success(&graph, "quick-start graph")?;
    ensure!(
        graph.stdout.contains("digraph") && graph.stdout.contains("output_input_a.out"),
        "graph should print the DOT graph, got:\n{}",
        graph.stdout
    );
    let generate = run_walkthrough(workspace.path(), &["generate"])?;
    assert_success(&generate, "quick-start generate")?;
    ensure!(
        generate.stdout.contains("build output_input_b.out:"),
        "generate should print the Ninja build file, got:\n{}",
        generate.stdout
    );
    Ok(())
}
