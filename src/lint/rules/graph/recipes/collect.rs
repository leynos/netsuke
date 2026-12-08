//! Resolve one recipe's shell text and delegated rules.
//!
//! Lowering resolves one hop of rule delegation, so an action can still hold
//! `rule: <name>` when the referenced rule itself delegates. This walk resolves
//! the names through a prebuilt index, charges the budget before each lookup,
//! and stops a delegation cycle from re-entering a rule it has already read.

use std::collections::{BTreeSet, HashMap};

use crate::ast::{Recipe, Rule, StringOrList};

use super::{Budget, RecipeSource};

/// Resolved shell texts and whether collection stopped for the budget.
pub(super) struct ResolvedTexts<'graph> {
    /// The recipe's non-empty shell texts.
    pub(super) texts: Vec<&'graph str>,
    /// Whether a collection charge was refused before the walk finished.
    pub(super) refused: bool,
    /// Rule-index lookups the walk performed, for budget tests.
    #[cfg(test)]
    pub(super) lookups: usize,
}

/// Collect the shell text of the action an edge refers to.
///
/// Every command entry, script, and delegated-rule name is charged before its
/// work runs, so a refusal stops the walk rather than completing it for free.
pub(super) fn recipe_texts<'graph>(
    source: &RecipeSource<'graph>,
    rules: &HashMap<&'graph str, &'graph Rule>,
    budget: &mut Budget,
) -> ResolvedTexts<'graph> {
    let Some(action) = source.graph.actions.get(source.action_id) else {
        return ResolvedTexts {
            texts: Vec::new(),
            refused: false,
            #[cfg(test)]
            lookups: 0,
        };
    };
    let mut collector = Collector::new(rules, budget);
    collector.collect(&action.recipe);
    let mut texts = collector.texts;
    texts.retain(|text| !text.is_empty());
    ResolvedTexts {
        texts,
        refused: collector.refused,
        #[cfg(test)]
        lookups: collector.lookups,
    }
}

/// Walker that resolves one recipe's shell texts before charging for them.
struct Collector<'rules, 'graph, 'budget> {
    /// Rule definitions indexed by name for constant-time delegation lookups.
    rules: &'rules HashMap<&'graph str, &'graph Rule>,
    /// The cumulative budget the walk charges before each step.
    budget: &'budget mut Budget,
    /// Delegated rule names already read, so a cycle terminates.
    visited: BTreeSet<&'graph str>,
    /// The recipe's shell texts in walk order.
    texts: Vec<&'graph str>,
    /// Whether a charge was refused, ending the walk.
    refused: bool,
    /// Rule-index lookups the walk performed, for budget tests.
    #[cfg(test)]
    lookups: usize,
}

impl<'rules, 'graph, 'budget> Collector<'rules, 'graph, 'budget> {
    /// Start a walk over `rules`, charging `budget`.
    const fn new(
        rules: &'rules HashMap<&'graph str, &'graph Rule>,
        budget: &'budget mut Budget,
    ) -> Self {
        Self {
            rules,
            budget,
            visited: BTreeSet::new(),
            texts: Vec::new(),
            refused: false,
            #[cfg(test)]
            lookups: 0,
        }
    }

    /// Append `recipe`'s shell text, following delegated rules iteratively.
    ///
    /// The walk uses an explicit pending stack so a deep delegation chain
    /// cannot exhaust the process stack before the budget refuses it.
    fn collect(&mut self, recipe: &'graph Recipe) {
        let mut pending = vec![recipe];
        while let Some(current) = pending.pop() {
            if self.refused {
                break;
            }
            match current {
                Recipe::Command { command, .. } => self.collect_command(command),
                Recipe::Script { script } => self.collect_script(script),
                Recipe::Rule { rule } => self.collect_rule(rule, &mut pending),
            }
        }
    }

    /// Charge for a command's entries, then append them.
    fn collect_command(&mut self, command: &'graph StringOrList) {
        if !self.budget.charge(command_cost(command)) {
            self.refused = true;
            return;
        }
        collect_command_texts(command, &mut self.texts);
    }

    /// Charge for a script, then append it.
    fn collect_script(&mut self, script: &'graph str) {
        if !self.budget.charge(1) {
            self.refused = true;
            return;
        }
        self.texts.push(script);
    }

    /// Charge for and queue each rule name a delegation refers to.
    fn collect_rule(&mut self, rule: &'graph StringOrList, pending: &mut Vec<&'graph Recipe>) {
        for name in rule_names(rule) {
            if !self.visit(name, pending) {
                return;
            }
        }
    }

    /// Charge for `name`'s lookup, then queue the rule it names.
    ///
    /// The charge includes the name's bytes because the hash-map lookup hashes
    /// them, so a long name cannot escape the budget through repetition.
    fn visit(&mut self, name: &str, pending: &mut Vec<&'graph Recipe>) -> bool {
        if !self.budget.charge(name.len().saturating_add(1)) {
            self.refused = true;
            return false;
        }
        #[cfg(test)]
        {
            self.lookups = self.lookups.saturating_add(1);
        }
        let Some(referenced) = self.rules.get(name) else {
            return true;
        };
        if self.visited.insert(referenced.name.as_str()) {
            pending.push(&referenced.recipe);
        }
        true
    }
}

/// Report the collection work a command's entries cost.
const fn command_cost(command: &StringOrList) -> usize {
    match command {
        StringOrList::Empty => 0,
        StringOrList::String(_) => 1,
        StringOrList::List(items) => items.len(),
    }
}

/// Append a command's scalar or list entries to `texts`.
fn collect_command_texts<'graph>(command: &'graph StringOrList, texts: &mut Vec<&'graph str>) {
    match command {
        StringOrList::Empty => {}
        StringOrList::String(text) => texts.push(text),
        StringOrList::List(items) => texts.extend(items.iter().map(String::as_str)),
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
