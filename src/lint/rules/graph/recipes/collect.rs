//! Resolve one recipe's shell text and delegated rules.
//!
//! Lowering resolves one hop of rule delegation, so an action can still hold
//! `rule: <name>` when the referenced rule itself delegates. This walk resolves
//! the names through a prebuilt index, counts its work for the scan budget, and
//! stops a delegation cycle from re-entering a rule it has already read.

use std::collections::{BTreeSet, HashMap};

use crate::ast::{Recipe, Rule, StringOrList};

use super::RecipeSource;

/// Resolved shell texts and the collection work the walk performed.
pub(super) struct ResolvedTexts<'graph> {
    /// The recipe's non-empty shell texts.
    pub(super) texts: Vec<&'graph str>,
    /// Command and script entries plus delegated-rule visits.
    pub(super) entries: usize,
}

/// Collect the shell text of the action an edge refers to.
pub(super) fn recipe_texts<'graph>(
    source: &RecipeSource<'graph>,
    rules: &HashMap<&'graph str, &'graph Rule>,
) -> ResolvedTexts<'graph> {
    let Some(action) = source.graph.actions.get(source.action_id) else {
        return ResolvedTexts {
            texts: Vec::new(),
            entries: 0,
        };
    };
    let mut collector = Collector::new(rules);
    collector.collect(&action.recipe);
    // The work count is taken before empty command-list entries are dropped,
    // because collecting and filtering them is work the budget must charge.
    let entries = collector.work;
    let mut texts = collector.texts;
    texts.retain(|text| !text.is_empty());
    ResolvedTexts { texts, entries }
}

/// Walker that resolves one recipe's shell texts and counts its work.
///
/// Lowering resolves one hop of rule delegation, so an action can still hold
/// `rule: <name>` when the referenced rule itself delegates. The names are
/// resolved through the prebuilt rule index, and `visited` stops a delegation
/// cycle from re-entering a rule it has already read.
struct Collector<'rules, 'graph> {
    /// Rule definitions indexed by name for O(1) delegation lookups.
    rules: &'rules HashMap<&'graph str, &'graph Rule>,
    /// Delegated rule names already read, so a cycle terminates.
    visited: BTreeSet<&'graph str>,
    /// The recipe's shell texts in walk order.
    pub(super) texts: Vec<&'graph str>,
    /// Collection work: command and script entries plus delegated-rule visits.
    work: usize,
}

impl<'rules, 'graph> Collector<'rules, 'graph> {
    /// Start a walk over `rules`.
    fn new(rules: &'rules HashMap<&'graph str, &'graph Rule>) -> Self {
        Self {
            rules,
            visited: BTreeSet::new(),
            texts: Vec::new(),
            work: 0,
        }
    }

    /// Append `recipe`'s shell text, following delegated rules.
    fn collect(&mut self, recipe: &'graph Recipe) {
        match recipe {
            Recipe::Command { command, .. } => {
                let entries = collect_command_texts(command, &mut self.texts);
                self.work = self.work.saturating_add(entries);
            }
            Recipe::Script { script } => {
                self.texts.push(script);
                self.work = self.work.saturating_add(1);
            }
            Recipe::Rule { rule } => {
                for name in rule_names(rule) {
                    self.work = self.work.saturating_add(1);
                    let Some(referenced) = self.rules.get(name.as_str()) else {
                        continue;
                    };
                    if self.visited.insert(referenced.name.as_str()) {
                        self.collect(&referenced.recipe);
                    }
                }
            }
        }
    }
}

/// Append a command's scalar or list entries to `texts`, reporting how many.
fn collect_command_texts<'graph>(
    command: &'graph StringOrList,
    texts: &mut Vec<&'graph str>,
) -> usize {
    match command {
        StringOrList::Empty => 0,
        StringOrList::String(text) => {
            texts.push(text);
            1
        }
        StringOrList::List(items) => {
            texts.extend(items.iter().map(String::as_str));
            items.len()
        }
    }
}

/// Borrow the rule names a delegating recipe refers to.
const fn rule_names(rule: &StringOrList) -> &[String] {
    match rule {
        StringOrList::Empty => &[],
        StringOrList::String(name) => std::slice::from_ref(name),
        StringOrList::List(items) => items.as_slice(),
    }
}
