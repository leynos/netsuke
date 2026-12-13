//! Work budget for directory-rule classification.
//!
//! The budget is derived from the manifest's rule section so a correct pass
//! always completes, while a traversal that repeats work still terminates.
//! The classifier reports exhaustion to its caller, which owns the fallback.

use crate::ast::{Recipe, Rule, StringOrList};

/// Derive the work budget for a rule section from its size.
///
/// Each declaration is indexed and then scanned once, and every delegation
/// entry is inspected once when its edge is collected and at most once more
/// when propagation follows it. Two units per declaration and two per entry
/// cover that work, so a correct pass is never truncated; a traversal that
/// repeats work still exceeds the limit.
pub(super) fn budget_for(rules: &[Rule]) -> usize {
    let entries = rules
        .iter()
        .map(|rule| delegation_entries(&rule.recipe))
        .fold(0usize, usize::saturating_add);
    rules
        .len()
        .saturating_mul(2)
        .saturating_add(entries.saturating_mul(2))
}

/// Count the delegation entries a recipe contributes to the rule graph.
const fn delegation_entries(recipe: &Recipe) -> usize {
    match recipe {
        Recipe::Rule { rule } => match rule {
            StringOrList::Empty => 0,
            StringOrList::String(_) => 1,
            StringOrList::List(names) => names.len(),
        },
        Recipe::Command { .. } | Recipe::Script { .. } => 0,
    }
}

/// Remaining classification work, counted in inspected items.
pub(super) struct WorkBudget {
    /// Total items the pass is allowed to inspect.
    limit: usize,
    /// Items the pass may still inspect.
    remaining: usize,
}

impl WorkBudget {
    /// Start a pass that may inspect `limit` items.
    pub(super) const fn new(limit: usize) -> Self {
        Self {
            limit,
            remaining: limit,
        }
    }

    /// Report the total work the pass was allowed.
    pub(super) const fn limit(&self) -> usize {
        self.limit
    }

    /// Claim one item, reporting whether the budget allowed it.
    pub(super) const fn spend(&mut self) -> bool {
        let Some(remaining) = self.remaining.checked_sub(1) else {
            return false;
        };
        self.remaining = remaining;
        true
    }
}
