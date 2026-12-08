//! Regression tests for action identifier validation.
//!
//! Ninja rule names are identifiers, not free text. A caller-supplied action
//! key or edge `action_id` containing a statement delimiter would change the
//! generated plan instead of naming a rule, and an executable key naming
//! Ninja's predeclared `phony` rule would collide with it. These tests pin the
//! accepted grammar, both rejection boundaries, and the guarantee that
//! rejection happens before either generation entry point writes output.

use super::super::test_support::command_action;
use super::{
    NinjaGenError, RecipeShell, generate, generate_bundle, generate_into, generate_into_with_shell,
};
use crate::ast::StringOrList;
use crate::cli_localization::build_localizer;
use crate::ir::{BuildEdge, BuildGraph, DependencyOrder};
use crate::localization::{self, keys, set_localizer_for_tests};
use anyhow::{Result, ensure};
use camino::Utf8PathBuf;
use rstest::rstest;
use std::sync::Arc;

/// Sentinel prefix proving a failing writer was left untouched.
const SENTINEL: &str = "sentinel:";

/// Build a one-edge graph with explicit action keys and a chosen edge reference.
fn graph_with_actions(action_ids: &[&str], edge_action_id: &str) -> Result<BuildGraph> {
    let mut graph = BuildGraph::default();
    for action_id in action_ids {
        graph.actions.insert(
            (*action_id).into(),
            command_action(StringOrList::String("true".into())),
        );
    }
    graph.insert_edge(BuildEdge {
        action_id: edge_action_id.into(),
        inputs: Vec::new(),
        implicit_deps: Vec::new(),
        dependency_order: DependencyOrder::Parallel,
        explicit_outputs: vec![Utf8PathBuf::from("out")],
        implicit_outputs: Vec::new(),
        order_only_deps: Vec::new(),
        progress_label: None,
        phony: false,
        always: false,
        output_visibility: crate::ir::EdgeOutputVisibility::default(),
    })?;
    Ok(graph)
}

/// Build a one-edge graph whose only action is a dependency-only `phony` key.
///
/// The shared builder installs an executable action first; replacing it in
/// place keeps the edge fixture identical while exercising Ninja's built-in
/// rule.
fn dependency_only_phony_graph() -> Result<BuildGraph> {
    let mut graph = graph_with_actions(&["phony"], "phony")?;
    graph
        .actions
        .insert("phony".into(), command_action(StringOrList::Empty));
    Ok(graph)
}

/// Build a one-edge graph whose action key and edge reference share `action_id`.
fn graph_with_action_id(action_id: &str) -> Result<BuildGraph> {
    graph_with_actions(&[action_id], action_id)
}

/// Assert `generate_bundle` rejects `graph` with `expected_id`.
fn assert_generate_bundle_rejects(graph: &BuildGraph, expected_id: &str) -> Result<()> {
    let error = generate_bundle(graph).expect_err("invalid identifiers must be rejected");
    ensure!(
        matches!(&error, NinjaGenError::InvalidActionId { id, .. } if id == expected_id),
        "unexpected bundle-generation error for {expected_id:?}: {error:?}"
    );
    Ok(())
}

/// Assert `manifest` uses Ninja's built-in `phony` rule without declaring one.
fn assert_uses_builtin_phony(manifest: &str) -> Result<()> {
    ensure!(
        !manifest.lines().any(|line| line == "rule phony"),
        "a dependency-only phony action must not emit a rule:\n{manifest}"
    );
    ensure!(
        manifest.contains("build out: phony"),
        "the edge must use Ninja's built-in phony rule:\n{manifest}"
    );
    Ok(())
}

/// Assert `generate_into` rejects `graph` with `expected_id` and writes nothing.
fn assert_generate_into_rejects(graph: &BuildGraph, expected_id: &str) -> Result<()> {
    let mut out = String::from(SENTINEL);

    let error = generate_into(graph, &mut out).expect_err("invalid identifiers must be rejected");
    ensure!(
        matches!(&error, NinjaGenError::InvalidActionId { id, .. } if id == expected_id),
        "unexpected generate_into error for {expected_id:?}: {error:?}"
    );
    ensure!(
        out == SENTINEL,
        "validation must run before any output is written: {out:?}"
    );
    Ok(())
}

/// Accept every identifier shape Netsuke itself emits or documents.
#[rstest]
#[case::single_letter("a")]
#[case::uppercase("Compile")]
#[case::word("compile")]
#[case::kebab_case("shared-list")]
#[case::mixed_punctuation("v1.2_x")]
#[case::phony_helper("phony-helper")]
#[case::content_hash("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")]
fn ninja_identifiers_are_accepted(#[case] action_id: &str) -> Result<()> {
    let graph = graph_with_action_id(action_id)?;

    let ninja = generate(&graph)?;
    ensure!(
        ninja.contains(&format!("rule {action_id}\n")),
        "direct generation must emit the accepted rule identifier:\n{ninja}"
    );

    let bundle = generate_bundle(&graph)?;
    ensure!(
        bundle.build_file().contains(&format!("rule {action_id}\n")),
        "bundle generation must emit the accepted rule identifier:\n{}",
        bundle.build_file()
    );
    Ok(())
}

/// Accept a valid identifier on an executable action no edge references.
#[test]
fn unused_executable_action_identifiers_are_accepted() -> Result<()> {
    let mut graph = graph_with_action_id("used")?;
    graph.actions.insert(
        "unused-helper".into(),
        command_action(StringOrList::String("true".into())),
    );

    let ninja = generate(&graph)?;
    ensure!(
        ninja.contains("rule used\n"),
        "referenced rule must be emitted:\n{ninja}"
    );
    ensure!(
        ninja.contains("rule unused-helper\n"),
        "unused executable rules are still emitted:\n{ninja}"
    );
    Ok(())
}

/// Reject an executable action keyed `phony` from both generation entry points.
#[test]
fn executable_phony_action_identifiers_are_rejected() -> Result<()> {
    let _lock = test_support::localizer_test_lock().expect("localizer test lock must be available");
    let _localizer = set_localizer_for_tests(Arc::from(build_localizer(Some("en-GB"))));
    let graph = graph_with_action_id("phony")?;
    let expected_message =
        localization::message(keys::NINJA_GEN_RESERVED_ACTION_ID).with_arg("id", "phony");

    let direct = generate(&graph).expect_err("an executable phony action must be rejected");
    ensure!(
        matches!(
            &direct,
            NinjaGenError::InvalidActionId { id, message }
                if id == "phony" && message == &expected_message
        ),
        "unexpected direct-generation error: {direct:?}"
    );
    let rendered = direct.to_string();
    ensure!(
        rendered.contains("Ninja's built-in rule")
            && rendered.contains("choose a different action key"),
        "the diagnostic must explain the reservation and the remedy: {rendered}"
    );

    let bundle = generate_bundle(&graph).expect_err("bundle generation must reject phony");
    ensure!(
        matches!(
            &bundle,
            NinjaGenError::InvalidActionId { id, message }
                if id == "phony" && message == &expected_message
        ),
        "unexpected bundle-generation error: {bundle:?}"
    );
    Ok(())
}

/// Reject an executable `phony` action even when no edge references it.
///
/// The rule list is built from every executable action, so reachability does
/// not decide whether the colliding declaration is emitted.
#[test]
fn unused_executable_phony_action_identifiers_are_rejected() -> Result<()> {
    let mut graph = graph_with_action_id("used")?;
    graph.actions.insert(
        "phony".into(),
        command_action(StringOrList::String("true".into())),
    );

    let error = generate(&graph).expect_err("unused executable rules are still emitted");
    ensure!(
        matches!(&error, NinjaGenError::InvalidActionId { id, .. } if id == "phony"),
        "unexpected unused-action error: {error:?}"
    );

    let bundle =
        generate_bundle(&graph).expect_err("bundle generation must reject an unused phony key");
    ensure!(
        matches!(&bundle, NinjaGenError::InvalidActionId { id, .. } if id == "phony"),
        "unexpected unused-action bundle error: {bundle:?}"
    );
    Ok(())
}

/// Report a `phony` edge reference without an action as a missing action.
#[test]
fn missing_phony_action_reference_is_reported_as_missing() -> Result<()> {
    let graph = graph_with_actions(&["a"], "phony")?;

    let error =
        generate(&graph).expect_err("an edge referencing an unknown phony action must fail");
    ensure!(
        matches!(&error, NinjaGenError::MissingAction { id, .. } if id == "phony"),
        "unexpected missing-action error: {error:?}"
    );
    Ok(())
}

/// Accept a dependency-only `phony` action, whose edges use the built-in rule.
#[test]
fn dependency_only_phony_action_identifiers_are_accepted() -> Result<()> {
    let graph = dependency_only_phony_graph()?;

    let ninja = generate(&graph)?;
    assert_uses_builtin_phony(&ninja)?;

    let bundle = generate_bundle(&graph)?;
    assert_uses_builtin_phony(bundle.build_file())?;
    Ok(())
}

/// Keep rule-name matching case-sensitive, as Ninja does.
#[test]
fn differently_cased_phony_action_identifiers_are_accepted() -> Result<()> {
    let graph = graph_with_action_id("Phony")?;

    let ninja = generate(&graph)?;
    ensure!(
        ninja.contains("rule Phony\n"),
        "only the exact lowercase name is reserved:\n{ninja}"
    );
    Ok(())
}

/// Reject every character outside Ninja's rule-name grammar from both writers.
#[rstest]
#[case::empty("")]
#[case::space("has space")]
#[case::newline("a\nb")]
#[case::carriage_return("a\rb")]
#[case::nul("a\0b")]
#[case::tab("a\tb")]
#[case::dollar("a$b")]
#[case::colon("a:b")]
#[case::hash("a#b")]
#[case::pipe("a|b")]
#[case::equals("a=b")]
#[case::slash("a/b")]
#[case::non_ascii("café")]
#[case::backtick("a`b")]
fn invalid_action_identifiers_are_rejected(#[case] action_id: &str) -> Result<()> {
    let graph = graph_with_action_id(action_id)?;

    let direct = generate(&graph).expect_err("direct generation must reject invalid identifiers");
    ensure!(
        matches!(&direct, NinjaGenError::InvalidActionId { id, .. } if id == action_id),
        "unexpected direct-generation error for {action_id:?}: {direct:?}"
    );

    let bundle =
        generate_bundle(&graph).expect_err("bundle generation must reject invalid identifiers");
    ensure!(
        matches!(&bundle, NinjaGenError::InvalidActionId { id, .. } if id == action_id),
        "unexpected bundle-generation error for {action_id:?}: {bundle:?}"
    );
    Ok(())
}

/// Escape control characters in the identifier quoted by the diagnostic.
#[test]
fn invalid_action_identifier_diagnostic_stays_on_one_line() -> Result<()> {
    let graph = graph_with_action_id("line\nbreak")?;

    let error = generate(&graph).expect_err("control characters must be rejected");
    let rendered = error.to_string();
    ensure!(
        !rendered.contains('\n'),
        "diagnostic must not span lines: {rendered:?}"
    );
    ensure!(
        rendered.contains("\\n"),
        "diagnostic must use the escaped spelling: {rendered:?}"
    );
    Ok(())
}

/// Validate dependency-only action keys even though they emit no rule.
#[test]
fn dependency_only_action_identifiers_are_validated() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("group\nrule".into(), command_action(StringOrList::Empty));

    let error = generate(&graph).expect_err("dependency-only action keys must be validated");
    ensure!(
        matches!(&error, NinjaGenError::InvalidActionId { id, .. } if id == "group\nrule"),
        "unexpected dependency-only error: {error:?}"
    );
    Ok(())
}

/// Reject a later-sorting invalid key before writing into a prefilled writer.
#[test]
fn generate_into_rejects_invalid_action_id_without_writing() -> Result<()> {
    let graph = graph_with_actions(&["a", "z\nx"], "a")?;
    assert_generate_into_rejects(&graph, "z\nx")
}

/// Reject an executable `phony` key before writing into a prefilled writer.
#[test]
fn generate_into_rejects_executable_phony_without_writing() -> Result<()> {
    let graph = graph_with_action_id("phony")?;
    assert_generate_into_rejects(&graph, "phony")
}

/// Reject an invalid edge reference before reporting the missing action.
#[test]
fn invalid_edge_action_id_precedes_missing_action() -> Result<()> {
    let graph = graph_with_actions(&["a"], "bad\nid")?;
    assert_generate_into_rejects(&graph, "bad\nid")
}

/// Apply the same early rejection to bundle generation.
#[test]
fn generate_bundle_rejects_invalid_action_id_without_output() -> Result<()> {
    let graph = graph_with_actions(&["a", "z\nx"], "a")?;
    assert_generate_bundle_rejects(&graph, "z\nx")
}

/// Reject an invalid edge reference independently in bundle generation.
#[test]
fn generate_bundle_rejects_invalid_edge_action_id() -> Result<()> {
    let graph = graph_with_actions(&["a"], "bad\nid")?;
    assert_generate_bundle_rejects(&graph, "bad\nid")
}

/// Reject invalid identifiers before resolving an explicit shell interpreter.
#[test]
fn explicit_shell_route_rejects_invalid_ids_before_binding() -> Result<()> {
    let graph = graph_with_action_id("bad\nid")?;
    let mut out = String::from(SENTINEL);

    let error = generate_into_with_shell(&graph, &mut out, RecipeShell::PowerShell)
        .expect_err("the explicit-shell route must reject invalid identifiers");
    ensure!(
        matches!(&error, NinjaGenError::InvalidActionId { id, .. } if id == "bad\nid"),
        "unexpected explicit-shell error: {error:?}"
    );
    ensure!(
        out == SENTINEL,
        "validation must run before any output is written: {out:?}"
    );
    Ok(())
}

/// Reject an executable `phony` key on the explicit-shell route.
#[test]
fn explicit_shell_route_rejects_executable_phony_before_binding() -> Result<()> {
    let graph = graph_with_action_id("phony")?;
    let mut out = String::from(SENTINEL);

    let error = generate_into_with_shell(&graph, &mut out, RecipeShell::PowerShell)
        .expect_err("the explicit-shell route must reject an executable phony key");
    ensure!(
        matches!(&error, NinjaGenError::InvalidActionId { id, .. } if id == "phony"),
        "unexpected explicit-shell error: {error:?}"
    );
    ensure!(
        out == SENTINEL,
        "validation must run before any output is written: {out:?}"
    );
    Ok(())
}
