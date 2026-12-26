//! Accounting and boundary tests for the owned projection's byte model.
//!
//! [`GraphView`](crate::graph_view::GraphView) owns one copy of the action
//! identifier and description per output node, so its checked constructor
//! charges more than the borrowed command projection does. These tests pin
//! every such copy.

use std::fmt::Write as _;

use anyhow::{Context, Result, ensure};
use proptest::prelude::*;
use rstest::rstest;

use crate::graph_view::budget::{
    DEFAULT_MAX_PROJECTED_BYTES, GraphViewError, ProjectionLimits, ProjectionSize,
};
use crate::graph_view::{CommandGraphView, GraphView, NodeView};
use crate::ir::BuildGraph;

use super::support::{EdgeFixture, add_edge, make_action, p, refusal};

/// Build two edges that share one action identifier.
///
/// The first has an explicit and an implicit output and every dependency
/// class; the second has two explicit outputs. Every name has a distinct role,
/// and one output is also a default target.
fn shared_action_graph() -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("shared-id".into(), make_action(Some("seven!!")));
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "shared-id",
            inputs: &["src/x"],
            implicit_deps: &["hdr/yy"],
            order_only_deps: &["dir"],
            explicit_outputs: &["out/a"],
            implicit_outputs: &["out/bb.d"],
            ..EdgeFixture::default()
        },
    );
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "shared-id",
            explicit_outputs: &["gen/ccc", "gen/dddd"],
            ..EdgeFixture::default()
        },
    );
    graph.default_targets.push(p("out/a"));
    graph
}

/// Metadata bytes of one copy: the 9-byte identifier and 7-byte description.
const METADATA: usize = 9 + 7;

/// Modelled bytes of [`shared_action_graph`] when metadata is borrowed.
const BORROWED_BYTES: usize = 6 * 64 // first edge: candidate pairs
    + (5 + 64 + 5 * 2) + (6 + 64 + 6 * 2) + (3 + 64 + 3 * 2) // dependencies
    + METADATA // first edge: one borrowed copy
    + (5 + 64 + 5 + 5 * 3) + (8 + 64 + 8 + 8 * 3) // first edge: outputs
    + METADATA // second edge: one borrowed copy
    + (7 + 64 + 7) + (8 + 64 + 8) // second edge: outputs
    + (5 + 64); // default target

/// Modelled bytes when each edge's second output owns another metadata copy.
const OWNED_BYTES: usize = BORROWED_BYTES + METADATA + METADATA;

#[test]
fn owned_measurement_charges_every_metadata_copy_exactly() -> Result<()> {
    let graph = shared_action_graph();
    let borrowed = ProjectionSize::measure(&graph);
    let owned = ProjectionSize::measure_owned(&graph);
    ensure!(
        borrowed.bytes() == BORROWED_BYTES,
        "borrowed model: {} != {BORROWED_BYTES}",
        borrowed.bytes()
    );
    ensure!(
        owned.bytes() == OWNED_BYTES,
        "owned model: {} != {OWNED_BYTES}",
        owned.bytes()
    );
    ensure!(
        (owned.edges(), owned.references()) == (6, 8),
        "owning metadata must not change the counts: {owned:?}"
    );

    let copied: usize = GraphView::from_build_graph(&graph)
        .nodes
        .iter()
        .flat_map(|node| [&node.action_id, &node.description])
        .filter_map(|text| text.as_deref().map(str::len))
        .sum();
    ensure!(
        copied == 4 * METADATA,
        "the view must own one copy per output: {copied}"
    );
    Ok(())
}

#[rstest]
#[case::at_the_ceiling(OWNED_BYTES, true)]
#[case::one_byte_short(OWNED_BYTES - 1, false)]
fn owned_measurement_is_admitted_inclusively(
    #[case] bytes: usize,
    #[case] admitted: bool,
) -> Result<()> {
    let limits = ProjectionLimits {
        edges: usize::MAX,
        references: usize::MAX,
        bytes,
    };
    let outcome = ProjectionSize::measure_owned(&shared_action_graph()).check(limits);
    ensure!(
        outcome.is_ok() == admitted,
        "a ceiling of {bytes} bytes gave {outcome:?}"
    );
    Ok(())
}

/// Limits that admit any graph, for isolating one ceiling at a time.
const UNLIMITED: ProjectionLimits = ProjectionLimits {
    edges: usize::MAX,
    references: usize::MAX,
    bytes: usize::MAX,
};

/// Check that each count ceiling is enforced by itself, inclusively.
#[rstest]
#[case::edges_at_the_ceiling(ProjectionLimits { edges: 6, ..UNLIMITED }, None)]
#[case::one_edge_too_many(
    ProjectionLimits { edges: 5, ..UNLIMITED },
    Some(("edges", 6, 5))
)]
#[case::references_at_the_ceiling(ProjectionLimits { references: 8, ..UNLIMITED }, None)]
#[case::one_reference_too_many(
    ProjectionLimits { references: 7, ..UNLIMITED },
    Some(("references", 8, 7))
)]
fn checked_constructor_enforces_each_count_ceiling(
    #[case] limits: ProjectionLimits,
    #[case] expected: Option<(&str, usize, usize)>,
) -> Result<()> {
    let graph = shared_action_graph();
    let outcome = GraphView::try_from_build_graph_with_limits(&graph, limits);
    ensure!(
        outcome.as_ref().err().map(refusal) == expected,
        "limits {limits:?} should give {expected:?}, not {outcome:?}"
    );
    if let Ok(view) = outcome {
        ensure!(
            view == GraphView::from_build_graph(&graph),
            "an admitted graph must project in full: {view:?}"
        );
    }
    Ok(())
}

/// Name `count` outputs of `kind` that no other edge declares.
fn output_names(edge: usize, kind: &str, count: usize) -> Vec<String> {
    (0..count)
        .map(|index| format!("out/{edge}/{kind}/{index}"))
        .collect()
}

/// Outputs declared by one generated edge.
#[derive(Clone, Copy, Debug)]
struct OutputCounts {
    /// Which of the described actions the edge runs.
    action: prop::sample::Index,
    /// Number of explicit outputs.
    explicit: usize,
    /// Number of implicit outputs.
    implicit: usize,
}

/// Build one edge per entry of `edges`, sharing the described actions.
fn graph_with_outputs(descriptions: &[Option<String>], edges: &[OutputCounts]) -> BuildGraph {
    let mut graph = BuildGraph::default();
    for (index, description) in descriptions.iter().enumerate() {
        graph.actions.insert(
            format!("action-{index}"),
            make_action(description.as_deref()),
        );
    }
    for (index, counts) in edges.iter().enumerate() {
        let explicit = output_names(index, "explicit", counts.explicit);
        let implicit = output_names(index, "implicit", counts.implicit);
        add_edge(
            &mut graph,
            EdgeFixture {
                action_id: &format!("action-{}", counts.action.index(descriptions.len())),
                inputs: &["src/shared"],
                explicit_outputs: &explicit.iter().map(String::as_str).collect::<Vec<_>>(),
                implicit_outputs: &implicit.iter().map(String::as_str).collect::<Vec<_>>(),
                ..EdgeFixture::default()
            },
        );
    }
    graph
}

/// Add up the metadata text that `nodes` own.
fn owned_metadata_bytes<'a>(nodes: impl IntoIterator<Item = &'a NodeView>) -> usize {
    nodes
        .into_iter()
        .flat_map(|node| [&node.action_id, &node.description])
        .filter_map(|text| text.as_deref().map(str::len))
        .sum()
}

proptest! {
    /// Check that the owned charge covers exactly the extra text the view owns.
    ///
    /// It exceeds the borrowed charge by the text that the projected nodes own
    /// beyond one copy per edge, for any output shape.
    #[test]
    fn owned_measurement_charges_the_text_the_view_owns(
        descriptions in prop::collection::vec(prop::option::of("[aé]{0,40}"), 1..4),
        edges in prop::collection::vec(
            (any::<prop::sample::Index>(), 1_usize..6, 0_usize..5).prop_map(
                |(action, explicit, implicit)| OutputCounts { action, explicit, implicit },
            ),
            0..6,
        ),
    ) {
        let graph = graph_with_outputs(&descriptions, &edges);
        let view = GraphView::from_build_graph(&graph);
        let first_outputs: Vec<String> = (0..edges.len())
            .flat_map(|edge| output_names(edge, "explicit", 1))
            .collect();
        let owned_text = owned_metadata_bytes(&view.nodes);
        let one_copy_per_edge = owned_metadata_bytes(
            view.nodes
                .iter()
                .filter(|node| first_outputs.iter().any(|name| node.path.as_str() == name)),
        );

        let owned = ProjectionSize::measure_owned(&graph);
        let borrowed = ProjectionSize::measure(&graph);
        prop_assert_eq!(
            owned.bytes() - borrowed.bytes(),
            owned_text - one_copy_per_edge,
            "every copy after an edge's first must be charged"
        );

        let ceiling = |bytes| ProjectionLimits { edges: usize::MAX, references: usize::MAX, bytes };
        prop_assert!(
            owned.check(ceiling(owned.bytes())).is_ok(),
            "a ceiling of exactly the measured bytes must admit the graph"
        );
        if let Some(short) = owned.bytes().checked_sub(1) {
            prop_assert!(
                owned.check(ceiling(short)).is_err(),
                "a ceiling one byte short must refuse the graph"
            );
        }
    }
}

/// Description length at which an explicit and an implicit output of action
/// `a` fill the byte ceiling exactly: `2 * (65 + 1) + 2 * (1 + length)`.
const CEILING_DESCRIPTION: usize = (DEFAULT_MAX_PROJECTED_BYTES - 134) >> 1;

/// Build the two-output graph whose metadata alone reaches the ceiling.
fn ceiling_graph(description_length: usize) -> BuildGraph {
    let mut graph = BuildGraph::default();
    let description = "d".repeat(description_length);
    graph
        .actions
        .insert("a".into(), make_action(Some(&description)));
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "a",
            explicit_outputs: &["o"],
            implicit_outputs: &["i"],
            ..EdgeFixture::default()
        },
    );
    graph
}

#[test]
fn checked_constructor_admits_metadata_filling_the_ceiling() {
    let outcome = GraphView::try_from_build_graph(&ceiling_graph(CEILING_DESCRIPTION));
    assert!(
        outcome.is_ok(),
        "the byte ceiling is inclusive: {:?}",
        outcome.err()
    );
}

#[test]
fn checked_constructor_refuses_one_byte_more_per_copy() {
    let outcome = GraphView::try_from_build_graph(&ceiling_graph(CEILING_DESCRIPTION + 1));
    assert!(
        matches!(
            outcome,
            Err(GraphViewError::ProjectionTooLarge { required, .. })
                if required == DEFAULT_MAX_PROJECTED_BYTES + 2
        ),
        "both outputs' copies must be charged: {:?}",
        outcome.map(|view| view.nodes.len())
    );
}

/// Lower a manifest in which one named rule produces `outputs` outputs.
fn manifest_graph(description: &str, outputs: usize) -> Result<BuildGraph> {
    let mut yaml = format!(
        "netsuke_version: \"1.0.0\"\nrules:\n  - name: big\n    description: \"{description}\"\n    command: \"true\"\ntargets:\n  - name:\n"
    );
    for index in 0..outputs {
        writeln!(yaml, "      - \"out/{index:04}\"").context("format an output name")?;
    }
    yaml.push_str("    rule: big\n");
    let manifest = crate::manifest::from_str(&yaml).context("parse manifest")?;
    BuildGraph::from_manifest(&manifest).context("lower manifest")
}

#[test]
fn manifest_metadata_reaches_every_node_of_a_checked_view() -> Result<()> {
    let graph = manifest_graph("Link every output", 3)?;
    let view = GraphView::try_from_build_graph(&graph)?;
    ensure!(view.nodes.len() == 3, "one node per output: {view:?}");
    ensure!(
        view.nodes.iter().all(|node| {
            node.description.as_deref() == Some("Link every output") && node.action_id.is_some()
        }),
        "every output must own the rule's metadata: {view:?}"
    );
    Ok(())
}

#[test]
fn manifest_metadata_expansion_is_refused_by_the_checked_view_only() -> Result<()> {
    let graph = manifest_graph(&"a".repeat(32 * 1024), 1024)?;
    ensure!(
        CommandGraphView::try_from_build_graph(&graph).is_ok(),
        "the command borrows the description, so it admits this manifest"
    );
    let outcome = GraphView::try_from_build_graph(&graph);
    ensure!(
        matches!(outcome, Err(GraphViewError::ProjectionTooLarge { .. })),
        "the owned view copies the description per output"
    );
    Ok(())
}
