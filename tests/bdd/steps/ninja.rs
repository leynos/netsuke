//! Step definitions for Ninja file generation scenarios.

use crate::bdd::fixtures::{RefCellOptionExt, TestWorld};
use crate::bdd::helpers::assertions::assert_optional_contains;
use crate::bdd::types::{ContentName, NinjaFragment, TokenList};
use anyhow::{Context, Result, anyhow, ensure};
use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs_utf8::Dir};
use mockable::{DefaultEnv, Env};
use netsuke::ast::{CommandIsolation, Recipe, StringOrList};
use netsuke::ir::{Action, BuildEdge, BuildGraph, DependencyOrder};
use netsuke::ninja_gen::{self, RecipeShell};
use rstest_bdd_macros::{given, then, when};
use std::process::Command;
use test_support::ninja::ninja_integration_workspace;

const SENTINEL: &str = "NETSUKE_TEST_SENTINEL";

// ---------------------------------------------------------------------------
// Given steps
// ---------------------------------------------------------------------------

/// Set up a dependency-only graph whose edge requests console scheduling.
///
/// # Errors
///
/// Returns an error when the graph edge cannot be inserted.
#[given("a dependency-only action graph with console scheduling")]
fn dependency_only_console_graph(world: &TestWorld) -> Result<()> {
    let mut graph = BuildGraph::default();
    graph.actions.insert(
        "aggregate".into(),
        Action {
            recipe: Recipe::Command {
                command: StringOrList::Empty,
                isolation: CommandIsolation::Shared,
            },
            description: None,
            depfile: None,
            deps_format: None,
            pool: None,
            restat: false,
            names_hidden_output: false,
        },
    );
    graph
        .insert_edge(BuildEdge {
            action_id: "aggregate".into(),
            inputs: Vec::new(),
            implicit_deps: vec!["lint".into(), "test".into()],
            dependency_order: DependencyOrder::Parallel,
            explicit_outputs: vec!["all".into()],
            implicit_outputs: Vec::new(),
            order_only_deps: Vec::new(),
            progress_label: None,
            phony: true,
            always: false,
            output_visibility: netsuke::ir::EdgeOutputVisibility::Immediate,
        })
        .context("insert dependency-only console edge")?;
    world.build_graph.set_value(graph);
    Ok(())
}

// ---------------------------------------------------------------------------
// Typed helper functions
// ---------------------------------------------------------------------------

/// Get the ninja content from the world, returning a Result.
fn get_ninja_content(world: &TestWorld) -> Result<String> {
    world
        .ninja_content
        .get()
        .context("ninja content should be available")
}

/// Extract command line at the given 1-based index from ninja content.
fn extract_command_line(ninja: &str, index: usize) -> Result<String> {
    ensure!(index > 0, "command index must be >= 1");
    let commands: Vec<&str> = ninja
        .lines()
        .filter(|l| l.trim_start().starts_with("command ="))
        .collect();
    let idx = index - 1;
    let line = commands
        .get(idx)
        .with_context(|| format!("command index {index} out of range"))?;
    Ok(line
        .trim_start()
        .trim_start_matches("command = ")
        .to_owned())
}

/// Parse command line into tokens using shlex.
fn parse_command_tokens(command: &str) -> Result<Vec<String>> {
    shlex::split(command).ok_or_else(|| anyhow!("failed to split command '{command}'"))
}

/// Compare parsed tokens against expected token list.
fn compare_tokens(actual: &[String], expected: &TokenList) -> Result<()> {
    let expected_vec = expected.to_vec();
    ensure!(
        actual == expected_vec,
        "expected tokens {expected_vec:?}, got {actual:?}"
    );
    Ok(())
}

/// Assert that optional content contains an expected fragment.
fn assert_content_contains(
    content: Option<String>,
    fragment: &NinjaFragment,
    name: ContentName,
) -> Result<()> {
    assert_optional_contains(content, fragment.as_str(), name.as_str())
}

/// Assert that error message mentions the removed action id.
fn assert_error_mentions_action_id(world: &TestWorld) -> Result<()> {
    let err = world
        .ninja_error
        .get()
        .context("ninja error should be available")?;
    let id = world
        .removed_action_id
        .get()
        .context("removed action id should be available")?;
    ensure!(
        err.contains(&id),
        "ninja error '{err}' does not mention removed action id '{id}'"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// When steps
// ---------------------------------------------------------------------------

#[when("the ninja file is generated")]
fn generate_ninja(world: &TestWorld) -> Result<()> {
    let result = world
        .build_graph
        .with_ref(|graph| ninja_gen::generate_with_shell(graph, RecipeShell::Posix));
    match result.context("build graph should be available")? {
        Ok(n) => {
            world.ninja_content.set(n);
            world.ninja_error.clear();
        }
        Err(e) => {
            world.ninja_content.clear();
            world.ninja_error.set(e.to_string());
        }
    }
    Ok(())
}

/// Execute a generated target with a child-only shell sentinel environment.
#[when("the generated Ninja target {target:string} is run with sentinel {value:string}")]
fn run_generated_ninja_target(world: &TestWorld, target: &str, value: &str) -> Result<()> {
    let ninja = get_ninja_content(world)?;
    let process_env = DefaultEnv;
    let host_path = process_env
        .os_string("PATH")
        .context("host PATH is required to run Ninja")?;
    let workspace = ninja_integration_workspace().context("Ninja is required for BDD execution")?;
    let path = Utf8PathBuf::from_path_buf(workspace.path().to_path_buf())
        .map_err(|non_utf8| anyhow!("non-UTF-8 temporary path: {}", non_utf8.display()))?;
    let directory = Dir::open_ambient_dir(&path, ambient_authority())
        .with_context(|| format!("open Ninja workspace {path}"))?;
    directory
        .write("build.ninja", ninja)
        .context("write generated Ninja file")?;

    let output = Command::new("ninja")
        .args(["-f", "build.ninja", target])
        .current_dir(path.as_std_path())
        .env_clear()
        .env("PATH", host_path)
        .env(SENTINEL, value)
        .output()
        .context("run generated Ninja target")?;
    ensure!(
        output.status.success(),
        "Ninja failed to execute generated target: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let target_output = directory
        .read_to_string(target)
        .with_context(|| format!("read generated Ninja target output {target}"))?;
    world.ninja_target_output.set(target_output);
    *world.temp_dir.borrow_mut() = Some(workspace);
    Ok(())
}

// ---------------------------------------------------------------------------
// Then steps
// ---------------------------------------------------------------------------

#[then("the ninja file contains {fragment:string}")]
fn ninja_contains(world: &TestWorld, fragment: &str) -> Result<()> {
    assert_content_contains(
        world.ninja_content.get(),
        &NinjaFragment::new(fragment),
        ContentName::NinjaContent,
    )
}

/// Verify that one named edge has its own console-pool binding.
#[then("the Ninja edge {output:string} has a console pool binding")]
fn ninja_edge_has_console_pool_binding(world: &TestWorld, output: &str) -> Result<()> {
    let ninja = get_ninja_content(world)?;
    let has_console_pool = test_support::ninja_edge::edge_has_console_pool(&ninja, output)?;
    ensure!(
        has_console_pool,
        "Ninja edge {output} has no console pool binding:\n{ninja}"
    );
    Ok(())
}

/// Verify a fragment appears on the statement a named edge actually uses.
///
/// An executable `phony` edge relays to a hidden statement, so a fragment
/// matched against the whole file could belong to a neighbouring edge. This
/// step resolves the alias first and scopes the assertion to one statement.
#[then("the Ninja edge {output:string} has a statement containing {fragment:string}")]
fn ninja_edge_statement_contains(world: &TestWorld, output: &str, fragment: &str) -> Result<()> {
    let ninja = get_ninja_content(world)?;
    let statement = test_support::ninja_edge::edge_build_line(&ninja, output)?;
    ensure!(
        statement.contains(fragment),
        "the statement for Ninja edge {output} does not contain {fragment:?}: {statement}"
    );
    Ok(())
}

#[then("shlex splitting command {index:usize} yields {tokens:string}")]
fn ninja_command_tokens(world: &TestWorld, index: usize, tokens: &str) -> Result<()> {
    let ninja = get_ninja_content(world)?;
    let command = extract_command_line(&ninja, index)?;
    let actual = parse_command_tokens(&command)?;
    compare_tokens(&actual, &TokenList::new(tokens))
}

/// Verify tokenization of the first user-defined command in the Ninja output.
///
/// Uses index 2 because indices 0-1 are Ninja preamble (`ninja_required_version`
/// and builddir declarations). Index 2 is typically the first build rule command.
#[then("shlex splitting the command yields {tokens:string}")]
fn ninja_first_command_tokens(world: &TestWorld, tokens: &str) -> Result<()> {
    ninja_command_tokens(world, 2, tokens)
}

#[then("ninja generation fails with {fragment:string}")]
fn ninja_generation_fails(world: &TestWorld, fragment: &str) -> Result<()> {
    assert_content_contains(
        world.ninja_error.get(),
        &NinjaFragment::new(fragment),
        ContentName::NinjaError,
    )
}

#[then("ninja generation fails mentioning the removed action id")]
fn ninja_generation_fails_with_removed_action_id(world: &TestWorld) -> Result<()> {
    assert_error_mentions_action_id(world)
}

#[then("the generated Ninja output file contains {fragment:string}")]
fn ninja_target_output_contains(world: &TestWorld, fragment: &str) -> Result<()> {
    assert_optional_contains(
        world.ninja_target_output.get(),
        fragment,
        "generated Ninja output file",
    )
}
