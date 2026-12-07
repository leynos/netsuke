//! Pin the statement shapes an opted-in executable `phony` edge emits.
//!
//! A host-default generation selects PowerShell on Windows, so every POSIX
//! shape here is generated with an explicit `RecipeShell::Posix`. The
//! PowerShell cases name their shell and interpreter instead.

use super::super::RecipeShell;
use super::{
    ActionId, HIDDEN_OUTPUT_VARIABLE, Ninja, Output, action_naming, alias_statement,
    decode_base64_payload, decode_power_shell, hidden_binding, hidden_command_line, hidden_line,
    hidden_output, hidden_output_for, insert_edge, opted_in_graph, power_shell_interpreter,
};
use crate::ast::{CommandIsolation, Recipe, StringOrList};
use crate::ir::{Action, BuildEdge, BuildGraph, DependencyOrder};
use crate::ninja_gen::dyndep::generate_bundle_for_shell;
use crate::ninja_gen::{generate_with_interpreter, generate_with_shell};
use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;

/// The override appears on the hidden statement and never on the public alias.
#[test]
fn the_override_appears_only_on_the_hidden_statement() -> Result<()> {
    let ninja = generate_with_shell(
        &opted_in_graph("cc -o \"$NETSUKE_PHONY_OUT.d\" src/out.c"),
        RecipeShell::Posix,
    )?;
    let hidden = hidden_output(Ninja::new(&ninja))?;
    let expected = format!(
        "  command = {HIDDEN_OUTPUT_VARIABLE}='{hidden}'; export {HIDDEN_OUTPUT_VARIABLE}; cc -o \"$$NETSUKE_PHONY_OUT.d\" src/out.c"
    );
    ensure!(
        ninja.contains(&expected),
        "the hidden statement must carry the prelude and the recipe:\n{ninja}"
    );
    let alias_statements = alias_statement(Ninja::new(&ninja))?;
    ensure!(
        alias_statements
            .iter()
            .all(|line| !line.contains("command")),
        "the alias must stay a bare phony statement: {alias_statements:?}"
    );
    Ok(())
}

/// The rule keeps the plain recipe, so it stays shared by every edge.
#[test]
fn the_rule_keeps_the_plain_recipe() -> Result<()> {
    let ninja = generate_with_shell(&opted_in_graph("echo hi"), RecipeShell::Posix)?;
    ensure!(
        ninja.contains("rule publish\n  command = echo hi\n"),
        "the rule must not carry a per-edge prelude:\n{ninja}"
    );
    ensure!(
        ninja.matches("command = echo hi").count() == 1,
        "only the rule may name the plain recipe:\n{ninja}"
    );
    Ok(())
}

/// An action that does not opt in keeps its previous bytes.
#[test]
fn an_action_without_the_opt_in_emits_no_override() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", false));
    insert_edge(&mut graph, ActionId("publish"), Output("result.txt"), true);
    let ninja = generate_with_shell(&graph, RecipeShell::Posix)?;
    ensure!(
        !ninja.contains(HIDDEN_OUTPUT_VARIABLE),
        "an action that does not opt in must not mention the variable:\n{ninja}"
    );
    ensure!(
        ninja.matches("  command =").count() == 1,
        "only the rule may carry a command:\n{ninja}"
    );
    Ok(())
}

/// The emitted bytes depend only on the graph, so two generations agree.
#[test]
fn generation_is_byte_identical_across_calls() -> Result<()> {
    let graph = opted_in_graph("echo hi");
    let first = generate_with_shell(&graph, RecipeShell::Posix)?;
    ensure!(
        first == generate_with_shell(&graph, RecipeShell::Posix)?,
        "the same graph must generate the same bytes"
    );
    let bundle = generate_bundle_for_shell(&graph, RecipeShell::Posix)?;
    ensure!(
        bundle.build_file() == first,
        "the bundle writer must agree with the string writer"
    );
    Ok(())
}

/// A PowerShell override decodes to a script that assigns the variable first.
#[test]
fn the_power_shell_override_decodes_to_the_prelude_then_the_recipe() -> Result<()> {
    let graph = opted_in_graph("Write-Output done");
    let executable = power_shell_interpreter();
    let ninja = generate_with_interpreter(&graph, RecipeShell::PowerShell, &executable)?;
    let hidden = hidden_output(Ninja::new(&ninja))?;
    let command = hidden_command_line(Ninja::new(&ninja))?;
    let payload = command
        .split_once("command = ")
        .map(|(_, payload)| payload)
        .context("the command binding must carry its payload")?;
    let script = decode_power_shell(payload)?;
    let expected = format!("$env:{HIDDEN_OUTPUT_VARIABLE} = '{hidden}'\nWrite-Output done");
    ensure!(
        script.contains(&expected),
        "the decoded script must assign the variable before the recipe:\n{script}"
    );
    Ok(())
}

/// An oversized PowerShell override names its response file literally.
#[test]
fn an_oversized_power_shell_override_spells_its_response_file() -> Result<()> {
    let long_recipe = format!("Write-Output '{}'", "x".repeat(40_000));
    let graph = opted_in_graph(&long_recipe);
    let executable = power_shell_interpreter();
    let ninja = generate_with_interpreter(&graph, RecipeShell::PowerShell, &executable)?;
    let hidden = hidden_output(Ninja::new(&ninja))?;
    let response_file = format!("{hidden}.netsuke-publish.ps1");
    ensure!(
        ninja.contains(&format!("  rspfile = {response_file}\n")),
        "the override must declare its literal response file:\n{}",
        hidden_line(Ninja::new(&ninja))?
    );
    ensure!(
        ninja.contains(&format!("  command = \"{}\" -NoLogo", executable.as_path()))
            && ninja.contains(&format!("-File \"{response_file}\"")),
        "the override command must start the literal response file:\n{}",
        hidden_line(Ninja::new(&ninja))?
    );
    ensure!(
        ninja.contains("  rspfile_content = $$netsukePayload = '"),
        "the override must carry its own response-file content"
    );
    ensure!(
        ninja.contains("  rspfile = $out.netsuke-publish.ps1"),
        "the rule must keep the Ninja-variable response file:\n{ninja}"
    );
    Ok(())
}

/// An isolated PowerShell list carries the prelude and a literal response file.
///
/// An isolated list is the one recipe shape that selects a different renderer,
/// so it exercises the `(isolated, literal)` branch of the dispatch. The list is
/// oversized, which forces the response-file transport, and the command must
/// name that file by path: substituting the rule's `$rspfile` reference there
/// would leave an edge-level binding that Ninja cannot expand.
#[test]
fn an_isolated_power_shell_list_spells_a_literal_response_file() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph.actions.insert(
        "publish".to_owned(),
        Action {
            recipe: Recipe::Command {
                // Each entry must stay under the isolated child's command-line
                // limit, while their combined parent script is far past it, so
                // the transport falls back to a response file.
                command: StringOrList::List(
                    (0..8)
                        .map(|index| format!("Write-Output '{index}{}'", "x".repeat(10_000)))
                        .collect(),
                ),
                isolation: CommandIsolation::Isolated,
            },
            description: None,
            depfile: Some("deps.d".to_owned()),
            deps_format: None,
            pool: None,
            restat: false,
            names_hidden_output: true,
        },
    );
    insert_edge(&mut graph, ActionId("publish"), Output("result.txt"), true);
    graph.default_targets.push(Utf8PathBuf::from("result.txt"));

    let executable = power_shell_interpreter();
    let ninja = generate_with_interpreter(&graph, RecipeShell::PowerShell, &executable)?;
    let hidden = hidden_output(Ninja::new(&ninja))?;
    let command = hidden_command_line(Ninja::new(&ninja))?;
    let response_file = format!("{hidden}.netsuke-publish.ps1");
    ensure!(
        command.contains(&format!("-File \"{response_file}\"")),
        "the isolated override must name its response file literally, not through the \
         rule's $rspfile reference: {command}"
    );
    ensure!(
        ninja.contains("  rspfile = $out.netsuke-publish.ps1"),
        "the rule must keep its own response-file reference:\n{ninja}"
    );
    let content = hidden_binding(Ninja::new(&ninja), "rspfile_content")?;
    let payload = content
        .split_once("netsukePayload = '")
        .and_then(|(_, rest)| rest.split_once("';"))
        .map(|(payload, _)| payload)
        .context("the response file must carry a Base64 payload")?;
    let parent = decode_base64_payload(payload)?;
    let expected = format!("$env:{HIDDEN_OUTPUT_VARIABLE} = '{hidden}'");
    let prelude = parent
        .find(&expected)
        .with_context(|| format!("the isolated parent script must set the variable:\n{parent}"))?;
    let child_launch = parent.find("$netsukeChildExecutable").with_context(|| {
        format!("the fixture must reach the isolated child launcher:\n{parent}")
    })?;
    ensure!(
        prelude < child_launch,
        "the parent must set the variable before it launches any child:\n{parent}"
    );
    Ok(())
}

/// A PowerShell override that fits clears response-file bindings from the rule.
#[test]
fn a_direct_power_shell_override_clears_the_rule_response_file() -> Result<()> {
    let graph = opted_in_graph("Write-Output done");
    let executable = power_shell_interpreter();
    let ninja = generate_with_interpreter(&graph, RecipeShell::PowerShell, &executable)?;
    ensure!(
        ninja.contains("  rspfile =\n  rspfile_content =\n"),
        "a direct override must clear inherited response-file bindings:\n{}",
        hidden_line(Ninja::new(&ninja))?
    );
    Ok(())
}

/// A staged serial bundle renders the override on its hidden statement.
#[test]
fn a_staged_serial_bundle_carries_the_override() -> Result<()> {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming("echo hi", true));
    for dependency in ["first", "second"] {
        graph
            .actions
            .insert(dependency.to_owned(), action_naming("echo dep", false));
        insert_edge(&mut graph, ActionId(dependency), Output(dependency), true);
    }
    graph
        .insert_edge(BuildEdge {
            action_id: "publish".to_owned(),
            inputs: Vec::new(),
            implicit_deps: vec![Utf8PathBuf::from("first"), Utf8PathBuf::from("second")],
            dependency_order: DependencyOrder::Serial,
            explicit_outputs: vec![Utf8PathBuf::from("result.txt")],
            implicit_outputs: Vec::new(),
            order_only_deps: Vec::new(),
            progress_label: None,
            phony: true,
            always: false,
            output_visibility: crate::ir::EdgeOutputVisibility::default(),
        })
        .expect("fixture outputs are unique");
    graph.default_targets.push(Utf8PathBuf::from("result.txt"));
    let bundle = generate_bundle_for_shell(&graph, RecipeShell::Posix)?;
    let text = bundle.build_file();
    let hidden = hidden_output_for(Ninja::new(text), ActionId("publish"))?;
    ensure!(
        text.contains(&format!(
            "  command = {HIDDEN_OUTPUT_VARIABLE}='{hidden}'; export {HIDDEN_OUTPUT_VARIABLE}; echo hi"
        )),
        "a staged serial edge must carry its override on the hidden statement:\n{text}"
    );
    ensure!(
        !bundle.dyndep_files().is_empty(),
        "the fixture must need staged sidecars"
    );
    Ok(())
}

/// Literal recipe dollars stay literal inside the override.
#[test]
fn literal_dollars_stay_literal_in_the_override() -> Result<()> {
    let ninja = generate_with_shell(
        &opted_in_graph("printf '%s' \"$out\" \"$NETSUKE_PHONY_OUT\""),
        RecipeShell::Posix,
    )?;
    let command = hidden_command_line(Ninja::new(&ninja))?;
    ensure!(
        command.contains("$$out") && command.contains("$$NETSUKE_PHONY_OUT"),
        "the override must double both recipe dollars for Ninja: {command}"
    );
    // The rule's own command carries them too, so the whole-manifest check
    // above would pass while the override emitted them wrongly.
    ensure!(
        ninja.matches("$$NETSUKE_PHONY_OUT").count() == 2,
        "the rule and the override must each double the variable: \n{ninja}"
    );
    Ok(())
}
