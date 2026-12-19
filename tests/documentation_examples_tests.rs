//! Executable contracts for examples in the project documentation.

mod documentation_examples;

#[path = "documentation_examples/assertions.rs"]
mod documentation_example_assertions;

// The sweep is POSIX sh, and its fixture runs `sh` and `git`.
#[cfg(unix)]
#[path = "documentation_examples_tests/adr_serial_sweep_output.rs"]
mod adr_serial_sweep_output;

#[cfg(unix)]
#[path = "documentation_examples_tests/adr_serial_sweep.rs"]
mod adr_serial_sweep;

#[cfg(unix)]
#[path = "documentation_examples_tests/adr_serial_sweep_tiebreak.rs"]
mod adr_serial_sweep_tiebreak;

#[path = "documentation_examples_tests/cli_examples.rs"]
mod cli_examples;

#[cfg(feature = "lint")]
#[path = "documentation_examples_tests/lint_examples.rs"]
mod lint_examples;

#[path = "documentation_examples_tests/migration_commands.rs"]
mod migration_commands;

#[path = "documentation_examples_tests/migration_manifests.rs"]
mod migration_manifests;

#[path = "documentation_examples_tests/registry.rs"]
mod registry;

#[path = "documentation_examples_tests/release_publish_input.rs"]
mod release_publish_input;

#[path = "documentation_examples_tests/release_wix_extension.rs"]
mod release_wix_extension;

use anyhow::{Context, Result, ensure};
use documentation_example_assertions::assert_success;
use documentation_examples::{documented_example, load_documented_examples, manifest_workspace};
use rstest::rstest;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use test_support::check_ninja;
use test_support::fluent::normalize_fluent_isolates;
use test_support::fs as test_fs;
use test_support::netsuke::{NetsukeRun, run_netsuke_in, run_netsuke_in_with_env};

/// Assert that a developers' guide snippet is a Rust fence naming the given APIs.
///
/// Several guide snippets duplicate an executable doctest, and pinning the copy
/// to the same identifiers is what keeps the two from drifting silently. The
/// marker identifies the exact fence when a check fails.
fn assert_snippet_names(
    example: &documentation_examples::DocumentedExample,
    needles: &[&str],
) -> Result<()> {
    let example_id = &example.id;
    ensure!(
        example.language == "rust",
        "the {example_id} snippet should be a Rust fence"
    );
    for needle in needles {
        ensure!(
            example.body.contains(needle),
            "the {example_id} snippet should mention {needle}"
        );
    }
    Ok(())
}

/// The developers' guide env-reader snippet must track the API it mirrors.
///
/// The snippet is Rust and is executed as the doctest on `from_str_with_env`.
#[test]
fn env_reader_snippet_mirrors_the_doctest() -> Result<()> {
    assert_snippet_names(
        &documented_example("devguide-env-reader-snippet")?,
        &["from_str_with_env", "EnvReader", "env('PROFILE')"],
    )
}

/// The developers' guide clock snippet must track the API it mirrors.
///
/// The snippet is Rust and is executed as the doctest on `with_clock`.
#[test]
fn clock_snippet_mirrors_the_doctest() -> Result<()> {
    assert_snippet_names(
        &documented_example("devguide-clock-snippet")?,
        &["with_clock", "fixed_clock", "StdlibConfig"],
    )
}

/// The developers' guide Ninja-request snippet must name the API it documents.
///
/// The snippet is the only place the developers' guide constructs the request
/// bundles, so pinning the identifiers keeps it from drifting into prose about
/// types the crate no longer exports.
#[test]
fn ninja_request_snippet_names_both_request_types() -> Result<()> {
    assert_snippet_names(
        &documented_example("devguide-ninja-request-snippet")?,
        &[
            "NinjaBuildRequest",
            "NinjaToolRequest",
            "run_ninja_with",
            "run_ninja_tool_with",
            "CommandEnv::inherit",
        ],
    )
}

/// Require every default target in the generated output to have an edge.
fn assert_default_edges_exist(run: &NetsukeRun, context: impl std::fmt::Display) -> Result<()> {
    let ninja = &run.stdout;
    for default in ninja
        .lines()
        .filter_map(|line| line.strip_prefix("default "))
        .flat_map(str::split_whitespace)
    {
        let edge = format!("build {default}:");
        ensure!(
            ninja.lines().any(|line| line.starts_with(&edge)),
            "{context} default '{default}' should have a generated build edge"
        );
    }
    Ok(())
}

/// Validate generated Ninja output for a guide marker or repository path.
fn assert_generates_valid_ninja(run: &NetsukeRun, source: impl AsRef<str>) -> Result<()> {
    let context = source.as_ref();
    assert_success(run, context)?;
    ensure!(
        run.stdout.contains("rule ") && run.stdout.contains("build "),
        "{context} should generate a Ninja manifest"
    );
    assert_default_edges_exist(run, context)
}

/// Assert that a documented configuration file is accepted by a command.
///
/// The two configuration examples differ only in which file they write and
/// which command reads it, so sharing the setup keeps the thing under test —
/// that the documented file is accepted as written — in one place.
fn documented_configuration_example_is_accepted(
    example: &documentation_examples::DocumentedExample,
    config_filename: &camino::Utf8Path,
    command_arguments: &[&str],
) -> Result<()> {
    let workspace = manifest_workspace("guide-first-build-manifest")?;
    let config_path = workspace.path().join(config_filename);
    test_fs::write(&config_path, &example.body)
        .with_context(|| format!("write documented config {config_filename}"))?;
    let config = config_path
        .to_str()
        .context("temporary config path should be UTF-8")?;
    let mut arguments = vec!["--config", config];
    arguments.extend_from_slice(command_arguments);
    let run = run_netsuke_in(workspace.path(), &arguments)?;
    assert_success(&run, &example.id)
}

fn run_with_fake_ninja(workspace: &Path, args: &[&str]) -> Result<NetsukeRun> {
    let (_ninja_dir, ninja_path) = check_ninja::fake_ninja_check_build_file()?;
    let ninja = ninja_path
        .to_str()
        .context("fake Ninja path should be valid UTF-8")?;
    run_netsuke_in_with_env(workspace, args, &[(netsuke::runner::NINJA_ENV, ninja)])
}

#[test]
fn every_documented_fence_has_a_known_unique_identifier() -> Result<()> {
    let examples = load_documented_examples()?;
    let actual = examples
        .iter()
        .map(|example| example.id.as_str())
        .collect::<BTreeSet<_>>();
    let expected = registry::EXPECTED_EXAMPLE_IDS
        .iter()
        .chain(migration_commands::EXAMPLE_IDS)
        .chain(migration_manifests::EXAMPLE_IDS)
        .copied()
        .collect::<BTreeSet<_>>();
    ensure!(
        actual == expected,
        "documented example registry drifted\nexpected: {expected:#?}\nactual: {actual:#?}"
    );
    Ok(())
}

#[rstest]
#[case("readme-first-build-manifest")]
#[case("guide-first-build-manifest")]
#[case("quickstart-first-manifest")]
#[case("quickstart-vars-manifest")]
#[case("guide-boolean-string-interpolation")]
#[case("guide-complete-manifest")]
#[case("guide-foreach-manifest")]
#[case("guide-macro-manifest")]
#[case("guide-macro-call-block-manifest")]
#[case("guide-command-list")]
#[case("guide-direct-command-list")]
#[case("guide-command-available-manifest")]
#[case("guide-serial-dependency-order-manifest")]
#[case("guide-console-target")]
#[case("stdlib-yaml-syntax-manifest")]
#[case("stdlib-jinja-syntax-manifest")]
#[case("stdlib-optional-rustflags-manifest")]
fn documented_manifest_generates_ninja(#[case] example_id: &str) -> Result<()> {
    let workspace = manifest_workspace(example_id)?;
    let run = run_netsuke_in(workspace.path(), &["--progress", "never", "generate"])?;

    assert_generates_valid_ninja(&run, example_id)
}

/// Keep the console-pool guide example tied to its generated Ninja binding.
#[test]
fn documented_console_example_selects_the_console_pool() -> Result<()> {
    let workspace = manifest_workspace("guide-console-target")?;
    let run = run_netsuke_in(workspace.path(), &["--progress", "never", "generate"])?;

    assert_success(&run, "guide console-pool target")?;
    let has_console_pool = test_support::ninja_edge::edge_has_console_pool(&run.stdout, "lint")
        .context("generated Ninja should contain the lint build edge")?;
    ensure!(
        has_console_pool,
        "the documented lint target should select the console pool: {}",
        run.stdout
    );
    Ok(())
}

#[test]
fn serial_aggregate_example_generates_a_dependency_only_node() -> Result<()> {
    let workspace = manifest_workspace("guide-serial-dependency-order-manifest")?;
    let run = run_netsuke_in(workspace.path(), &["--progress", "never", "generate"])?;

    assert_success(&run, "guide dependency-only serial aggregate")?;
    ensure!(
        run.stdout.contains("build all: phony | .netsuke/serial/"),
        "the documented aggregate should lower to a dependency-only phony node: {}",
        run.stdout
    );
    ensure!(
        !run.stdout.contains("command = :"),
        "the documented aggregate must not emit a shell no-op: {}",
        run.stdout
    );
    Ok(())
}

#[test]
fn documented_fetch_expression_is_registered_but_not_executed() -> Result<()> {
    let example = documented_example("stdlib-fetch-expression")?;
    ensure!(
        example.language == "jinja",
        "fetch example should remain an expression, not an executable manifest"
    );
    ensure!(
        example.body == "{{ fetch('https://example.com/toolchain.json', cache=true) }}\n",
        "fetch expression drifted"
    );
    Ok(())
}

#[derive(Clone, Copy)]
enum CommandListFailureDiagnosticExample {
    Unique,
    Ambiguous,
}

#[rstest]
#[case(CommandListFailureDiagnosticExample::Unique)]
#[case(CommandListFailureDiagnosticExample::Ambiguous)]
fn command_list_failure_diagnostic_examples_match_exact_output(
    #[case] diagnostic_case: CommandListFailureDiagnosticExample,
) -> Result<()> {
    let (example_id, expected) = match diagnostic_case {
        CommandListFailureDiagnosticExample::Unique => (
            "guide-command-list-failure-unique-diagnostic",
            "netsuke command-list failure: action HASH, entry 2 (target \"check-fmt\")\n",
        ),
        CommandListFailureDiagnosticExample::Ambiguous => (
            "guide-command-list-failure-ambiguous-diagnostic",
            "netsuke command-list failure: action HASH, entry 2 (targets \"check-fmt\", \"lint\")\n",
        ),
    };
    let documented = documented_example(example_id)?;
    ensure!(
        documented.language == "text",
        "{example_id} should use a text fence"
    );
    ensure!(
        documented.body == expected,
        "{example_id} should match the diagnostic output exactly"
    );
    Ok(())
}

#[rstest]
#[case("readme-first-build")]
#[case("guide-first-build")]
fn documented_first_run_flow_builds(#[case] flow: &str) -> Result<()> {
    let commands_id = format!("{flow}-commands");
    let commands = documented_example(&commands_id)?;
    ensure!(
        commands.body == "netsuke\ncat hello.txt\n",
        "{commands_id} should describe the tested first-run flow"
    );
    let workspace = manifest_workspace(&format!("{flow}-manifest"))?;
    let run = run_with_fake_ninja(workspace.path(), &[])?;

    assert_success(&run, &commands_id)?;
    ensure!(
        normalize_fluent_isolates(&run.stderr).contains("Build complete."),
        "{commands_id} should finish the documented build"
    );
    Ok(())
}

#[rstest]
#[case(camino::Utf8Path::new("examples/basic_c.yml"))]
#[case(camino::Utf8Path::new("examples/photo_edit.yml"))]
#[case(camino::Utf8Path::new("examples/visual_design.yml"))]
#[case(camino::Utf8Path::new("examples/website.yml"))]
#[case(camino::Utf8Path::new("examples/writing.yml"))]
#[case(camino::Utf8Path::new("examples/hello-world/Netsukefile"))]
fn linked_repository_example_generates_ninja(#[case] path: &camino::Utf8Path) -> Result<()> {
    let run = run_netsuke_in(
        Path::new("."),
        &["--progress", "never", "--file", path.as_str(), "generate"],
    )?;
    assert_generates_valid_ninja(&run, path)
}
