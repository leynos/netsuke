//! Memoized classification of named rules that create directories.
//!
//! `directory-dep-not-order-only` checks a target's recipe from the expanded
//! manifest, and a recipe may select a named rule rather than spell a command.
//! A selected rule may itself delegate to further rules, so deciding whether
//! the target creates a directory means following the manifest's delegation
//! graph rather than reading one recipe.
//!
//! A rule resolves to a directory when any path through its delegation edges
//! reaches a recipe whose every command is `mkdir` (a *seed*). This module
//! scans each named rule and each delegation entry once, then propagates
//! directories backwards from the seeds over reverse edges. A rule is positive
//! as soon as one branch reaches a seed; a negative answer is final only after
//! propagation drains, because any unvisited branch could still reach a seed.
//! A shared subgraph is therefore classified once no matter how many paths
//! enter it, and the pass is bounded by the size of the manifest's rule
//! section rather than by the number of paths through it.
//!
//! Propagation is iterative, so delegation depth consumes heap queue entries
//! rather than stack frames. Cycles need no special case: a rule already in
//! the set is not queued again, and a cycle that reaches no seed contributes
//! nothing.
//!
//! The pass spends a bounded work budget. Exhaustion stops classification and
//! returns the positive rules found so far; truncation can omit findings for
//! directory targets but cannot report a directory the full pass would reject.

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{Recipe, Rule, StringOrList};

use crate::lint::rules::shellscan;

use super::scan_counter;

/// Upper bound on classification work for one manifest, in inspected items.
///
/// The bound covers one claim per named rule, per delegation entry, and per
/// reverse edge propagated. A correct pass spends at most
/// `rules + 2 * delegation entries` units, so this limit is reachable only by
/// a rule section with an unusually large number of declarations and
/// delegation entries. It exists so that a future change which reintroduces
/// repeated traversal still terminates in bounded time.
const MAX_CLASSIFICATION_WORK: usize = 1_000_000;

/// Completed directory classification for every named rule in a manifest.
pub(super) struct DirectoryRules<'a> {
    /// Names of rules whose recipe resolves to a directory.
    directories: BTreeSet<&'a str>,
}

impl<'a> DirectoryRules<'a> {
    /// Classify every named rule in one iterative pass.
    ///
    /// Later declarations win over earlier declarations of the same name, as
    /// they do in lowering and in the rest of the linter.
    pub(super) fn classify(rules: &'a [Rule]) -> Self {
        Self::classify_with_budget(rules, MAX_CLASSIFICATION_WORK)
    }

    /// Classify every named rule with an explicit work budget.
    ///
    /// Tests use this seam to force exhaustion without building a manifest
    /// large enough to reach `MAX_CLASSIFICATION_WORK`.
    pub(super) fn classify_with_budget(rules: &'a [Rule], budget: usize) -> Self {
        scan_counter::reset();
        RuleGraph::new(rules, budget).classify()
    }

    /// Report whether `recipe` creates a directory.
    pub(super) fn creates_directory(&self, recipe: &Recipe) -> bool {
        match recipe {
            Recipe::Rule { rule } => any_named_rule_is_directory(rule, &self.directories),
            Recipe::Command { .. } | Recipe::Script { .. } => recipe_creates_directory(recipe),
        }
    }
}

/// Scan state for one classification pass.
struct RuleGraph<'a> {
    /// Named rules, the last declaration winning a duplicate name.
    recipes: BTreeMap<&'a str, &'a Recipe>,
    /// Reverse delegation edges, keyed by the delegate name.
    delegators: BTreeMap<&'a str, Vec<&'a str>>,
    /// Rules whose own recipe creates a directory.
    directories: BTreeSet<&'a str>,
    /// Remaining work the pass may spend.
    work: WorkBudget,
}

impl<'a> RuleGraph<'a> {
    /// Build the pass state for `rules` under `budget`.
    fn new(rules: &'a [Rule], budget: usize) -> Self {
        Self {
            recipes: rules
                .iter()
                .map(|rule| (rule.name.as_str(), &rule.recipe))
                .collect(),
            delegators: BTreeMap::new(),
            directories: BTreeSet::new(),
            work: WorkBudget::new(budget),
        }
    }

    /// Run the pass to completion, or as far as the budget allows.
    fn classify(mut self) -> DirectoryRules<'a> {
        if self.scan_rules() {
            self.propagate();
        }
        DirectoryRules {
            directories: self.directories,
        }
    }

    /// Scan every rule, collecting seeds and reverse edges.
    ///
    /// Returns `false` when the budget ran out. The rules are snapshotted
    /// because scanning mutates the pass's own maps; the snapshot holds
    /// borrowed names and recipes, not copies of their text.
    fn scan_rules(&mut self) -> bool {
        let entries: Vec<(&'a str, &'a Recipe)> = self
            .recipes
            .iter()
            .map(|(&name, &recipe)| (name, recipe))
            .collect();
        for (name, recipe) in entries {
            if !self.work.spend() {
                return false;
            }
            if !self.scan_rule(name, recipe) {
                return false;
            }
        }
        true
    }

    /// Scan one rule's recipe.
    ///
    /// Returns `false` when the budget ran out while collecting its
    /// delegation entries.
    fn scan_rule(&mut self, name: &'a str, recipe: &Recipe) -> bool {
        scan_counter::record_rule_scan();
        match recipe {
            Recipe::Rule { rule } => self.collect_edges(name, rule),
            Recipe::Command { .. } | Recipe::Script { .. } => {
                if recipe_creates_directory(recipe) {
                    self.directories.insert(name);
                }
                true
            }
        }
    }

    /// Record one delegating rule's entries in the reverse graph.
    ///
    /// Returns `false` when the budget ran out before every entry had been
    /// inspected.
    fn collect_edges(&mut self, delegator: &'a str, names: &StringOrList) -> bool {
        match names {
            StringOrList::Empty => true,
            StringOrList::String(delegate) => self.consider(delegator, delegate),
            StringOrList::List(delegates) => delegates
                .iter()
                .all(|delegate| self.consider(delegator, delegate)),
        }
    }

    /// Record one delegation entry, reporting whether the budget allowed it.
    fn consider(&mut self, delegator: &'a str, delegate: &str) -> bool {
        if !self.work.spend() {
            return false;
        }
        scan_counter::record_delegation_scan();
        if let Some((&declared, _)) = self.recipes.get_key_value(delegate) {
            self.delegators.entry(declared).or_default().push(delegator);
        }
        true
    }

    /// Mark every delegator whose delegate already resolves to a directory.
    ///
    /// This is a reverse breadth-first search from the seeds. The directory
    /// set doubles as the visited set, so each rule is queued at most once even
    /// in a cycle. That also means each delegate's reverse edges are consumed
    /// once, so they are removed as they are visited rather than kept alive for
    /// a second pass that cannot happen.
    fn propagate(&mut self) {
        let mut queue: Vec<&'a str> = self.directories.iter().copied().collect();
        while let Some(name) = queue.pop() {
            let Some(parents) = self.delegators.remove(name) else {
                continue;
            };
            if !self.mark_parents(parents, &mut queue) {
                return;
            }
        }
    }

    /// Mark each delegator in `parents`, queueing the newly marked ones.
    ///
    /// Returns `false` when the budget ran out before every parent was marked.
    fn mark_parents(&mut self, parents: Vec<&'a str>, queue: &mut Vec<&'a str>) -> bool {
        for parent in parents {
            if !self.work.spend() {
                return false;
            }
            if self.directories.insert(parent) {
                queue.push(parent);
            }
        }
        true
    }
}

/// Report whether a rule's own commands create a directory.
///
/// A delegating recipe is not terminal and never seeds the propagation.
fn recipe_creates_directory(recipe: &Recipe) -> bool {
    match recipe {
        Recipe::Command { command, .. } => command_creates_directory(command),
        Recipe::Script { script } => !script.trim().is_empty() && is_mkdir(script),
        Recipe::Rule { .. } => false,
    }
}

/// Report whether every command in the list invokes `mkdir`.
fn command_creates_directory(command: &StringOrList) -> bool {
    match command {
        StringOrList::Empty => false,
        StringOrList::String(text) => is_mkdir(text),
        StringOrList::List(texts) => !texts.is_empty() && texts.iter().all(|text| is_mkdir(text)),
    }
}

/// Report whether any named delegate is a directory rule.
fn any_named_rule_is_directory(names: &StringOrList, directories: &BTreeSet<&str>) -> bool {
    match names {
        StringOrList::Empty => false,
        StringOrList::String(name) => directories.contains(name.as_str()),
        StringOrList::List(delegates) => delegates
            .iter()
            .any(|name| directories.contains(name.as_str())),
    }
}

/// Report whether every segment of `text` invokes `mkdir`.
fn is_mkdir(text: &str) -> bool {
    let segments = shellscan::segments(text);
    let mut words = segments
        .iter()
        .filter_map(|(_, segment)| shellscan::leading_word(segment))
        .map(|(_, word)| word.rsplit('/').next().unwrap_or(word))
        .peekable();
    words.peek().is_some() && words.all(|word| word == "mkdir")
}

/// Remaining classification work, counted in inspected items.
struct WorkBudget {
    /// Items the pass may still inspect.
    remaining: usize,
}

impl WorkBudget {
    /// Start a pass that may inspect `limit` items.
    const fn new(limit: usize) -> Self {
        Self { remaining: limit }
    }

    /// Claim one item, reporting whether the budget allowed it.
    const fn spend(&mut self) -> bool {
        let Some(remaining) = self.remaining.checked_sub(1) else {
            return false;
        };
        self.remaining = remaining;
        true
    }
}
