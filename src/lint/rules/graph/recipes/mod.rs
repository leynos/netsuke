//! Reuse one shell-activity analysis across the undeclared-input rule's targets.
//!
//! `undeclared-target-input` asks, for every target, which graph outputs its
//! recipe names. Analysing each target-and-output pair separately would rebuild
//! the quote mask for every pair, so cost would grow with targets multiplied by
//! outputs. This module analyses each distinct recipe text once, caches the
//! outputs that text names, and replays that answer for every target sharing
//! the action. A cumulative budget bounds the bytes one check may scan and the
//! bytes of matched paths it may replay into findings; when the budget refuses
//! work the rule reports that its analysis was incomplete instead of spending
//! unbounded time.
//!
//! The state is composed from four parts with distinct reasons to change: the
//! scan source (graph, manifest, and indexed outputs), the first-declaration
//! rule index, the analysis cache, and the budget. [`RecipeScans`] composes
//! them at the edge. Its commands ([`RecipeScans::scan_action`] and
//! [`RecipeScans::replay`]) mutate state and report refusal; its query
//! ([`RecipeScans::referenced`]) only reads, so no caller can mistake a
//! refused charge for an empty match set.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

use crate::ast::NetsukeManifest;
use crate::ir::BuildGraph;
use crate::lint::rules::shellscan::Needles;

mod cache;
mod collect;
mod rule_index;

use cache::AnalysisCache;
use collect::recipe_texts;
use rule_index::RuleIndex;

/// Cumulative scanning work one `netsuke check` may spend in this rule.
///
/// The budget covers this rule's recipe matching, the bytes of matched paths
/// replayed into findings, and the diagnostics built from them. Manifest
/// expansion, graph lowering, dependency traversal, and every other rule have
/// their own costs and are not charged here. The value is deliberately
/// generous: a manifest that exhausts it is pathological, and the rule reports
/// the truncation rather than failing.
pub(super) const SCAN_WORK_LIMIT: usize = 32 * 1024 * 1024;

/// Remaining scanning work for one rule invocation.
struct Budget {
    /// The cumulative allowance the invocation started with.
    limit: usize,
    /// Bytes that may still be examined.
    remaining: usize,
    /// Whether a charge was refused, so the analysis is incomplete.
    exhausted: bool,
}

impl Budget {
    /// Start a budget that admits `limit` bytes of work.
    #[must_use]
    const fn new(limit: usize) -> Self {
        Self {
            limit,
            remaining: limit,
            exhausted: false,
        }
    }

    /// Report the cumulative allowance, for telemetry.
    #[must_use]
    const fn limit(&self) -> usize {
        self.limit
    }

    /// Report the bytes admitted so far, for telemetry.
    #[must_use]
    const fn spent(&self) -> usize {
        self.limit.saturating_sub(self.remaining)
    }

    /// Reserve `cost` bytes, reporting whether the work may proceed.
    ///
    /// The state is sticky: once a request is refused, the rule stops doing
    /// further scans. That keeps the result independent of which small
    /// analyses happened to follow a large one.
    const fn charge(&mut self, cost: usize) -> bool {
        if self.exhausted || cost > self.remaining {
            self.exhausted = true;
            return false;
        }
        self.remaining -= cost;
        true
    }

    /// Report whether the budget refused work.
    #[must_use]
    const fn is_exhausted(&self) -> bool {
        self.exhausted
    }
}

/// The graph and indexed outputs one check scans.
struct ScanSource<'graph> {
    /// The lowered graph whose actions are analysed.
    graph: &'graph BuildGraph,
    /// Indexed graph outputs to match against recipe text.
    needles: Needles<'graph>,
}

impl<'graph> ScanSource<'graph> {
    /// Index `outputs` as the paths to match against `graph`'s recipes.
    fn new(graph: &'graph BuildGraph, outputs: &[&'graph str]) -> Self {
        Self {
            graph,
            needles: Needles::new(outputs.iter().copied()),
        }
    }
}

/// Per-check recipe analyses with one cumulative budget.
///
/// The budgets, the cache, and the rule index are separate types; this struct
/// composes them for one rule invocation so the rule does not thread four
/// pieces of state through every call.
pub(super) struct RecipeScans<'graph> {
    /// The graph and indexed outputs shared by every analysis.
    source: ScanSource<'graph>,
    /// Delegated-rule names indexed at construction.
    rules: RuleIndex<'graph>,
    /// Remaining scanning work.
    budget: Budget,
    /// Analyses keyed by their resolved texts.
    cache: AnalysisCache<'graph>,
    /// Action identifier to the analysis index it resolved to.
    ///
    /// `None` records that a lookup or scan was refused, so later targets do
    /// not repeat the work.
    actions: HashMap<&'graph str, Option<usize>>,
    /// How many distinct recipe texts were scanned.
    #[cfg(test)]
    scanned: usize,
    /// How many rule-index lookups the delegation walks performed.
    #[cfg(test)]
    lookups: usize,
}

impl<'graph> RecipeScans<'graph> {
    /// Analyse recipes of `graph`'s actions under `manifest`'s rules.
    ///
    /// The graph, manifest, and outputs are fixed for the invocation, so a
    /// later call cannot silently resolve delegation against another
    /// manifest. Tests drive the exact threshold through `limit`; production
    /// code passes [`SCAN_WORK_LIMIT`].
    #[must_use]
    pub(super) fn new(
        graph: &'graph BuildGraph,
        manifest: &'graph NetsukeManifest,
        outputs: &[&'graph str],
        limit: usize,
    ) -> Self {
        Self {
            source: ScanSource::new(graph, outputs),
            rules: RuleIndex::new(manifest),
            budget: Budget::new(limit),
            cache: AnalysisCache::new(),
            actions: HashMap::new(),
            #[cfg(test)]
            scanned: 0,
            #[cfg(test)]
            lookups: 0,
        }
    }

    /// Resolve, deduplicate, and cache one action's recipe analysis.
    ///
    /// Returns the analysis identifier, or `None` when the budget refused a
    /// collection charge, the text fingerprint, or the scan. A refusal is
    /// sticky and marks the invocation incomplete, which the rule reports as a
    /// manifest-wide notice. Repeated calls for the same action reuse the
    /// recorded answer instead of rescanning.
    pub(super) fn scan_action(&mut self, action_id: &'graph str) -> Option<usize> {
        if let Some(entry) = self.actions.get(action_id) {
            return *entry;
        }
        if self.budget.is_exhausted() {
            self.actions.insert(action_id, None);
            return None;
        }
        let resolved = recipe_texts(self.source.graph, action_id, &self.rules, &mut self.budget);
        #[cfg(test)]
        {
            self.lookups = self.lookups.saturating_add(resolved.lookups);
        }
        if resolved.refused {
            self.actions.insert(action_id, None);
            return None;
        }
        // One pass to fingerprint and, on a hit, one to compare the texts.
        let lookup_cost = resolved
            .texts
            .iter()
            .fold(0usize, |total, text| total.saturating_add(text.len()))
            .saturating_mul(2);
        if !self.budget.charge(lookup_cost) {
            self.actions.insert(action_id, None);
            return None;
        }
        let fingerprint = recipe_fingerprint(&resolved.texts);
        let Some(index) = self.analyse_or_cached(resolved.texts, fingerprint) else {
            self.actions.insert(action_id, None);
            return None;
        };
        self.actions.insert(action_id, Some(index));
        Some(index)
    }

    /// Charge the bytes of `index`'s paths for one target's findings.
    ///
    /// Findings copy each path per target, so their bytes are charged rather
    /// than only the number of paths. Returns `false` when the identifier is
    /// unknown or the charge was refused; a refused charge is recorded for the
    /// final incomplete notice.
    pub(super) fn replay(&mut self, index: usize) -> bool {
        let Some(paths) = self.cache.referenced(index) else {
            return false;
        };
        let cost = paths.iter().fold(0usize, |total, path| {
            total.saturating_add(path.len()).saturating_add(1)
        });
        self.budget.charge(cost)
    }

    /// Borrow the graph outputs analysis `index` names.
    ///
    /// The query performs no charging and mutates nothing, so a caller can
    /// inspect the same analysis repeatedly without spending budget. It
    /// returns `None` for an unknown identifier rather than an empty set.
    #[must_use]
    pub(super) fn referenced(&self, index: usize) -> Option<&[&'graph str]> {
        self.cache.referenced(index)
    }

    /// Reuse a cached analysis or scan a previously unseen recipe text.
    ///
    /// Returns `None` when the scan charge is refused. A refusal stores no
    /// analysis, so callers can never mistake it for an analysis that matched
    /// nothing.
    fn analyse_or_cached(&mut self, texts: Vec<&'graph str>, fingerprint: u64) -> Option<usize> {
        if let Some(index) = self.cache.cached(&texts, fingerprint) {
            return Some(index);
        }
        self.analyse(texts, fingerprint)
    }

    /// Scan a previously unseen recipe text, charging the budget first.
    fn analyse(&mut self, texts: Vec<&'graph str>, fingerprint: u64) -> Option<usize> {
        let cost = texts.iter().fold(0usize, |total, text| {
            total.saturating_add(self.source.needles.cost(text))
        });
        if !self.budget.charge(cost) {
            return None;
        }
        let mut referenced = BTreeSet::new();
        for text in &texts {
            self.source.needles.find(text, &mut referenced);
        }
        #[cfg(test)]
        {
            self.scanned += 1;
        }
        Some(
            self.cache
                .insert(texts, referenced.into_iter().collect(), fingerprint),
        )
    }

    /// Reserve budget for the diagnostic bytes about to be stored.
    pub(super) const fn charge_output(&mut self, bytes: usize) -> bool {
        self.budget.charge(bytes)
    }

    /// Report whether the budget refused any scan or replay.
    #[must_use]
    pub(super) const fn is_incomplete(&self) -> bool {
        self.budget.is_exhausted()
    }

    /// Report the cumulative work allowance, for telemetry.
    #[must_use]
    pub(super) const fn limit(&self) -> usize {
        self.budget.limit()
    }

    /// Report the work admitted so far, for telemetry.
    #[must_use]
    pub(super) const fn spent(&self) -> usize {
        self.budget.spent()
    }

    /// Report how many actions have resolved an analysis, for threshold tests.
    #[cfg(test)]
    #[must_use]
    pub(super) fn analysed_actions(&self) -> usize {
        self.actions.len()
    }

    /// Report how many distinct recipe texts had a scan attempted, for tests.
    #[cfg(test)]
    #[must_use]
    pub(super) const fn scan_count(&self) -> usize {
        self.scanned
    }

    /// Report how many rule-index lookups the walks performed, for tests.
    #[cfg(test)]
    #[must_use]
    pub(super) const fn lookup_count(&self) -> usize {
        self.lookups
    }
}

/// Hash a recipe's resolved shell texts for deduplication.
#[must_use]
fn recipe_fingerprint(texts: &[&str]) -> u64 {
    let mut hasher = DefaultHasher::new();
    texts.len().hash(&mut hasher);
    for text in texts {
        text.hash(&mut hasher);
    }
    hasher.finish()
}

#[cfg(test)]
mod api_tests;
#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod stress_tests;
#[cfg(test)]
mod tests;
