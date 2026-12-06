//! Real-Ninja coverage for a recipe that names its own hidden output.
//!
//! An opted-in action receives the hidden `.netsuke/phony` path in
//! `NETSUKE_PHONY_OUT`, so its recipe can write a depfile whose primary target
//! is the path Ninja compares against. The hidden statement also carries a
//! `deps` binding — the action's own, or the `deps = gcc` the generator adds
//! when the action binds none — so Ninja records the depfile's inputs in its
//! dependency log against the hidden output. Ninja cannot use inputs it records
//! during the build that records them, so the discovery shows up on the second
//! invocation: the producer named by the depfile runs before the recipe.
//!
//! Both writers are covered. The ordinary scenarios generate one build file;
//! the bundle scenario stages dyndep sidecars and reaches the same edge through
//! a serial gate chain.

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use netsuke::ast::{CommandIsolation, Recipe, StringOrList};
use netsuke::ir::{Action, BuildEdge, BuildGraph, DependencyOrder, EdgeOutputVisibility};
use netsuke::ninja_gen::{RecipeShell, generate_bundle, generate_with_shell};
use rstest::rstest;
use std::process::Command;
use tempfile::TempDir;
use test_support::ninja::resolve_ninja_program;

use super::{
    DEPFILE, DEPFILE_COPY, GENERATED, RECIPE_PATH, RESULT, RUNS_LOG, run_log, run_ninja,
    temp_workspace, write_workspace,
};

/// The literal the consumer's recipe writes as the depfile's primary target.
const NAMED_OUTPUT_REFERENCE: &str = "$NETSUKE_PHONY_OUT";

/// Build one action that records nothing and runs when selected.
fn quiet_action(command: &str) -> Action {
    Action {
        recipe: Recipe::Command {
            command: StringOrList::String(command.to_owned()),
            isolation: CommandIsolation::Shared,
        },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    }
}

/// Build the always-dirty producer that only a loaded depfile can reach.
fn producer_action() -> Action {
    quiet_action(&format!(
        "printf 'produce\\n' >> {RUNS_LOG} && printf 'header\\n' > {GENERATED}"
    ))
}

/// Build the opted-in consumer that writes a depfile naming the hidden output.
fn consumer_action(deps: Option<&str>) -> Action {
    Action {
        recipe: Recipe::Command {
            command: StringOrList::String(format!(
                "printf 'consume\\n' >> {RUNS_LOG} && printf '%s: {GENERATED}\\n' \"{NAMED_OUTPUT_REFERENCE}\" > {DEPFILE} && cp {DEPFILE} {DEPFILE_COPY}"
            )),
            isolation: CommandIsolation::Shared,
        },
        description: None,
        depfile: Some(DEPFILE.to_owned()),
        deps_format: deps.map(str::to_owned),
        pool: None,
        restat: false,
        names_hidden_output: true,
    }
}

/// One edge the fixture inserts.
#[derive(Clone, Copy)]
struct EdgeSpec<'a> {
    /// Action the edge runs.
    action_id: &'a str,
    /// The edge's single explicit output.
    output: &'a str,
    /// Whether the edge is an executable `phony` edge.
    phony: bool,
    /// Whether the recipe must run on every invocation.
    always: bool,
    /// Serial dependency list, which may be empty.
    serial_deps: &'a [&'a str],
}

/// Insert one edge, with an explicit serial dependency list when asked.
fn insert(graph: &mut BuildGraph, spec: EdgeSpec<'_>) {
    graph
        .insert_edge(BuildEdge {
            action_id: spec.action_id.to_owned(),
            inputs: Vec::new(),
            implicit_deps: spec.serial_deps.iter().map(Utf8PathBuf::from).collect(),
            dependency_order: DependencyOrder::Serial,
            explicit_outputs: vec![Utf8PathBuf::from(spec.output)],
            implicit_outputs: Vec::new(),
            order_only_deps: Vec::new(),
            progress_label: None,
            phony: spec.phony,
            always: spec.always,
            output_visibility: EdgeOutputVisibility::default(),
        })
        .expect("fixture outputs are unique");
}

/// Build the producer plus the opted-in consumer.
///
/// `serial_deps` are rendered as a serial dependency list, which forces the
/// bundle writer to stage dyndep gates; an empty list keeps a plain graph.
fn named_output_graph(deps_format: Option<&str>, serial_deps: &[&str]) -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("produce".to_owned(), producer_action());
    graph
        .actions
        .insert("consume".to_owned(), consumer_action(deps_format));
    for dependency in serial_deps {
        graph
            .actions
            .insert((*dependency).to_owned(), quiet_action("true"));
        insert(
            &mut graph,
            EdgeSpec {
                action_id: dependency,
                output: dependency,
                phony: true,
                always: false,
                serial_deps: &[],
            },
        );
    }
    insert(
        &mut graph,
        EdgeSpec {
            action_id: "produce",
            output: GENERATED,
            phony: false,
            always: true,
            serial_deps: &[],
        },
    );
    insert(
        &mut graph,
        EdgeSpec {
            action_id: "consume",
            output: RESULT,
            phony: true,
            always: false,
            serial_deps,
        },
    );
    graph.default_targets.push(Utf8PathBuf::from(RESULT));
    graph
}

/// Return the hidden output of the statement that runs `action_id`.
///
/// A staged serial bundle lowers each dependency to its own hidden statement,
/// so the rule name identifies the one under test.
fn hidden_output_for(ninja: &str, action_id: &str) -> Result<Utf8PathBuf> {
    let marker = format!(": {action_id} ");
    let statement = ninja
        .lines()
        .find(|line| line.starts_with("build .netsuke/phony/edge-") && line.contains(&marker))
        .with_context(|| format!("the text must run {action_id} against a hidden output"))?;
    statement
        .strip_prefix("build ")
        .and_then(|rest| rest.split_once(marker.as_str()))
        .map(|(outputs, _)| Utf8PathBuf::from(outputs))
        .context("the hidden statement must separate outputs from its rule")
}

/// Run one Ninja tool subcommand in the workspace and return its output.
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

/// Assert the recipe named the hidden output and Ninja recorded its input.
///
/// A `deps` statement makes Ninja delete the depfile once it has recorded the
/// inputs, so the recipe leaves a copy for the target assertion and the
/// dependency log carries the recording evidence. Both routes — the action's
/// own `deps` binding and the generator's translation — must record.
fn ensure_discovery_names_hidden(
    root: &Dir,
    path: &Utf8Path,
    ninja: &str,
    _deps_format: Option<&str>,
) -> Result<Utf8PathBuf> {
    let hidden = hidden_output_for(ninja, "consume")?;
    let preserved = root
        .read_to_string(DEPFILE_COPY)
        .context("read the copy of the recipe-written depfile")?;
    let expected = format!("{hidden}: {GENERATED}");
    ensure!(
        preserved.lines().next() == Some(expected.as_str()),
        "the recipe must name the hidden output as the primary target: expected {expected:?}, got {preserved:?}",
    );
    let recorded = run_ninja_tool(path, "deps")?;
    ensure!(
        recorded.contains(hidden.as_str()) && recorded.contains(GENERATED),
        "the dependency log must record {GENERATED} against {hidden}: {recorded}",
    );
    Ok(hidden)
}

/// Assert the hidden output was never created and the public name is intact.
fn ensure_nothing_was_materialized(root: &Dir, hidden: &Utf8Path) -> Result<()> {
    ensure!(
        !root.try_exists(hidden).context("check the hidden output")?,
        "the hidden output must stay unmaterialized: {hidden}",
    );
    let public = root
        .read_to_string(RESULT)
        .context("read the pre-existing public file")?;
    ensure!(
        public == "user-owned\n",
        "a pre-existing file at the public name must stay untouched: {public:?}",
    );
    Ok(())
}

/// Run the ordinary writer's scenarios: write, then load on the next build.
fn run_ordinary(directory: &TempDir, deps_format: Option<&str>) -> Result<()> {
    let ninja = generate_with_shell(&named_output_graph(deps_format, &[]), RecipeShell::Posix)
        .context("generate the named-output graph")?;
    let (root, path) = write_workspace(directory, &ninja)?;
    root.write(RESULT, "user-owned\n")
        .context("write a file at the public name")?;

    let first = run_ninja(&path)?;
    ensure!(
        first.status.success(),
        "the first build must succeed: {}{}",
        String::from_utf8_lossy(&first.stdout),
        String::from_utf8_lossy(&first.stderr),
    );
    ensure!(
        run_log(&root)? == ["consume"],
        "the first build cannot use a depfile it is about to write: {:?}",
        run_log(&root)?,
    );
    let hidden = ensure_discovery_names_hidden(&root, &path, &ninja, deps_format)?;

    let second = run_ninja(&path)?;
    ensure!(
        second.status.success(),
        "the second build must succeed: {}{}",
        String::from_utf8_lossy(&second.stdout),
        String::from_utf8_lossy(&second.stderr),
    );
    ensure!(
        run_log(&root)? == ["consume", "produce", "consume"],
        "the loaded depfile must order the producer before the recipe: {:?}",
        run_log(&root)?,
    );
    ensure_nothing_was_materialized(&root, hidden.as_path())
}

/// Without `deps`, a recipe-named depfile orders the producer next time.
#[rstest]
fn a_named_depfile_orders_the_producer_on_the_second_build(
    temp_workspace: Result<Option<TempDir>>,
) -> Result<()> {
    let Some(directory) = temp_workspace? else {
        return Ok(());
    };
    run_ordinary(&directory, None)
}

/// With `deps`, the same recipe-named depfile also orders the next build.
#[rstest]
fn a_named_depfile_with_deps_orders_the_producer_on_the_second_build(
    temp_workspace: Result<Option<TempDir>>,
) -> Result<()> {
    let Some(directory) = temp_workspace? else {
        return Ok(());
    };
    run_ordinary(&directory, Some("gcc"))
}

/// Stage a generated bundle, sidecars included, beneath `directory`.
fn stage_bundle(directory: &TempDir, graph: &BuildGraph) -> Result<(Dir, Utf8PathBuf)> {
    let bundle = generate_bundle(graph).context("generate the named-output bundle")?;
    let path = Utf8Path::from_path(directory.path())
        .context("the temporary workspace path must be UTF-8")?;
    let root =
        Dir::open_ambient_dir(path, ambient_authority()).context("open the Ninja workspace")?;
    for sidecar in bundle.dyndep_files() {
        if let Some(parent) = sidecar.relative_path().parent() {
            root.create_dir_all(parent)
                .with_context(|| format!("create sidecar directory {parent}"))?;
        }
        root.write(sidecar.relative_path(), sidecar.content())
            .with_context(|| format!("write sidecar {}", sidecar.relative_path()))?;
    }
    root.write("build.ninja", bundle.build_file())
        .context("write the generated Ninja file")?;
    Ok((root, Utf8PathBuf::from(path)))
}

/// A serial bundle reaches the same discovery through its staged gates.
#[rstest]
fn a_serial_bundle_orders_the_named_producer_on_the_second_build(
    temp_workspace: Result<Option<TempDir>>,
) -> Result<()> {
    let Some(directory) = temp_workspace? else {
        return Ok(());
    };
    let graph = named_output_graph(None, &["gate-a", "gate-b"]);
    let ninja = generate_bundle(&graph)
        .context("generate the named-output bundle")?
        .build_file()
        .to_owned();
    let (root, path) = stage_bundle(&directory, &graph)?;
    root.write(RESULT, "user-owned\n")
        .context("write a file at the public name")?;

    for invocation in 1..=2 {
        let output = run_ninja(&path)?;
        ensure!(
            output.status.success(),
            "bundle build {invocation} must succeed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
    }
    ensure!(
        run_log(&root)? == ["consume", "produce", "consume"],
        "the serial bundle must order the producer on the second build: {:?}",
        run_log(&root)?,
    );
    let hidden = ensure_discovery_names_hidden(&root, &path, &ninja, None)?;
    ensure_nothing_was_materialized(&root, hidden.as_path())
}
