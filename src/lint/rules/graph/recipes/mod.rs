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

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

use crate::ast::{NetsukeManifest, Rule};
use crate::ir::BuildGraph;
use crate::lint::rules::shellscan::Needles;

mod collect;

use collect::recipe_texts;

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
            remaining: limit,
            exhausted: false,
        }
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

/// The graph artefacts one action's recipe analysis reads.
pub(super) struct RecipeSource<'graph> {
    /// The lowered graph that owns the action.
    pub(super) graph: &'graph BuildGraph,
    /// The action whose recipe is analysed.
    pub(super) action_id: &'graph str,
}

/// One distinct recipe text and the graph outputs it names.
struct RecipeAnalysis<'graph> {
    /// The resolved shell texts, retained to reject fingerprint collisions.
    texts: Vec<&'graph str>,
    /// The graph outputs those texts name.
    referenced: Vec<&'graph str>,
}

/// Cached recipe analyses with one cumulative budget.
pub(super) struct RecipeScans<'graph> {
    /// Indexed graph outputs to match against recipe text.
    needles: Needles<'graph>,
    /// Remaining scanning work.
    budget: Budget,
    /// Action identifier to the analysis index it resolved to.
    ///
    /// `None` records that a lookup or scan was refused, so later targets do
    /// not repeat the work.
    actions: HashMap<&'graph str, Option<usize>>,
    /// One analysis per distinct recipe text, in first-seen order.
    analyses: Vec<RecipeAnalysis<'graph>>,
    /// Analysis indices grouped by recipe-text fingerprint.
    index: HashMap<u64, Vec<usize>>,
    /// Rule definitions indexed by name, built on the first delegation walk.
    ///
    /// Reusing one index keeps each delegated-rule visit O(1) rather than a
    /// linear scan of the manifest's rule list per visit. A duplicated rule
    /// name keeps its first declaration, matching the linear `find` this
    /// index replaced; `POL-RULE-PRECEDENCE` records that disagreement with
    /// the lowering rule and defers its removal.
    rules: Option<HashMap<&'graph str, &'graph Rule>>,
    /// How many distinct recipe texts had an analysis attempted.
    #[cfg(test)]
    scanned: usize,
    /// How many rule-index lookups the delegation walks performed.
    #[cfg(test)]
    lookups: usize,
}

impl<'graph> RecipeScans<'graph> {
    /// Analyse recipes with `limit` bytes of cumulative work.
    ///
    /// Tests drive the exact threshold through this constructor; production
    /// code passes [`SCAN_WORK_LIMIT`].
    #[must_use]
    pub(super) fn with_limit(outputs: &[&'graph str], limit: usize) -> Self {
        Self {
            needles: Needles::new(outputs.iter().copied()),
            budget: Budget::new(limit),
            actions: HashMap::new(),
            analyses: Vec::new(),
            index: HashMap::new(),
            rules: None,
            #[cfg(test)]
            scanned: 0,
            #[cfg(test)]
            lookups: 0,
        }
    }

    /// Borrow the graph outputs this action's recipe names.
    ///
    /// The first call for a recipe text scans it once; later targets and
    /// actions with the same resolved text reuse the cached answer. A refused
    /// scan or replay returns no matches, leaves the cache populated, and
    /// marks the analysis incomplete.
    pub(super) fn referenced(
        &mut self,
        graph: &'graph BuildGraph,
        manifest: &'graph NetsukeManifest,
        action_id: &'graph str,
    ) -> &[&'graph str] {
        let resolved = self
            .actions
            .get(action_id)
            .copied()
            .unwrap_or_else(|| self.analysis_for(graph, manifest, action_id));
        let Some(index) = resolved else {
            return &[];
        };
        let Some(analysis) = self.analyses.get(index) else {
            return &[];
        };
        // Findings copy each path per target, so charge their bytes rather
        // than only the number of paths.
        let replay_cost = analysis.referenced.iter().fold(0usize, |total, path| {
            total.saturating_add(path.len()).saturating_add(1)
        });
        if self.budget.charge(replay_cost) {
            analysis.referenced.as_slice()
        } else {
            &[]
        }
    }

    /// Resolve, deduplicate, and analyse one action's recipe text.
    ///
    /// The lookup itself hashes the resolved text and may compare it against a
    /// cached analysis, so it is charged before it runs. Without that charge,
    /// many differently described actions delegating to one long recipe could
    /// repeat the work without consuming the budget.
    fn analysis_for(
        &mut self,
        graph: &'graph BuildGraph,
        manifest: &'graph NetsukeManifest,
        action_id: &'graph str,
    ) -> Option<usize> {
        if self.budget.is_exhausted() {
            self.actions.insert(action_id, None);
            return None;
        }
        let source = RecipeSource { graph, action_id };
        let rules = self.rules.get_or_insert_with(|| {
            let mut index = HashMap::with_capacity(manifest.rules.len());
            for rule in &manifest.rules {
                index.entry(rule.name.as_str()).or_insert(rule);
            }
            index
        });
        let resolved = recipe_texts(&source, rules, &mut self.budget);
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
        let index = self
            .cached(&resolved.texts, fingerprint)
            .unwrap_or_else(|| self.analyse(resolved.texts, fingerprint));
        self.actions.insert(action_id, Some(index));
        Some(index)
    }

    /// Find an existing analysis whose resolved texts equal `texts`.
    ///
    /// The fingerprint narrows the search; the text comparison rejects a
    /// collision, so a hash clash costs one more scan but cannot return
    /// another recipe's answer.
    #[must_use]
    fn cached(&self, texts: &[&'graph str], fingerprint: u64) -> Option<usize> {
        self.index.get(&fingerprint)?.iter().copied().find(|index| {
            self.analyses
                .get(*index)
                .is_some_and(|analysis| analysis.texts.as_slice() == texts)
        })
    }

    /// Scan a previously unseen recipe text, charging the budget first.
    fn analyse(&mut self, texts: Vec<&'graph str>, fingerprint: u64) -> usize {
        let cost = texts.iter().fold(0usize, |total, text| {
            total.saturating_add(self.needles.cost(text))
        });
        let referenced = if self.budget.charge(cost) {
            let mut referenced = BTreeSet::new();
            for text in &texts {
                self.needles.find(text, &mut referenced);
            }
            referenced.into_iter().collect()
        } else {
            Vec::new()
        };
        let index = self.analyses.len();
        #[cfg(test)]
        {
            self.scanned += 1;
        }
        self.analyses.push(RecipeAnalysis { texts, referenced });
        self.index.entry(fingerprint).or_default().push(index);
        index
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
mod proptests;
#[cfg(test)]
mod stress_tests;
#[cfg(test)]
mod tests;
