//! `OBL-PROCESS`: one manifest, two processes, one bundle.
//!
//! The published determinism guarantee is a statement about *processes*, not
//! about calls: running the built binary twice over one manifest must produce a
//! byte-identical bundle — the build-file text, every dyndep sidecar's relative
//! path, and every sidecar's content. Every other obligation in this plan
//! compares two emissions inside one process, so a fault that varies with a
//! per-process `RandomState` would pass all of them. This test is the one that
//! starts a second process.
//!
//! **What it detects.** `graph.actions` is an `IrHashMap`, whose iteration order
//! is reseeded per process. `write_action_rules` reads it through
//! `ordered_actions`, and the sort there is the only thing that re-establishes
//! determinism. `MUT-ACTIONSORT` (deleting `actions.sort_by_key`) must therefore
//! make the two runs disagree. The two runs write to separate workspaces, so
//! neither can satisfy the other's sidecar reference.
//!
//! **What it cannot see.** A fault whose output is fixed for a fixed manifest is
//! invisible to a two-run comparison, because both processes make the same
//! mistake. `MUT-DEFSORT` is exactly that: the unsorted `default_targets` order
//! is a property of the declaration, not of the process, so both runs emit the
//! same unsorted `default` line and agree. `MUT-DEFSORT` is `OBL-E2E`'s
//! validator; this obligation is not a substitute for the single-run properties
//! or for the snapshots, and they are not a substitute for it.
//!
//! **The precondition.** Deleting the action sort is observable only when the
//! map has an alternative iteration order to reach, which `EP-M0` question 1
//! measured as roughly five keys. The dedicated fixture therefore carries six
//! distinct commands and a serial edge over three dependencies, and
//! `the_process_fixture_reaches_the_required_classes` fails if either property
//! drifts. Satisfying the obligation with the one-to-three-action snapshot
//! fixtures would leave the mutation unobservable and the test passing without
//! having tested anything.
//!
//! The environment perturbation uses `Command::env`, which mutates only the
//! child's environment; nothing here touches this process's own.

#[path = "ninja_determinism_process_tests/diagnostics.rs"]
mod diagnostics;

use anyhow::{Context, Result, anyhow, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use diagnostics::{assert_identical, assert_only_descriptions_differ};
use std::io::ErrorKind;
use std::process::Command;
use tempfile::TempDir;

/// The process fixture's name, for diagnostics.
const PROCESS_FIXTURE_NAME: &str = "ninja_determinism_process.yml";
/// The process fixture: six distinct actions and a serial edge over three deps.
const PROCESS_FIXTURE: &str = include_str!("data/ninja_determinism_process.yml");
/// Fewest distinct actions that make `MUT-ACTIONSORT` observable.
const MIN_DISTINCT_ACTIONS: usize = 5;
/// The fixtures compared across processes, each declaring a different shape.
///
/// The dedicated fixture supplies the action count and the sidecar; the three
/// existing ones supply an implicit default list, a rule-backed command list,
/// and implicit and action-level dependencies. `implicit_deps.yml` names
/// sources that need not exist, which `generate` never reads, so a fixture can
/// be copied into an empty workspace without a file tree around it.
const FIXTURES: &[(&str, &str)] = &[
    (PROCESS_FIXTURE_NAME, PROCESS_FIXTURE),
    (
        "target_defaults.yml",
        include_str!("data/target_defaults.yml"),
    ),
    ("multi_command.yml", include_str!("data/multi_command.yml")),
    ("implicit_deps.yml", include_str!("data/implicit_deps.yml")),
];

/// One emitted bundle: the build file and every dyndep sidecar beside it.
#[derive(Debug)]
struct Bundle {
    /// The fixture manifest that produced this bundle, for diagnostics.
    ///
    /// The label travels with the bundle rather than beside it because every
    /// comparison needs it and none would be meaningful over bundles from two
    /// fixtures: a failure message must name the one fixture both runs share.
    fixture: &'static str,
    /// The text written to `build.ninja`.
    build_file: String,
    /// The staged sidecars, sorted by relative path.
    sidecars: Vec<Sidecar>,
}

/// One dyndep sidecar, identified by its content-addressed path.
#[derive(Debug)]
struct Sidecar {
    /// Path relative to the workspace root.
    path: String,
    /// The sidecar's body.
    content: String,
}

#[test]
fn two_runs_emit_identical_bytes() -> Result<()> {
    for &(fixture, manifest) in FIXTURES {
        let first = emit_once(fixture, manifest, &[])?;
        let second = emit_once(fixture, manifest, &[])?;
        assert_identical(&first, &second)?;
    }
    Ok(())
}

#[test]
fn the_process_fixture_reaches_the_required_classes() -> Result<()> {
    let bundle = emit_once(PROCESS_FIXTURE_NAME, PROCESS_FIXTURE, &[])?;
    let actions = distinct_action_count(&bundle.build_file);
    ensure!(
        actions >= MIN_DISTINCT_ACTIONS,
        "{PROCESS_FIXTURE_NAME} must emit at least {MIN_DISTINCT_ACTIONS} distinct actions so \
         that deleting the action sort has an alternative iteration order to reach; it emitted \
         {actions}, which leaves MUT-ACTIONSORT unobservable"
    );
    ensure!(
        !bundle.sidecars.is_empty(),
        "{PROCESS_FIXTURE_NAME} must stage at least one dyndep sidecar, otherwise the bundle \
         comparison never reaches a sidecar and is a build-file comparison under another name"
    );
    Ok(())
}

#[test]
fn an_unrelated_environment_variable_does_not_change_the_bundle() -> Result<()> {
    let baseline = emit_once(PROCESS_FIXTURE_NAME, PROCESS_FIXTURE, &[])?;
    // `TMPDIR` is where the second process may look for scratch space. It is
    // not a parameter of the guarantee, so it must not reach the emitted
    // bytes. Locale variables are deliberately absent: progress labels are
    // translated, which makes the locale *part of* the environment parameter;
    // [`a_locale_change_reaches_only_the_progress_descriptions`] states what a
    // locale change is and is not allowed to move.
    let scratch = tempfile::tempdir().context("create a scratch directory for the second run")?;
    let scratch_path = Utf8PathBuf::from_path_buf(scratch.path().to_path_buf())
        .map_err(|path| anyhow!("scratch directory is not UTF-8: {}", path.display()))?;
    let perturbed = emit_once(
        PROCESS_FIXTURE_NAME,
        PROCESS_FIXTURE,
        &[("TMPDIR", scratch_path.as_str())],
    )?;

    assert_identical(&baseline, &perturbed)
}

/// A locale change rewrites the progress descriptions and nothing else.
///
/// `G-1` fixes the environment, and the environment includes the locale, so two
/// runs under different locales are two different inputs and are *expected* to
/// differ. What must not happen is a locale change moving anything structural:
/// the localized wording lives only in each edge's `description` value, and the
/// rule names, paths, command text, and dependency order must survive it. Fixing
/// the locale on both runs also keeps this test independent of the host's own,
/// which the un-perturbed runs in the sibling tests inherit.
#[test]
fn a_locale_change_reaches_only_the_progress_descriptions() -> Result<()> {
    let english = emit_once(
        PROCESS_FIXTURE_NAME,
        PROCESS_FIXTURE,
        &[
            ("NETSUKE_LOCALE", "en-US"),
            ("LANG", "en_US.UTF-8"),
            ("LC_ALL", "en_US.UTF-8"),
        ],
    )?;
    let french = emit_once(
        PROCESS_FIXTURE_NAME,
        PROCESS_FIXTURE,
        &[
            ("NETSUKE_LOCALE", "fr"),
            ("LANG", "fr_FR.UTF-8"),
            ("LC_ALL", "fr_FR.UTF-8"),
        ],
    )?;

    assert_only_descriptions_differ(&english, &french)
}

/// Emit `manifest` once, in a fresh workspace, and read the resulting bundle.
///
/// Each call gets its own temporary directory, so the two runs of a comparison
/// cannot share output files, staged sidecars, or the dyndep directory that
/// `generate` prunes. `environment` is applied to the child only.
fn emit_once(
    fixture: &'static str,
    manifest: &str,
    environment: &[(&str, &str)],
) -> Result<Bundle> {
    let directory =
        tempfile::tempdir().with_context(|| format!("create a workspace for {fixture}"))?;
    let root = open_workspace(&directory)?;
    root.write("Netsukefile", manifest)
        .with_context(|| format!("write the {fixture} manifest"))?;

    let mut command = assert_cmd::cargo::cargo_bin_cmd!("netsuke");
    command
        .current_dir(directory.path())
        .args(["-j", "3", "generate", "--output", "build.ninja"]);
    for (key, value) in environment {
        command.env(key, value);
    }
    let output = command
        .output()
        .with_context(|| format!("run netsuke generate for {fixture}"))?;
    ensure!(
        output.status.success(),
        "{fixture}: netsuke generate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let build_file = root
        .read_to_string("build.ninja")
        .with_context(|| format!("read the {fixture} build file"))?;
    Ok(Bundle {
        fixture,
        build_file,
        sidecars: read_sidecars(&root)?,
    })
}

/// Open a temporary workspace as a capability directory.
fn open_workspace(directory: &TempDir) -> Result<Dir> {
    let path = Utf8PathBuf::from_path_buf(directory.path().to_path_buf())
        .map_err(|path| anyhow!("temporary workspace is not UTF-8: {}", path.display()))?;
    Dir::open_ambient_dir(&path, ambient_authority()).context("open the temporary workspace")
}

/// Read every `.dd` sidecar under `.netsuke/dyndep`, sorted by path.
///
/// The directory is absent for a manifest whose graph needs no serial gates, so
/// a missing directory is an empty sidecar set rather than a failure.
fn read_sidecars(root: &Dir) -> Result<Vec<Sidecar>> {
    match root.open_dir(".netsuke/dyndep") {
        Ok(dyndep) => read_sidecar_entries(&dyndep),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).context("open the dyndep directory"),
    }
}

/// Read every `.dd` entry of an open dyndep directory.
fn read_sidecar_entries(dyndep: &Dir) -> Result<Vec<Sidecar>> {
    let mut names = dyndep
        .entries()
        .context("enumerate the dyndep directory")?
        .map(|result| result.and_then(|entry| entry.file_name()))
        .collect::<std::io::Result<Vec<_>>>()
        .context("read the dyndep entry names")?;
    names.retain(|name| {
        Utf8Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("dd"))
    });
    names.sort_unstable();
    names
        .into_iter()
        .map(|name| {
            let content = dyndep
                .read_to_string(&name)
                .with_context(|| format!("read the sidecar {name}"))?;
            Ok(Sidecar {
                path: Utf8Path::new(".netsuke/dyndep").join(name).into_string(),
                content,
            })
        })
        .collect()
}

/// How many `rule` blocks the build file declares.
fn distinct_action_count(build_file: &str) -> usize {
    build_file
        .lines()
        .filter(|line| line.starts_with("rule "))
        .count()
}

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
const OPTED_IN_WORKER: &str = "opted_in_bundle_worker";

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
    stage_opted_in_bundle(Utf8Path::new(&directory))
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

/// Two processes emit one byte-identical bundle for an opted-in graph.
#[test]
fn opted_in_graphs_emit_identical_bytes_in_two_processes() -> Result<()> {
    let first = emit_opted_in_once()?;
    let second = emit_opted_in_once()?;
    assert_identical(&first, &second)?;
    ensure!(
        first.build_file.contains("NETSUKE_PHONY_OUT="),
        "the opted-in fixture must emit the hidden-output prelude",
    );
    ensure!(
        !first.sidecars.is_empty(),
        "the opted-in fixture must stage dyndep sidecars",
    );
    Ok(())
}
