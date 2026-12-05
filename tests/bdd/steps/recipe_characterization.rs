//! Step definitions for the recipe and declaration characterization scenarios.
//!
//! These steps read the lowered graph that the existing IR steps built and
//! assert what one named output runs. They exist so the characterization corpus
//! is also exercised through the behavioural boundary, beside the file-driven
//! integration suite, and so a scenario states the *contract* rather than the
//! graph's internal shape.
//!
//! The graph is read through `Action.recipe`, which task 26.2.1 will retype;
//! this module is the behavioural suite's one such reader, and the integration
//! crate has its own (`C-12`).

use crate::bdd::fixtures::{RefCellOptionExt, TestWorld};
use anyhow::{Context, Result, anyhow, ensure};
use netsuke::ast::{CommandIsolation, Recipe, StringOrList};
use rstest_bdd_macros::then;

/// The recipe of the action behind the edge that produces `target`.
///
/// # Errors
///
/// Returns an error when no graph was built, no edge produces the output, or
/// the edge names an action the graph does not hold.
fn recipe_for(world: &TestWorld, target: &str) -> Result<Recipe> {
    let graph = world
        .build_graph
        .with_ref(std::clone::Clone::clone)
        .context("build graph should be available")?;
    let edge = graph
        .edges()
        .find(|edge| edge.explicit_outputs.iter().any(|output| output == target))
        .ok_or_else(|| anyhow!("no edge produces the output {target}"))?;
    let action = graph
        .actions
        .get(&edge.action_id)
        .ok_or_else(|| anyhow!("edge for {target} names a missing action"))?;
    Ok(action.recipe.clone())
}

/// Assert that a named output runs one scalar command.
///
/// # Errors
///
/// Returns an error when the recipe is not a scalar command or the text
/// differs.
#[then("the IR recipe for {target:string} is the command {command:string}")]
fn ir_recipe_is_command(world: &TestWorld, target: &str, command: &str) -> Result<()> {
    match recipe_for(world, target)? {
        Recipe::Command {
            command: actual, ..
        } => {
            let text = actual.as_single().context("expected a scalar command")?;
            ensure!(
                text == command,
                "expected the output {target} to run {command:?}, found {text:?}"
            );
            Ok(())
        }
        other => Err(anyhow!(
            "expected the output {target} to run a command, found {other:?}"
        )),
    }
}

/// Assert that a named output runs an unresolved rule reference.
///
/// # Errors
///
/// Returns an error when the recipe is not a rule reference or names a
/// different rule.
#[then("the IR recipe for {target:string} is an unresolved reference to rule {rule:string}")]
fn ir_recipe_is_unresolved(world: &TestWorld, target: &str, rule: &str) -> Result<()> {
    match recipe_for(world, target)? {
        Recipe::Rule { rule: names } => {
            let actual = names.as_single().context("expected a single rule name")?;
            ensure!(
                actual == rule,
                "expected the output {target} to reference {rule:?}, found {actual:?}"
            );
            Ok(())
        }
        other => Err(anyhow!(
            "expected the output {target} to reference a rule, found {other:?}"
        )),
    }
}

/// Assert that a named output is dependency-only.
///
/// # Errors
///
/// Returns an error when the output runs an executable recipe.
#[then("the IR recipe for {target:string} is dependency-only")]
fn ir_recipe_is_dependency_only(world: &TestWorld, target: &str) -> Result<()> {
    // The dependency-only marker is the absent value; a scalar empty string is
    // a real, if blank, command. Matching the variant directly states that
    // without needing the crate-private predicate.
    match recipe_for(world, target)? {
        Recipe::Command {
            command: StringOrList::Empty,
            isolation: CommandIsolation::Shared,
        } => Ok(()),
        other => Err(anyhow!(
            "expected the output {target} to be dependency-only, found {other:?}"
        )),
    }
}
