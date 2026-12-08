//! Real-Ninja regression tests for action identifier validation.
//!
//! The identifier rejection itself is pinned without Ninja in
//! `src/ninja_gen/tests/action_id.rs`. These scenarios cover the facts that
//! need the real parser: an injected identifier previously became executable
//! Ninja statements, punctuation permitted by Ninja's identifier grammar still
//! runs a recipe, an executable action keyed `phony` previously collided with
//! Ninja's built-in rule, and a dependency-only `phony` aggregate still builds
//! a named prerequisite through that built-in rule.
//!
//! The module is Unix-only because the scenarios use the `touch` recipe and
//! the Unix integration workspace fixture. Windows coverage for the rejection
//! boundary comes from the Ninja-independent tests.

#![cfg(unix)]

use anyhow::{Context, Result, bail, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use netsuke::ast::{Recipe, StringOrList};
use netsuke::ir::{Action, BuildEdge, BuildGraph};
use netsuke::ninja_gen::{NinjaGenError, generate};
use std::process::{Command, ExitStatus, Output};
use tempfile::TempDir;
use test_support::ninja::{NinjaWorkspaceError, ninja_integration_workspace};
use test_support::ninja_gen::ninja_integration_setup;

/// Ninja rule identifier exercised by one scenario.
#[derive(Clone, Copy)]
struct ActionId<'a>(&'a str);

/// Recipe command embedded in one scenario.
#[derive(Clone, Copy)]
struct RecipeCommand<'a>(&'a str);

/// Complete generated manifest written into a scenario workspace.
#[derive(Clone, Copy)]
struct GeneratedManifest<'a>(&'a str);

/// Target requested from Ninja by one scenario.
#[derive(Clone, Copy)]
struct NinjaTarget<'a>(&'a str);

/// Build one action with the supplied command recipe.
fn command_action(command: StringOrList) -> Action {
    Action {
        recipe: Recipe::Command {
            command,
            isolation: netsuke::ast::CommandIsolation::Shared,
        },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    }
}

/// Build a one-edge graph whose action key and edge reference share `action_id`.
fn action_id_graph(action_id: ActionId<'_>, command: RecipeCommand<'_>) -> Result<BuildGraph> {
    let mut graph = BuildGraph::default();
    graph.actions.insert(
        action_id.0.into(),
        command_action(StringOrList::String(command.0.into())),
    );
    graph.insert_edge(BuildEdge {
        action_id: action_id.0.into(),
        inputs: Vec::new(),
        implicit_deps: Vec::new(),
        dependency_order: netsuke::ir::DependencyOrder::Parallel,
        explicit_outputs: vec![Utf8PathBuf::from("out")],
        implicit_outputs: Vec::new(),
        order_only_deps: Vec::new(),
        progress_label: None,
        phony: false,
        always: false,
        output_visibility: netsuke::ir::EdgeOutputVisibility::default(),
    })?;
    graph.default_targets.push(Utf8PathBuf::from("out"));
    Ok(graph)
}

/// Build a dependency-only `phony` aggregate over a named executable action.
///
/// The `phony` edge depends on `out`, which a separately named
/// `phony-helper` action produces, so a real Ninja run proves the built-in
/// rule still aggregates a prerequisite.
fn dependency_only_phony_aggregate() -> Result<BuildGraph> {
    let mut graph = action_id_graph(ActionId("phony-helper"), RecipeCommand("touch out"))?;
    graph
        .actions
        .insert("phony".into(), command_action(StringOrList::Empty));
    graph.insert_edge(BuildEdge {
        action_id: "phony".into(),
        inputs: vec![Utf8PathBuf::from("out")],
        implicit_deps: Vec::new(),
        dependency_order: netsuke::ir::DependencyOrder::Parallel,
        explicit_outputs: vec![Utf8PathBuf::from("all")],
        implicit_outputs: Vec::new(),
        order_only_deps: Vec::new(),
        progress_label: None,
        phony: false,
        always: false,
        output_visibility: netsuke::ir::EdgeOutputVisibility::default(),
    })?;
    graph.default_targets.clear();
    graph.default_targets.push(Utf8PathBuf::from("all"));
    Ok(graph)
}

/// Open a Ninja workspace under the optional-Ninja probe policy.
///
/// The shared setup helper converts every failure to `None`, so a
/// workspace-creation fault would silently skip a regression. This propagates
/// workspace-creation failures while treating a failed probe as the optional
/// binary being unavailable. `NETSUKE_REQUIRE_NINJA=1` turns a failed probe
/// into a panic before this point, so required-Ninja CI cannot skip.
fn optional_ninja_workspace() -> Result<Option<TempDir>> {
    match ninja_integration_workspace() {
        Ok(dir) => Ok(Some(dir)),
        Err(NinjaWorkspaceError::Workspace(error)) => Err(error.into()),
        Err(_) => Ok(None),
    }
}

/// Open an integration workspace as a UTF-8 path and directory handle.
fn open_ninja_workspace(dir: &TempDir) -> Result<(Utf8PathBuf, Dir)> {
    let dir_path = Utf8PathBuf::from_path_buf(dir.path().to_path_buf())
        .map_err(|path| anyhow::anyhow!("temp dir path {path:?} is not UTF-8"))?;
    let handle = Dir::open_ambient_dir(&dir_path, ambient_authority())
        .with_context(|| format!("open ambient dir for temp workspace at {dir_path}"))?;
    Ok((dir_path, handle))
}

/// Invoke Ninja for `target` in `dir_path`, capturing its output.
fn invoke_ninja(dir_path: &Utf8Path, target: NinjaTarget<'_>) -> Result<Output> {
    Command::new("ninja")
        .arg(target.0)
        .current_dir(dir_path.as_std_path())
        .output()
        .context("invoke ninja")
}

/// Invoke Ninja in dry-run mode for `target`, capturing its output.
fn invoke_ninja_dry_run(dir_path: &Utf8Path, target: NinjaTarget<'_>) -> Result<Output> {
    Command::new("ninja")
        .arg("-n")
        .arg(target.0)
        .current_dir(dir_path.as_std_path())
        .output()
        .context("invoke ninja in dry-run mode")
}

/// Write `manifest` into the workspace and run Ninja for `target`.
fn run_generated_ninja(
    dir_path: &Utf8Path,
    handle: &Dir,
    manifest: GeneratedManifest<'_>,
    target: NinjaTarget<'_>,
) -> Result<ExitStatus> {
    handle
        .write("build.ninja", manifest.0.as_bytes())
        .context("write ninja build file")?;
    invoke_ninja(dir_path, target).map(|output| output.status)
}

/// Verify an identifier carrying Ninja statements is rejected, never executed.
///
/// The old behaviour emitted the caller's text as a rule name, so the injected
/// `evil` rule and `injected_marker` build statement became part of the plan.
/// If generation ever succeeds again, this test drives Ninja at the injected
/// target and reports whether execution escaped the supplied recipe.
#[test]
fn action_identifier_injection_is_rejected() -> Result<()> {
    let Some(dir) = ninja_integration_setup() else {
        return Ok(());
    };
    let (dir_path, handle) = open_ninja_workspace(&dir)?;
    let injected_id =
        "a\nrule evil\n  command = touch injected_marker\nbuild injected_marker: evil\n#";
    let graph = action_id_graph(ActionId(injected_id), RecipeCommand("touch benign_marker"))?;

    let ninja = match generate(&graph) {
        Err(NinjaGenError::InvalidActionId { .. }) => return Ok(()),
        Err(other) => bail!("expected InvalidActionId, got {other:?}"),
        Ok(ninja) => ninja,
    };

    let status = run_generated_ninja(
        &dir_path,
        &handle,
        GeneratedManifest(&ninja),
        NinjaTarget("injected_marker"),
    )?;
    let injected_marker_exists = handle
        .try_exists("injected_marker")
        .context("check the injected marker")?;
    bail!(
        "generation accepted an identifier containing Ninja statements; \
         ninja exited with {status} and injected_marker exists: {injected_marker_exists}"
    );
}

/// Verify an executable `phony` key is rejected before Ninja parses the plan.
///
/// Ninja's `State::State()` registers its built-in `phony` rule, so a generated
/// `rule phony` is a duplicate declaration. If generation ever accepts the key
/// again, this test writes the manifest and shows the real parser rejecting it
/// instead of silently passing.
#[test]
fn executable_phony_action_is_rejected_before_ninja() -> Result<()> {
    let Some(dir) = optional_ninja_workspace()? else {
        return Ok(());
    };
    let (dir_path, handle) = open_ninja_workspace(&dir)?;
    let graph = action_id_graph(ActionId("phony"), RecipeCommand("touch phony_marker"))?;

    let error = match generate(&graph) {
        Err(error) => error,
        Ok(ninja) => {
            handle
                .write("build.ninja", ninja.as_bytes())
                .context("write colliding ninja build file")?;
            let output = invoke_ninja_dry_run(&dir_path, NinjaTarget("out"))?;
            let stderr = String::from_utf8_lossy(&output.stderr);
            ensure!(
                !output.status.success() && stderr.contains("duplicate rule 'phony'"),
                "generation accepted the 'phony' key, but Ninja did not report the expected \
                 duplicate rule; Ninja exited with {} and reported: {stderr:?}",
                output.status
            );
            bail!(
                "generation accepted executable action key 'phony'; the generated plan is \
                 rejected by Ninja"
            )
        }
    };

    ensure!(
        matches!(&error, NinjaGenError::InvalidActionId { id, .. } if id == "phony"),
        "expected InvalidActionId for the phony action key, got {error:?}"
    );
    Ok(())
}

/// Verify a dependency-only `phony` aggregate builds a named prerequisite.
#[test]
fn dependency_only_phony_aggregate_builds_named_prerequisite() -> Result<()> {
    let Some(dir) = optional_ninja_workspace()? else {
        return Ok(());
    };
    let (dir_path, handle) = open_ninja_workspace(&dir)?;
    let graph = dependency_only_phony_aggregate()?;

    let ninja = generate(&graph)?;
    ensure!(
        !ninja.lines().any(|line| line == "rule phony"),
        "the aggregate must use the built-in phony rule:\n{ninja}"
    );

    let status = run_generated_ninja(
        &dir_path,
        &handle,
        GeneratedManifest(&ninja),
        NinjaTarget("all"),
    )?;
    ensure!(status.success(), "ninja should build the aggregate target");
    let prerequisite_exists = handle
        .try_exists("out")
        .context("check the named prerequisite output")?;
    ensure!(
        prerequisite_exists,
        "ninja should build `out` through the separately named phony-helper action"
    );
    Ok(())
}

/// Verify punctuation Ninja permits in identifiers survives a real build.
#[test]
fn punctuation_action_identifier_executes_under_ninja() -> Result<()> {
    let Some(dir) = ninja_integration_setup() else {
        return Ok(());
    };
    let (dir_path, handle) = open_ninja_workspace(&dir)?;
    let graph = action_id_graph(
        ActionId("build.v1_x-y"),
        RecipeCommand("touch identifier-marker"),
    )?;

    let ninja = generate(&graph)?;
    let status = run_generated_ninja(
        &dir_path,
        &handle,
        GeneratedManifest(&ninja),
        NinjaTarget("out"),
    )?;
    ensure!(status.success(), "ninja invocation should succeed");
    let marker_exists = handle
        .try_exists("identifier-marker")
        .context("check the identifier marker")?;
    ensure!(
        marker_exists,
        "punctuated identifier rule should execute its recipe"
    );
    Ok(())
}
