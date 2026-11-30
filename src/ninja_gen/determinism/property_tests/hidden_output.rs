//! `OBL-ORDER` for a graph that names an executable `phony` hidden output.
//!
//! The hidden-output override is rendered per edge, not per action, so it is
//! the one piece of emitted text whose content depends on which edge is being
//! written. This arm inserts the same graph under every rotation of its
//! declaration order and compares the complete bundle — the build file and
//! every dyndep sidecar — so an override that leaked the declaration order
//! would show up as a byte difference.
//!
//! Every non-identity rotation is its own named case. A range strategy would be
//! *sampled* rather than enumerated, so a proptest could claim exhaustive
//! coverage while never reaching one offset; an `rstest` table runs each offset
//! exactly once. The graph deliberately carries a serial edge so the comparison
//! reaches sidecars, and an opted-in edge so it reaches the override.

use crate::ast::{CommandIsolation, Recipe, StringOrList};
use crate::ir::{Action, BuildEdge, BuildGraph, DependencyOrder, EdgeOutputVisibility};
use crate::ninja_gen::{GeneratedNinja, generate_bundle};
use camino::Utf8PathBuf;
use rstest::rstest;

/// Number of actions, and of edges, in the fixture graph.
///
/// Both lists must hold this many items, because the cases are declared
/// statically and an offset at the length would be the identity.
const FIXTURE_LEN: usize = 5;

/// Build one action, opting in when asked.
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

/// Build one edge, naming its serial dependencies.
fn edge(action_id: &str, output: &str, phony: bool, deps: &[&str]) -> BuildEdge {
    BuildEdge {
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
    }
}

/// The graph's actions, in declaration order.
fn actions() -> Vec<(&'static str, Action)> {
    vec![
        ("produce", action("echo produce", false)),
        ("gate-a", action("echo gate-a", false)),
        ("gate-b", action("echo gate-b", false)),
        ("publish", action("echo publish", true)),
        ("plain", action("echo plain", false)),
    ]
}

/// The graph's edges, in declaration order.
fn edges() -> Vec<BuildEdge> {
    vec![
        edge("produce", "generated.h", false, &[]),
        edge("gate-a", "gate-a", true, &[]),
        edge("gate-b", "gate-b", true, &[]),
        edge("publish", "result.txt", true, &["gate-a", "gate-b"]),
        edge("plain", "plain.out", false, &[]),
    ]
}

/// Read `items` from `offset`, wrapping once, without a remainder operation.
///
/// The workspace denies the remainder operator, and every caller passes an
/// offset below the length, so a rotation is enough.
fn rotated<T: Clone>(items: &[T], offset: usize) -> Vec<T> {
    let Some((head, tail)) = items.split_at_checked(offset) else {
        return items.to_vec();
    };
    tail.iter().chain(head.iter()).cloned().collect()
}

/// Materialize the graph under one rotation and emit its bundle.
///
/// # Errors
///
/// Returns a test failure when the emitter refuses the graph; the fixture names
/// no reserved path and uses one shell, so a refusal is a defect.
fn emit(offset: usize) -> anyhow::Result<GeneratedNinja> {
    use anyhow::Context as _;

    let mut graph = BuildGraph::default();
    for (id, action) in rotated(&actions(), offset) {
        graph.actions.insert(id.to_owned(), action);
    }
    for edge in rotated(&edges(), offset) {
        graph
            .insert_edge(edge)
            .context("the fixture outputs must be unique")?;
    }
    graph.default_targets.push(Utf8PathBuf::from("result.txt"));
    generate_bundle(&graph).map_err(|error| anyhow::anyhow!("emit rotation {offset}: {error}"))
}

/// Return the bindings indented under the hidden statement that runs `rule`.
///
/// The hidden statement is the only one that carries the override, so the
/// claim is made against its own bindings rather than against the whole file,
/// where an ordinary rule's `command` would satisfy it.
///
/// # Errors
///
/// Returns a failure when no hidden statement runs `rule`.
fn hidden_statement_bindings(bundle: &GeneratedNinja, rule: &str) -> anyhow::Result<Vec<String>> {
    use anyhow::ensure;

    let marker = format!(": {rule} ");
    let mut lines = bundle.build_file().lines();
    let found = lines
        .find(|line| line.starts_with("build .netsuke/phony/edge-") && line.contains(&marker))
        .is_some();
    ensure!(
        found,
        "no hidden statement runs {rule} in:\n{}",
        bundle.build_file()
    );
    Ok(lines
        .take_while(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Every sidecar's path and content, in bundle order.
fn sidecars(bundle: &GeneratedNinja) -> Vec<(&str, &str)> {
    bundle
        .dyndep_files()
        .iter()
        .map(|file| (file.relative_path().as_str(), file.content()))
        .collect()
}

/// One opted-in graph emits one bundle under every declaration rotation.
///
/// The comparison covers the build file and each sidecar's path, content, and
/// position, because the bundle publishes sidecars in generation order.
#[rstest]
#[case::rotate_by_one(1)]
#[case::rotate_by_two(2)]
#[case::rotate_by_three(3)]
#[case::rotate_by_four(4)]
fn an_opted_in_graph_emits_one_bundle_under_every_rotation(
    #[case] offset: usize,
) -> anyhow::Result<()> {
    use anyhow::ensure;

    ensure!(
        actions().len() == FIXTURE_LEN && edges().len() == FIXTURE_LEN,
        "the fixture must match the rotation bound, or a case would be the identity",
    );
    let baseline = emit(0)?;
    ensure!(
        !baseline.dyndep_files().is_empty(),
        "the fixture must stage dyndep sidecars",
    );
    // A POSIX override names the variable in literal text; a PowerShell one
    // carries it inside the encoded payload, so the shared claim is the
    // edge-level command the override always adds to the hidden statement.
    let bindings = hidden_statement_bindings(&baseline, "publish")?;
    ensure!(
        bindings.iter().any(|line| line.starts_with("  command = ")),
        "the hidden statement must carry the override: {bindings:?}",
    );
    ensure!(
        cfg!(windows)
            || bindings
                .iter()
                .any(|line| line.contains(crate::ninja_gen::HIDDEN_OUTPUT_VARIABLE)),
        "a POSIX host must name the variable in the hidden command: {bindings:?}",
    );

    let comparison = emit(offset)?;
    ensure!(
        baseline.build_file() == comparison.build_file(),
        "the build file must depend on the graph, not on declaration order",
    );
    ensure!(
        sidecars(&baseline) == sidecars(&comparison),
        "dyndep sidecars must be published in a content-determined order",
    );
    Ok(())
}
