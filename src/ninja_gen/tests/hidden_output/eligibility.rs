//! Pin the eligibility refusals for the hidden-output reference.

use super::super::{NinjaGenError, generate, generate_bundle};
use super::{ActionId, Output, action_naming, insert_edge};
use crate::ast::{CommandIsolation, Recipe, StringOrList};
use crate::ir::{Action, BuildEdge, BuildGraph, DependencyOrder};
use anyhow::{Result, ensure};
use camino::Utf8PathBuf;
use rstest::rstest;

/// Generate `graph` through both writers, returning each refusal.
fn refuse_both(graph: &BuildGraph) -> (NinjaGenError, NinjaGenError) {
    let direct = generate(graph).expect_err("the string writer must refuse the graph");
    let bundle = generate_bundle(graph).expect_err("the bundle writer must refuse the graph");
    (direct, bundle)
}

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
    let (direct, bundle) = refuse_both(graph);
    ensure!(
        matches!(direct, NinjaGenError::HiddenOutputUnavailable { .. }),
        "the string writer must report the eligibility error: {direct}"
    );
    ensure!(
        matches!(bundle, NinjaGenError::HiddenOutputUnavailable { .. }),
        "the bundle writer must report the eligibility error: {bundle}"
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
/// An edge naming no explicit output is refused, whatever it names implicitly.
///
/// Ninja's parser rejects a `build` statement whose first output is empty, and
/// the public alias writes the explicit list first, so an opted-in action on an
/// edge without an explicit output would emit a manifest that cannot be read.
/// The refusal names the outputs the edge does carry, so an implicit-only edge
/// reports its implicit output rather than an empty set.
#[rstest]
#[case::outputless(Vec::new())]
#[case::implicit_only(vec!["stamp".to_owned()])]
fn an_edge_without_an_explicit_output_is_refused(#[case] implicit: Vec<String>) -> Result<()> {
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
            implicit_outputs: implicit.iter().map(Utf8PathBuf::from).collect(),
            order_only_deps: Vec::new(),
            progress_label: None,
            phony: true,
            always: false,
            output_visibility: crate::ir::EdgeOutputVisibility::default(),
        })
        .expect("an edge without explicit outputs has no alias to collide");
    let error = generate(&graph).expect_err("an opt-in without an explicit output must fail");
    ensure!(
        matches!(
            &error,
            NinjaGenError::HiddenOutputUnavailable { outputs, .. } if outputs == &implicit
        ),
        "the refusal must report the outputs the edge carries: {error}"
    );
    ensure_both_writers_refuse(&graph)?;
    Ok(())
}

/// Build one opted-in action behind one edge on a reserved output.
fn reserved_opt_in_graph(reserved: &str, phony: bool) -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", true));
    insert_edge(&mut graph, ActionId("publish"), Output(reserved), phony);
    graph
}

/// Assert a result reports the reserved-path refusal attributed to `writer`.
fn ensure_reserved_path(writer: &str, error: &NinjaGenError) -> Result<()> {
    ensure!(
        matches!(error, NinjaGenError::ReservedOutputPath { .. }),
        "the {writer} must report the reserved path: {error}"
    );
    Ok(())
}

/// Assert a result reports the ineligible shape attributed to `writer`.
fn ensure_ineligible_opt_in(writer: &str, error: &NinjaGenError) -> Result<()> {
    ensure!(
        matches!(error, NinjaGenError::HiddenOutputUnavailable { .. }),
        "the {writer} must report the ineligible shape before the path: {error}"
    );
    Ok(())
}

/// Pin how each writer orders reserved paths against the opt-in preflight.
///
/// The string writer validates the hidden-output binding before paths and the
/// bundle writer validates paths first, so an ineligible opt-in on a reserved
/// path reports a different error from each. Swapping either order changes one
/// of these rows, which is what keeps the asymmetry deliberate.
#[rstest]
#[case::ineligible_phony(".netsuke/phony/result.txt", false)]
#[case::ineligible_dyndep(".netsuke/dyndep/result.txt", false)]
#[case::ineligible_serial(".netsuke/serial/result.txt", false)]
#[case::eligible_phony(".netsuke/phony/result.txt", true)]
#[case::eligible_dyndep(".netsuke/dyndep/result.txt", true)]
#[case::eligible_serial(".netsuke/serial/result.txt", true)]
fn a_reserved_path_is_refused_in_writer_order(
    #[case] reserved: &str,
    #[case] eligible: bool,
) -> Result<()> {
    let (direct, bundle) = refuse_both(&reserved_opt_in_graph(reserved, eligible));
    if eligible {
        ensure_reserved_path("string writer", &direct)?;
    } else {
        ensure_ineligible_opt_in("string writer", &direct)?;
    }
    ensure_reserved_path("bundle writer", &bundle)?;
    Ok(())
}
