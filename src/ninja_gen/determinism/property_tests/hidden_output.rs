//! `OBL-ORDER` for a graph that names an executable `phony` hidden output.
//!
//! The hidden-output override is rendered per edge, not per action, so it is
//! the one piece of emitted text whose content depends on which edge is being
//! written. This arm inserts the same graph under every rotation of its
//! declaration order and compares the complete bundle — the build file and
//! every dyndep sidecar — so an override that leaked the declaration order
//! would show up as a byte difference.
//!
//! The offsets are constructed rather than sampled: every rotation is tried, so
//! the arm cannot go quiet because a generator happened to choose the identity
//! permutation. The graph deliberately carries a serial edge so the comparison
//! reaches sidecars, and an opted-in edge so it reaches the override.

use crate::ast::{CommandIsolation, Recipe, StringOrList};
use crate::ir::{Action, BuildEdge, BuildGraph, DependencyOrder, EdgeOutputVisibility};
use crate::ninja_gen::{GeneratedNinja, NinjaGenError, generate_bundle};
use camino::Utf8PathBuf;
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

/// Number of actions, and of edges, in the fixture graph.
///
/// Both lists must hold this many items, because the rotation strategy is
/// declared statically and an offset at the length would be the identity.
const FIXTURE_LEN: usize = 5;

/// Every non-identity declaration-order rotation is tried.
const ROTATIONS: std::ops::Range<usize> = 1..FIXTURE_LEN;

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
fn emit(offset: usize) -> Result<GeneratedNinja, TestCaseError> {
    let mut graph = BuildGraph::default();
    for (id, action) in rotated(&actions(), offset) {
        graph.actions.insert(id.to_owned(), action);
    }
    for edge in rotated(&edges(), offset) {
        graph
            .insert_edge(edge)
            .map_err(|error: crate::ir::IrGenError| TestCaseError::fail(error.to_string()))?;
    }
    graph.default_targets.push(Utf8PathBuf::from("result.txt"));
    generate_bundle(&graph).map_err(|error: NinjaGenError| TestCaseError::fail(error.to_string()))
}

/// Every sidecar's path and content, in bundle order.
fn sidecars(bundle: &GeneratedNinja) -> Vec<(&str, &str)> {
    bundle
        .dyndep_files()
        .iter()
        .map(|file| (file.relative_path().as_str(), file.content()))
        .collect()
}

proptest! {
    /// One opted-in graph emits one bundle under every declaration rotation.
    ///
    /// The comparison covers the build file and each sidecar's path, content,
    /// and position, because the bundle publishes sidecars in generation order.
    #[test]
    fn an_opted_in_graph_emits_one_bundle_under_every_rotation(
        offset in ROTATIONS,
    ) {
        prop_assert_eq!(
            actions().len(),
            FIXTURE_LEN,
            "the action fixture must match the rotation bound",
        );
        prop_assert_eq!(
            edges().len(),
            FIXTURE_LEN,
            "the edge fixture must match the rotation bound",
        );
        let baseline = emit(0)?;
        prop_assume!(!baseline.dyndep_files().is_empty());
        prop_assert!(
            baseline
                .build_file()
                .contains(crate::ir::HIDDEN_OUTPUT_VARIABLE),
            "the fixture must reach the hidden-output override",
        );

        let comparison = emit(offset)?;
        prop_assert_eq!(
            baseline.build_file(),
            comparison.build_file(),
            "the build file must depend on the graph, not on declaration order",
        );
        prop_assert_eq!(
            sidecars(&baseline),
            sidecars(&comparison),
            "dyndep sidecars must be published in a content-determined order",
        );
    }
}
