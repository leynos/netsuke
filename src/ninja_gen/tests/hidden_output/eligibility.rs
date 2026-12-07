//! Pin the eligibility refusals for the hidden-output reference.

use super::super::{NinjaGenError, generate, generate_bundle};
use super::{ActionId, Output, action_naming, insert_edge};
use crate::ast::{CommandIsolation, Recipe, StringOrList};
use crate::ir::{Action, BuildEdge, BuildGraph, DependencyOrder};
use anyhow::{Result, ensure};
use camino::Utf8PathBuf;
use rstest::rstest;

/// Assert both writers refuse `graph` with the typed eligibility error.
///
/// The string writer runs the preflight before path validation and the bundle
/// writer after it, so a shape that is merely ineligible must be refused by
/// both; only a reserved path can differ between them.
///
/// # Errors
///
/// Returns a failure when either writer accepts the graph or reports another
/// error.
fn ensure_both_writers_refuse(graph: &BuildGraph) -> Result<()> {
    let direct = generate(graph).expect_err("direct generation must refuse the graph");
    ensure!(
        matches!(direct, NinjaGenError::HiddenOutputUnavailable { .. }),
        "direct generation must report the eligibility error: {direct}"
    );
    let bundle = generate_bundle(graph).expect_err("bundle generation must refuse the graph");
    ensure!(
        matches!(bundle, NinjaGenError::HiddenOutputUnavailable { .. }),
        "bundle generation must report the eligibility error: {bundle}"
    );
    Ok(())
}

/// A non-phony edge is refused by both writers.
#[test]
fn a_non_phony_edge_is_refused() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", true));
    insert_edge(&mut graph, ActionId("publish"), Output("result.txt"), false);
    let direct = generate(&graph).expect_err("a non-phony edge must be refused");
    ensure!(
        matches!(
            &direct,
            NinjaGenError::HiddenOutputUnavailable { action_id, outputs }
                if action_id == "publish" && outputs == &vec!["result.txt".to_owned()]
        ),
        "the error must name the action and the edge outputs: {direct}"
    );
    let bundle = generate_bundle(&graph).expect_err("bundle generation must refuse it too");
    ensure!(
        matches!(&bundle, NinjaGenError::HiddenOutputUnavailable { action_id, .. } if action_id == "publish"),
        "the bundle writer must report the same typed error: {bundle}"
    );
    Ok(())
}

/// A dependency-only action cannot be opted in, even on a `phony` edge.
#[test]
fn a_dependency_only_action_cannot_name_a_hidden_output() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph.actions.insert(
        "group".to_owned(),
        Action {
            recipe: Recipe::Command {
                command: StringOrList::Empty,
                isolation: CommandIsolation::Shared,
            },
            names_hidden_output: true,
            ..action_naming("echo hi", true)
        },
    );
    insert_edge(&mut graph, ActionId("group"), Output("all"), true);
    ensure_both_writers_refuse(&graph)?;
    Ok(())
}
/// An edge with no output at all is refused.
#[test]
fn an_outputless_edge_is_refused() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", true));
    graph
        .insert_edge(BuildEdge {
            action_id: "publish".to_owned(),
            inputs: Vec::new(),
            implicit_deps: Vec::new(),
            dependency_order: DependencyOrder::Parallel,
            explicit_outputs: Vec::new(),
            implicit_outputs: Vec::new(),
            order_only_deps: Vec::new(),
            progress_label: None,
            phony: true,
            always: false,
            output_visibility: crate::ir::EdgeOutputVisibility::default(),
        })
        .expect("an outputless edge has no alias to collide");
    let error = generate(&graph).expect_err("an outputless opt-in must be refused");
    ensure!(
        matches!(
            &error,
            NinjaGenError::HiddenOutputUnavailable { outputs, .. } if outputs.is_empty()
        ),
        "the refusal must report the empty output set: {error}"
    );
    ensure_both_writers_refuse(&graph)?;
    Ok(())
}
/// An implicit-only `phony` edge is refused, because its alias cannot be written.
///
/// Ninja's parser rejects a `build` statement whose first output is empty, and
/// the public alias writes the explicit list first, so an opted-in action on an
/// edge naming only implicit outputs would emit a manifest that cannot be read.
#[test]
fn an_implicit_only_edge_is_refused() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", true));
    graph
        .insert_edge(BuildEdge {
            action_id: "publish".to_owned(),
            inputs: Vec::new(),
            implicit_deps: Vec::new(),
            dependency_order: DependencyOrder::Parallel,
            explicit_outputs: Vec::new(),
            implicit_outputs: vec![Utf8PathBuf::from("stamp")],
            order_only_deps: Vec::new(),
            progress_label: None,
            phony: true,
            always: false,
            output_visibility: crate::ir::EdgeOutputVisibility::default(),
        })
        .expect("an edge without explicit outputs has no alias to collide");
    let error = generate(&graph).expect_err("an implicit-only opt-in must be refused");
    ensure!(
        matches!(
            &error,
            NinjaGenError::HiddenOutputUnavailable { outputs, .. }
                if outputs == &vec!["stamp".to_owned()]
        ),
        "the refusal must name the implicit output: {error}"
    );
    ensure_both_writers_refuse(&graph)?;
    Ok(())
}

/// Pin the order each writer checks an ineligible opt-in against a reserved path.
///
/// The string writer validates the hidden-output binding before paths and the
/// bundle writer validates paths first, so one graph reports a different error
/// from each. Pinning both keeps that asymmetry deliberate: swapping either
/// order must fail here.
#[rstest]
#[case(".netsuke/phony/result.txt")]
#[case(".netsuke/dyndep/result.txt")]
#[case(".netsuke/serial/result.txt")]
fn an_ineligible_opt_in_on_a_reserved_path_is_refused_in_writer_order(
    #[case] reserved: &str,
) -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", true));
    insert_edge(&mut graph, ActionId("publish"), Output(reserved), false);
    let direct = generate(&graph).expect_err("the string writer must refuse the graph");
    ensure!(
        matches!(direct, NinjaGenError::HiddenOutputUnavailable { .. }),
        "the string writer must report the ineligible shape before the path: {direct}"
    );
    let bundle = generate_bundle(&graph).expect_err("the bundle writer must refuse the graph");
    ensure!(
        matches!(bundle, NinjaGenError::ReservedOutputPath { .. }),
        "the bundle writer must report the reserved path before the shape: {bundle}"
    );
    Ok(())
}

/// Refuse an eligible opt-in whose output sits in a reserved namespace.
#[rstest]
#[case(".netsuke/phony/result.txt")]
#[case(".netsuke/dyndep/result.txt")]
#[case(".netsuke/serial/result.txt")]
fn an_eligible_opt_in_on_a_reserved_path_is_refused(#[case] reserved: &str) -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", true));
    insert_edge(&mut graph, ActionId("publish"), Output(reserved), true);
    let direct = generate(&graph).expect_err("the string writer must refuse the graph");
    ensure!(
        matches!(direct, NinjaGenError::ReservedOutputPath { .. }),
        "the string writer must report the reserved path: {direct}"
    );
    let bundle = generate_bundle(&graph).expect_err("the bundle writer must refuse the graph");
    ensure!(
        matches!(bundle, NinjaGenError::ReservedOutputPath { .. }),
        "the bundle writer must report the reserved path: {bundle}"
    );
    Ok(())
}
