//! Generation checks for depfiles on a lowered `phony` statement.
//!
//! The hidden statement names a path the recipe cannot write, so a depfile the
//! recipe writes against its declared output would be refused by Makefile-style
//! loading. These cases pin the translation into Ninja's dependency log, the
//! cases that keep Makefile-style loading, and the refusals that protect the
//! depfile and its recorded inputs.

use camino::Utf8PathBuf;
use netsuke::ir::Action;
use netsuke::ninja_gen::{NinjaGenError, RecipeShell, generate_with_shell};
use rstest::rstest;

use super::{command_action, edge, generate_posix, graph_of, hidden_output, statement};

/// Verify a recipe-written depfile is translated on the hidden statement.
///
/// The recipe can only name its declared output, and the hidden statement
/// names a path it cannot write, so Makefile-style loading would refuse the
/// depfile. The hidden statement therefore carries `deps = gcc` to record the
/// depfile's inputs in Ninja's dependency log; an action that binds `deps`
/// itself keeps that binding on its rule and gets no statement-level override.
#[rstest]
#[case::unbound_is_translated(None)]
#[case::explicit_is_left_to_the_rule(Some("gcc"))]
fn hidden_statement_translates_a_recipe_written_depfile(#[case] deps_format: Option<&str>) {
    let action = Action {
        depfile: Some("deps.d".to_owned()),
        deps_format: deps_format.map(str::to_owned),
        ..command_action("true", false)
    };
    let graph = graph_of(action, edge("a", "out", true, false));
    let ninja = generate_posix(&graph);
    let hidden = hidden_output(&ninja);
    let block = statement(&ninja, &format!("build {hidden}: "));

    if deps_format.is_none() {
        assert!(
            block.lines().any(|line| line.trim_end() == "  deps = gcc"),
            "an unbound depfile must be translated on the hidden statement: {block}"
        );
    } else {
        assert!(
            !block
                .lines()
                .any(|line| line.trim_start().starts_with("deps =")),
            "an explicit deps binding must stay on the rule: {block}"
        );
        assert!(
            ninja.contains("  deps = gcc\n"),
            "the rule must keep its own deps binding: {ninja}"
        );
    }
}

/// Verify a plain edge keeps Makefile-style depfile loading.
///
/// Its statement names the declared output, so a depfile the recipe writes
/// against that name already matches and needs no translation.
#[rstest]
fn a_plain_edge_keeps_makefile_style_depfile_loading() {
    let action = Action {
        depfile: Some("deps.d".to_owned()),
        deps_format: None,
        ..command_action("true", false)
    };
    let graph = graph_of(action, edge("a", "out", false, false));
    let ninja = generate_posix(&graph);
    let block = statement(&ninja, "build out: ");

    assert!(
        !block
            .lines()
            .any(|line| line.trim_start().starts_with("deps =")),
        "a plain edge must not gain a deps binding: {block}"
    );
}

/// Verify an empty depfile binding is not translated.
///
/// Ninja refuses `deps = gcc` without a depfile path, so an empty binding must
/// keep its previous meaning of "no depfile" rather than gain a translation.
#[rstest]
fn an_empty_depfile_binding_is_not_translated() {
    let action = Action {
        depfile: Some(String::new()),
        deps_format: None,
        ..command_action("true", false)
    };
    let graph = graph_of(action, edge("a", "out", true, false));
    let ninja = generate_posix(&graph);
    let hidden = hidden_output(&ninja);
    let block = statement(&ninja, &format!("build {hidden}: "));

    assert!(
        !block
            .lines()
            .any(|line| line.trim_start().starts_with("deps =")),
        "an empty depfile binding must not be translated: {block}"
    );
}

/// Verify a translated depfile that is also an output is refused.
///
/// Ninja deletes the depfile once `deps = gcc` records it, so an edge that
/// declares the same path as an output would hand its dependants a file the
/// build removes.
#[rstest]
fn a_translated_depfile_declared_as_an_output_is_refused() {
    let action = Action {
        depfile: Some("deps.d".to_owned()),
        deps_format: None,
        ..command_action("true", false)
    };
    let mut phantom_output = edge("a", "out", true, false);
    phantom_output
        .implicit_outputs
        .push(Utf8PathBuf::from("deps.d"));
    let graph = graph_of(action, phantom_output);

    let error = generate_with_shell(&graph, RecipeShell::Posix)
        .expect_err("a translated depfile that is also an output must be refused");
    assert!(
        matches!(
            error,
            NinjaGenError::DepfileDeclaredAsOutput { ref depfile, .. } if depfile == "deps.d"
        ),
        "the error must name the conflicting depfile, got {error:?}"
    );
}

/// Verify an empty `deps` format counts as no binding.
///
/// `named_action` renders `Some("")` as an empty `deps =` binding, which Ninja
/// treats as absent, so a recipe-written depfile still needs the translation.
#[rstest]
fn an_empty_deps_format_is_translated() {
    let action = Action {
        depfile: Some("deps.d".to_owned()),
        deps_format: Some(String::new()),
        ..command_action("true", false)
    };
    let graph = graph_of(action, edge("a", "out", true, false));
    let ninja = generate_posix(&graph);
    let hidden = hidden_output(&ninja);
    let block = statement(&ninja, &format!("build {hidden}: "));

    assert!(
        block.lines().any(|line| line.trim_end() == "  deps = gcc"),
        "an empty deps format must be translated like no binding: {block}"
    );
}
