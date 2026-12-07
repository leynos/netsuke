//! Two-process `OBL-PROCESS` for a graph that names its hidden output.
//!
//! A manifest cannot opt in to the hidden-output reference, so this arm builds
//! the graph through the public IR instead of through `netsuke generate`. The
//! emission still happens in two child processes, because the guarantee is
//! about processes: `BuildGraph::actions` is reseeded per process, and only a
//! second process can expose a fault that depends on its iteration order.
//!
//! The worker body is a `#[test]` selected by `--exact` from the parent, so its
//! name here must stay equal to [`OPTED_IN_WORKER`].

use super::diagnostics::assert_identical;
use super::{Bundle, open_workspace, read_sidecars};
use anyhow::{Context, Result, anyhow, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use std::io::Write as _;
use std::process::Command;

// ---------------------------------------------------------------------------
// `OBL-PROCESS` for a graph that names its hidden executable output.
//
// A manifest cannot opt in to the hidden-output reference, so this arm builds
// the graph through the public IR instead of through `netsuke generate`. The
// emission still happens in two child processes, because the guarantee is about
// processes: `BuildGraph::actions` is reseeded per process, and only a second
// process can expose a fault that depends on its iteration order.

/// Environment variable naming the directory the worker must emit into.
const OPTED_IN_OUTPUT_ENV: &str = "NETSUKE_TEST_OPTED_IN_OUTPUT";
/// The worker test's name, selected by `--exact`.
///
/// Libtest names an integration test after its module path, not after the test
/// crate, so the module segment is part of the selector. Dropping it makes the
/// child run no tests, exit successfully, and leave no bundle behind.
const OPTED_IN_WORKER: &str = "opted_in::opted_in_bundle_worker";
/// Marker the worker prints once it has staged a bundle.
const STAGED_MARKER: &str = "opted-in bundle staged";

/// Build one graph whose executable `phony` edge names its hidden output.
///
/// The graph also carries a serial edge over two dependencies, so the compared
/// bundle reaches dyndep sidecars as well as the override text.
fn opted_in_graph() -> netsuke::ir::BuildGraph {
    use netsuke::ast::{CommandIsolation, Recipe, StringOrList};
    use netsuke::ir::{Action, BuildEdge, BuildGraph, DependencyOrder, EdgeOutputVisibility};

    fn action(command: &str, names_hidden_output: bool) -> Action {
        Action {
            recipe: Recipe::Command {
                command: StringOrList::String(command.to_owned()),
                isolation: CommandIsolation::Shared,
            },
            description: None,
            depfile: Some("deps.d".to_owned()),
            deps_format: None,
            pool: None,
            restat: false,
            names_hidden_output,
        }
    }

    let mut graph = BuildGraph::default();
    for (id, command, opted_in) in [
        ("produce", "echo produce", false),
        ("gate-a", "echo gate-a", false),
        ("gate-b", "echo gate-b", false),
        ("publish", "echo publish", true),
        ("plain", "echo plain", false),
    ] {
        graph
            .actions
            .insert(id.to_owned(), action(command, opted_in));
    }
    let mut insert = |action_id: &str, output: &str, phony: bool, deps: &[&str]| {
        graph
            .insert_edge(BuildEdge {
                action_id: action_id.to_owned(),
                inputs: Vec::new(),
                implicit_deps: deps.iter().map(Utf8PathBuf::from).collect(),
                dependency_order: DependencyOrder::Serial,
                explicit_outputs: vec![Utf8PathBuf::from(output)],
                implicit_outputs: Vec::new(),
                order_only_deps: Vec::new(),
                progress_label: None,
                phony,
                always: false,
                output_visibility: EdgeOutputVisibility::default(),
            })
            .expect("fixture outputs are unique");
    };
    insert("produce", "generated.h", false, &[]);
    insert("gate-a", "gate-a", true, &[]);
    insert("gate-b", "gate-b", true, &[]);
    insert("publish", "result.txt", true, &["gate-a", "gate-b"]);
    insert("plain", "plain.out", false, &[]);
    graph.default_targets.push(Utf8PathBuf::from("result.txt"));
    graph
}

/// Stage one opted-in bundle into `directory`, sidecars included.
///
/// # Errors
///
/// Returns an error when generation fails or a file cannot be written.
fn stage_opted_in_bundle(directory: &Utf8Path) -> Result<()> {
    let root = Dir::open_ambient_dir(directory, ambient_authority())
        .context("open the opted-in workspace")?;
    let bundle = netsuke::ninja_gen::generate_bundle(&opted_in_graph())
        .map_err(|error| anyhow!("emit the opted-in bundle: {error}"))?;
    for sidecar in bundle.dyndep_files() {
        if let Some(parent) = sidecar.relative_path().parent() {
            root.create_dir_all(parent)
                .with_context(|| format!("create sidecar directory {parent}"))?;
        }
        root.write(sidecar.relative_path(), sidecar.content())
            .with_context(|| format!("write sidecar {}", sidecar.relative_path()))?;
    }
    root.write("build.ninja", bundle.build_file())
        .context("write the opted-in build file")
}

/// Worker body: stage one opted-in bundle for the parent to compare.
#[test]
#[ignore = "invoked as an opted-in determinism worker"]
fn opted_in_bundle_worker() -> Result<()> {
    use mockable::{DefaultEnv, Env as _};

    let Ok(directory) = DefaultEnv.raw(OPTED_IN_OUTPUT_ENV) else {
        return Ok(());
    };
    stage_opted_in_bundle(Utf8Path::new(&directory))?;
    // A marker the parent requires: a selector that matches no test would
    // otherwise exit successfully and look like a staged bundle. It goes to
    // standard error because the lint forbids `println!` outside a CLI.
    writeln!(std::io::stderr().lock(), "{STAGED_MARKER}")
        .context("report that the worker staged a bundle")?;
    Ok(())
}

/// Emit the opted-in graph in one fresh process and read its files back.
///
/// # Errors
///
/// Returns an error when the child cannot be spawned, fails, or leaves no build
/// file behind.
fn emit_opted_in_once() -> Result<Bundle> {
    let directory = tempfile::tempdir().context("create an opted-in workspace")?;
    let output = Utf8PathBuf::from_path_buf(directory.path().to_path_buf())
        .map_err(|path| anyhow!("temporary workspace is not UTF-8: {}", path.display()))?;
    let mut command = Command::new(std::env::current_exe().context("locate test binary")?);
    let status = command
        .args(["--ignored", "--exact", OPTED_IN_WORKER, "--nocapture"])
        .env(OPTED_IN_OUTPUT_ENV, output.as_str())
        .output()
        .context("run the opted-in determinism worker")?;
    ensure!(
        status.status.success(),
        "the opted-in determinism worker failed: {}",
        String::from_utf8_lossy(&status.stderr),
    );
    ensure!(
        String::from_utf8_lossy(&status.stderr).contains(STAGED_MARKER),
        "the worker must stage a bundle; a selector that matches no test exits zero silently: {}",
        String::from_utf8_lossy(&status.stderr),
    );
    let root = open_workspace(&directory)?;
    let build_file = root
        .read_to_string("build.ninja")
        .context("read the opted-in build file")?;
    Ok(Bundle {
        fixture: "opted-in",
        build_file,
        sidecars: read_sidecars(&root)?,
    })
}

/// Return the bindings indented under the hidden statement that runs `publish`.
///
/// # Errors
///
/// Returns an error when no hidden statement runs the fixture's opted-in rule.
fn hidden_statement_bindings(build_file: &str) -> Result<Vec<String>> {
    let mut lines = build_file.lines();
    let found = lines
        .find(|line| line.starts_with("build .netsuke/phony/edge-") && line.contains(": publish "))
        .is_some();
    ensure!(
        found,
        "no hidden statement runs the opted-in rule:\n{build_file}"
    );
    Ok(lines
        .take_while(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Two processes emit one byte-identical bundle for an opted-in graph.
#[test]
fn opted_in_graphs_emit_identical_bytes_in_two_processes() -> Result<()> {
    let first = emit_opted_in_once()?;
    let second = emit_opted_in_once()?;
    assert_identical(&first, &second)?;
    // The host default is PowerShell on Windows, whose encoded payload never
    // shows the prelude as text, so the claim is made against the hidden
    // statement's own bindings: it carries an edge-level `command` at all, and
    // on a POSIX host that command spells the variable.
    let bindings = hidden_statement_bindings(&first.build_file)?;
    ensure!(
        bindings.iter().any(|line| line.starts_with("  command = ")),
        "the hidden statement must carry the edge-level override: {bindings:?}",
    );
    ensure!(
        cfg!(windows)
            || bindings
                .iter()
                .any(|line| line.contains("NETSUKE_PHONY_OUT=")),
        "a POSIX host must emit the hidden-output prelude as literal text: {bindings:?}",
    );
    ensure!(
        !first.sidecars.is_empty(),
        "the opted-in fixture must stage dyndep sidecars",
    );
    Ok(())
}
