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
//! Propagation is iterative, so delegation depth consumes work-stack entries
//! rather than call-stack frames. Cycles need no special case: a rule already
//! in the set is not pushed again, and a cycle that reaches no seed
//! contributes nothing.
//!
//! The pass spends a work budget derived from the manifest's rule section:
//! two units per declaration (indexing and scanning) and two per delegation
//! entry (collecting and propagating it). A correct pass therefore always
//! completes; only a traversal that repeats work can exhaust the budget.
//! Exhaustion returns [`BudgetExhausted`] carrying the stage that stopped, the
//! budget, the rule count, the number of rules classified so far, and the
//! positive rules found. The caller logs the structured warning and chooses
//! the fallback policy. Truncation can omit findings for directory targets but
//! cannot report a directory the full pass would reject.

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{Recipe, Rule, StringOrList};

use super::budget::{WorkBudget, budget_for};
use super::directory_recipe::recipe_creates_directory;

/// Observes the work a classification pass performs.
///
/// Production passes [`NoScanObserver`]; tests inject a counting
/// implementation so work bounds are measured without the traversal writing
/// to test state directly.
pub(super) trait ScanObserver {
    /// Record one named-rule recipe inspected.
    fn rule_scanned(&mut self);

    /// Record one delegation entry inspected.
    fn delegation_scanned(&mut self);
}

/// A [`ScanObserver`] that discards its observations.
pub(super) struct NoScanObserver;

impl ScanObserver for NoScanObserver {
    fn rule_scanned(&mut self) {}

    fn delegation_scanned(&mut self) {}
}

/// A classification pass that stopped before completing.
#[derive(Debug)]
pub(super) struct BudgetExhausted<'a> {
    /// The positive rules found before the budget ran out.
    partial: DirectoryRules<'a>,
    /// The stage that stopped the pass: `"scan"` or `"propagate"`.
    stage: &'static str,
    /// The total work the pass was allowed.
    budget: usize,
    /// The number of indexed rules.
    rules: usize,
    /// The number of rules classified before the pass stopped.
    classified: usize,
}

impl<'a> BudgetExhausted<'a> {
    /// Take the partial classification.
    ///
    /// The partial set is a subset of the true set, so a caller that keeps it
    /// can miss findings but cannot report a directory the full pass rejects.
    pub(super) fn into_partial(self) -> DirectoryRules<'a> {
        self.partial
    }

    /// Report the stage that stopped the pass.
    pub(super) const fn stage(&self) -> &'static str {
        self.stage
    }

    /// Report the total work the pass was allowed.
    pub(super) const fn budget(&self) -> usize {
        self.budget
    }

    /// Report the number of indexed rules.
    pub(super) const fn rules(&self) -> usize {
        self.rules
    }

    /// Report the number of rules classified before the pass stopped.
    pub(super) const fn classified(&self) -> usize {
        self.classified
    }
}

/// Completed directory classification for every named rule in a manifest.
#[derive(Debug)]
pub(super) struct DirectoryRules<'a> {
    /// Names of rules whose recipe resolves to a directory.
    directories: BTreeSet<&'a str>,
}

impl<'a> DirectoryRules<'a> {
    /// Classify every named rule in one iterative pass.
    ///
    /// Later declarations win over earlier declarations of the same name, as
    /// they do in lowering and in the rest of the linter.
    ///
    /// # Errors
    ///
    /// Returns [`BudgetExhausted`] when the derived budget runs out. That is
    /// not expected for a correct pass; it signals a repeated traversal.
    pub(super) fn classify(
        rules: &'a [Rule],
        observer: &mut dyn ScanObserver,
    ) -> Result<Self, BudgetExhausted<'a>> {
        Self::classify_with_budget(rules, budget_for(rules), observer)
    }

    /// Classify every named rule with an explicit work budget.
    ///
    /// Tests use this seam to force exhaustion.
    ///
    /// # Errors
    ///
    /// Returns [`BudgetExhausted`] when `budget` runs out before the pass
    /// completes.
    pub(super) fn classify_with_budget(
        rules: &'a [Rule],
        budget: usize,
        observer: &mut dyn ScanObserver,
    ) -> Result<Self, BudgetExhausted<'a>> {
        RuleGraph::new(rules, budget).classify(observer)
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
    /// Number of indexed rules, retained because scanning moves `recipes` out.
    rule_count: usize,
    /// The stage that stopped the pass, when the budget ran out.
    stopped_at: Option<&'static str>,
    /// Remaining work the pass may spend.
    work: WorkBudget,
}

/// Immutable inputs shared by the scan methods.
struct ScanContext<'a, 'b> {
    /// Indexed rules, used to resolve delegation names.
    recipes: &'b BTreeMap<&'a str, &'a Recipe>,
    /// Observer for the work performed.
    observer: &'b mut dyn ScanObserver,
}

impl<'a> RuleGraph<'a> {
    /// Build the pass state for `rules` under `budget`.
    fn new(rules: &'a [Rule], budget: usize) -> Self {
        let recipes: BTreeMap<&'a str, &'a Recipe> = rules
            .iter()
            .map(|rule| (rule.name.as_str(), &rule.recipe))
            .collect();
        Self {
            rule_count: recipes.len(),
            recipes,
            delegators: BTreeMap::new(),
            directories: BTreeSet::new(),
            stopped_at: None,
            work: WorkBudget::new(budget),
        }
    }

    /// Run the pass, reporting whether it completed within the budget.
    fn classify(
        mut self,
        observer: &mut dyn ScanObserver,
    ) -> Result<DirectoryRules<'a>, BudgetExhausted<'a>> {
        if self.scan_rules(observer) {
            self.propagate();
        }
        let classified = self.directories.len();
        let partial = DirectoryRules {
            directories: self.directories,
        };
        match self.stopped_at {
            Some(stage) => Err(BudgetExhausted {
                partial,
                stage,
                budget: self.work.limit(),
                rules: self.rule_count,
                classified,
            }),
            None => Ok(partial),
        }
    }

    /// Scan every indexed rule, collecting seeds and reverse edges.
    ///
    /// Returns `false` when the budget ran out. The index is taken out of the
    /// pass because scanning mutates the pass's own maps; it is restored before
    /// returning, so nothing is copied or lost.
    fn scan_rules(&mut self, observer: &mut dyn ScanObserver) -> bool {
        let recipes = std::mem::take(&mut self.recipes);
        let complete = {
            let mut scan = ScanContext {
                recipes: &recipes,
                observer,
            };
            self.scan_entries(&mut scan)
        };
        self.recipes = recipes;
        complete
    }

    /// Scan the rules in `scan`.
    ///
    /// Returns `false` when the budget ran out.
    fn scan_entries(&mut self, scan: &mut ScanContext<'a, '_>) -> bool {
        for (&name, &recipe) in scan.recipes {
            if !self.work.spend() {
                self.stop("scan");
                return false;
            }
            if !self.scan_rule(scan, name, recipe) {
                return false;
            }
        }
        true
    }

    /// Scan one rule's recipe.
    ///
    /// Returns `false` when the budget ran out while collecting its
    /// delegation entries.
    fn scan_rule(
        &mut self,
        scan: &mut ScanContext<'a, '_>,
        name: &'a str,
        recipe: &Recipe,
    ) -> bool {
        scan.observer.rule_scanned();
        match recipe {
            Recipe::Rule { rule } => self.collect_edges(scan, name, rule),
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
    fn collect_edges(
        &mut self,
        scan: &mut ScanContext<'a, '_>,
        delegator: &'a str,
        names: &StringOrList,
    ) -> bool {
        match names {
            StringOrList::Empty => true,
            StringOrList::String(delegate) => self.consider(scan, delegator, delegate),
            StringOrList::List(delegates) => delegates
                .iter()
                .all(|delegate| self.consider(scan, delegator, delegate)),
        }
    }

    /// Record one delegation entry, reporting whether the budget allowed it.
    fn consider(
        &mut self,
        scan: &mut ScanContext<'a, '_>,
        delegator: &'a str,
        delegate: &str,
    ) -> bool {
        if !self.work.spend() {
            self.stop("scan");
            return false;
        }
        scan.observer.delegation_scanned();
        if let Some((&declared, _)) = scan.recipes.get_key_value(delegate) {
            self.delegators.entry(declared).or_default().push(delegator);
        }
        true
    }

    /// Mark every delegator whose delegate already resolves to a directory.
    ///
    /// This is a reverse traversal from the seeds using an explicit work stack.
    /// The directory set doubles as the visited set, so each rule is pushed at
    /// most once even in a cycle. That also means each delegate's reverse edges
    /// are consumed once, so they are removed as they are visited rather than
    /// kept alive for a second pass that cannot happen.
    ///
    /// Returns `false` when the budget ran out.
    fn propagate(&mut self) -> bool {
        let mut stack: Vec<&'a str> = self.directories.iter().copied().collect();
        while let Some(name) = stack.pop() {
            let Some(parents) = self.delegators.remove(name) else {
                continue;
            };
            if !self.mark_parents(parents, &mut stack) {
                return false;
            }
        }
        true
    }

    /// Mark each delegator in `parents`, pushing the newly marked ones.
    ///
    /// Returns `false` when the budget ran out before every parent was marked.
    fn mark_parents(&mut self, parents: Vec<&'a str>, stack: &mut Vec<&'a str>) -> bool {
        for parent in parents {
            if !self.work.spend() {
                self.stop("propagate");
                return false;
            }
            if self.directories.insert(parent) {
                stack.push(parent);
            }
        }
        true
    }

    /// Record the stage that stopped the pass.
    ///
    /// The caller owns the warning and the fallback policy; the graph only
    /// records where it gave up.
    const fn stop(&mut self, stage: &'static str) {
        self.stopped_at = Some(stage);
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
