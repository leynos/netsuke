//! Real-Ninja coverage for a depfile the consumer's own recipe writes.
//!
//! A `phony` edge's recipe runs against a hidden output, but the recipe can
//! only name its declared output: `{{ outs }}` is lowered from the declared
//! names, and `$out` is a literal shell variable. A depfile written against
//! that public name therefore never matches the hidden output Makefile-style
//! loading compares against. Lowering translates an unbound depfile into a
//! statement-level `deps = gcc`, and a rule that binds `deps` itself keeps that
//! binding; either way Ninja records the depfile's inputs in its dependency log
//! under the hidden output, so the discovered producer is ordered on a later
//! build. These cases pin both routes.

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use netsuke::ir::{BuildEdge, BuildGraph, DependencyOrder, EdgeOutputVisibility};
use netsuke::ninja_gen::{RecipeShell, generate_with_shell};
use rstest::rstest;
use std::process::Command;
use test_support::ninja::resolve_ninja_program;

use super::{
    DEPFILE, GENERATED, RECIPE_PATH, RESULT, RUNS_LOG, action, hidden_output, insert_edge, run_log,
    run_ninja, temp_workspace, write_workspace,
};

/// Build an always-dirty producer and a consumer whose recipe writes a depfile.
///
/// The consumer names [`RESULT`] as the depfile's target, which can never equal
/// the hidden output. Nothing pre-loads the entry, so only Ninja's own
/// dependency log can carry the discovered input to a later build. The producer
/// is not a declared dependency and re-runs on every invocation, so a later
/// build can order it before the consumer only through that recorded entry.
fn recipe_depfile_graph(deps: bool) -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph.actions.insert(
        "produce".to_owned(),
        action(
            &format!("printf 'produce\\n' >> {RUNS_LOG} && printf 'header\\n' > {GENERATED}"),
            None,
            None,
        ),
    );
    graph.actions.insert(
        "consume".to_owned(),
        action(
            &format!("printf 'consume\\n' >> {RUNS_LOG} && printf 'out\\n' > {RESULT} && printf '{RESULT}: {GENERATED}\\n' > {DEPFILE}"),
            Some(DEPFILE),
            deps.then_some("gcc"),
        ),
    );
    graph
        .insert_edge(BuildEdge {
            action_id: "produce".to_owned(),
            inputs: Vec::new(),
            implicit_deps: Vec::new(),
            dependency_order: DependencyOrder::Parallel,
            explicit_outputs: vec![Utf8PathBuf::from(GENERATED)],
            implicit_outputs: Vec::new(),
            order_only_deps: Vec::new(),
            progress_label: None,
            phony: false,
            always: true,
            output_visibility: EdgeOutputVisibility::default(),
        })
        .expect("fixture outputs are unique");
    insert_edge(&mut graph, "consume", RESULT, true);
    graph.default_targets.push(Utf8PathBuf::from(RESULT));
    graph
}

/// Run one Ninja tool subcommand over the workspace and return its output.
fn run_ninja_tool(directory: &Utf8Path, tool: &str) -> Result<String> {
    let ninja =
        resolve_ninja_program().context("ninja must be on PATH for the depfile runtime tests")?;
    let output = Command::new(ninja)
        .args(["-f", "build.ninja", "-t", tool])
        .current_dir(directory.as_std_path())
        .env_clear()
        .env("PATH", RECIPE_PATH)
        .output()
        .with_context(|| format!("run ninja -t {tool} in {directory}"))?;
    ensure!(
        output.status.success(),
        "ninja -t {tool} must succeed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Build twice and require the recorded input to order the producer.
///
/// Both routes must record the depfile's inputs under the hidden output and
/// then schedule the always-dirty producer before the recipe on the next build.
fn assert_recorded_depfile_orders_the_producer(deps: bool) -> Result<()> {
    let Some(directory) = temp_workspace()? else {
        return Ok(());
    };
    let ninja = generate_with_shell(&recipe_depfile_graph(deps), RecipeShell::Posix)
        .context("generate the recipe-depfile graph")?;
    let hidden = hidden_output(&ninja)?;
    let (root, path) = write_workspace(&directory, &ninja)?;

    let first = run_ninja(&path)?;
    ensure!(
        first.status.success(),
        "the first build must succeed: {}{}",
        String::from_utf8_lossy(&first.stdout),
        String::from_utf8_lossy(&first.stderr),
    );
    let recorded = run_ninja_tool(&path, "deps")?;
    ensure!(
        recorded.contains(hidden.as_str()) && recorded.contains(GENERATED),
        "the dependency log must record the input against the hidden output: {recorded}",
    );

    let second = run_ninja(&path)?;
    ensure!(
        second.status.success(),
        "the second build must succeed: {}{}",
        String::from_utf8_lossy(&second.stdout),
        String::from_utf8_lossy(&second.stderr),
    );
    let log = run_log(&root)?;
    ensure!(
        log.ends_with(&["produce".to_owned(), "consume".to_owned()]),
        "the recorded input must order the producer before the recipe: {log:?}",
    );
    Ok(())
}

/// A recipe-written depfile with an explicit `deps` must order the producer.
#[rstest]
fn a_recipe_written_depfile_with_deps_orders_the_producer() -> Result<()> {
    assert_recorded_depfile_orders_the_producer(true)
}

/// A recipe-written depfile without `deps` is translated and orders the producer.
///
/// Lowering adds a statement-level `deps = gcc` to the hidden statement, so the
/// depfile the recipe writes against its public name is recorded under the
/// hidden output rather than refused by Makefile-style loading.
#[rstest]
fn a_recipe_written_depfile_without_deps_is_translated_and_orders_the_producer() -> Result<()> {
    assert_recorded_depfile_orders_the_producer(false)
}
