//! Reducing a loaded manifest's AST to the selection model.
//!
//! This reads the manifest's own surface rather than the IR, and replaces each
//! recipe's *text* with an identifier derived from its position. The model then
//! distinguishes bodies without depending on command text, which is what lets
//! it stay independent of the implementation it corroborates.

use netsuke::ast::{NetsukeManifest, Recipe, StringOrList};

use super::{Body, Choice, ModelEntry, ModelManifest, ModelRule};

impl ModelManifest {
    /// Build the model of a loaded manifest.
    #[must_use]
    pub fn from_manifest(manifest: &NetsukeManifest) -> Self {
        Self {
            rules: manifest
                .rules
                .iter()
                .enumerate()
                .map(|(index, rule)| ModelRule {
                    name: rule.name.clone(),
                    body: body_of(&rule.recipe, index),
                    description: rule.description.clone(),
                })
                .collect(),
            actions: manifest
                .actions
                .iter()
                .enumerate()
                .map(|(index, entry)| entry_of(entry, index))
                .collect(),
            targets: manifest
                .targets
                .iter()
                .enumerate()
                .map(|(index, entry)| entry_of(entry, index + manifest.actions.len()))
                .collect(),
        }
    }
}

/// The body of one rule, reducing its recipe to what selection depends on.
fn body_of(recipe: &Recipe, index: usize) -> Body {
    match recipe {
        Recipe::Command { command, .. } if command_is_dependency_only(command) => {
            Body::Exec(format!("dep-only-{index}"))
        }
        Recipe::Command { .. } | Recipe::Script { .. } => Body::Exec(format!("exec-{index}")),
        Recipe::Rule { rule } => Body::Deleg(names_of(rule)),
    }
}

/// The choice of one action or target.
fn entry_of(entry: &netsuke::ast::Target, index: usize) -> ModelEntry {
    ModelEntry {
        outputs: names_of(&entry.name),
        choice: match &entry.recipe {
            Recipe::Command { command, .. } if command_is_dependency_only(command) => {
                Choice::DependencyOnly
            }
            Recipe::Command { .. } | Recipe::Script { .. } => {
                Choice::Inline(format!("inline-{index}"))
            }
            Recipe::Rule { rule } => Choice::Names(names_of(rule)),
        },
        prereqs: entry
            .sources
            .map_each(ToOwned::to_owned)
            .into_iter()
            .chain(entry.deps.map_each(ToOwned::to_owned))
            .chain(entry.order_only_deps.map_each(ToOwned::to_owned))
            .collect(),
    }
}

/// Whether a command is the dependency-only marker.
///
/// The marker is only the absent value; a scalar empty string is a real, if
/// blank, command.
fn command_is_dependency_only(command: &StringOrList) -> bool {
    matches!(command, StringOrList::Empty)
}

/// The names a string-or-list carries.
fn names_of(items: &StringOrList) -> Vec<String> {
    items.map_each(ToOwned::to_owned)
}
