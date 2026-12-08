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

use crate::ast::{NetsukeManifest, Recipe, StringOrList};
use crate::ir::BuildGraph;
use crate::lint::rules::shellscan::Needles;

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
struct RecipeSource<'graph> {
    /// The lowered graph that owns the action.
    graph: &'graph BuildGraph,
    /// The manifest whose rules a delegated recipe resolves through.
    manifest: &'graph NetsukeManifest,
    /// The action whose recipe is analysed.
    action_id: &'graph str,
}

/// Resolved shell texts and the number of entries the walk visited.
struct ResolvedTexts<'graph> {
    /// The recipe's non-empty shell texts.
    texts: Vec<&'graph str>,
    /// Entries visited before empty command-list entries were dropped.
    entries: usize,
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
    /// How many distinct recipe texts had an analysis attempted.
    #[cfg(test)]
    scanned: usize,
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
            #[cfg(test)]
            scanned: 0,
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
        let source = RecipeSource {
            graph,
            manifest,
            action_id,
        };
        let resolved = recipe_texts(&source);
        // One pass to fingerprint and, on a hit, one to compare the texts; the
        // entry count charges the walk that collected them, including entries
        // dropped for being empty.
        let lookup_cost = resolved
            .texts
            .iter()
            .fold(0usize, |total, text| total.saturating_add(text.len()))
            .saturating_mul(2)
            .saturating_add(resolved.entries);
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

/// Collect the shell text of the action an edge refers to.
fn recipe_texts<'graph>(source: &RecipeSource<'graph>) -> ResolvedTexts<'graph> {
    let Some(action) = source.graph.actions.get(source.action_id) else {
        return ResolvedTexts {
            texts: Vec::new(),
            entries: 0,
        };
    };
    let mut texts = Vec::new();
    collect_recipe_texts(
        source.manifest,
        &action.recipe,
        &mut BTreeSet::new(),
        &mut texts,
    );
    // The entry count is taken before empty command-list entries are dropped,
    // because collecting and filtering them is work the budget must charge.
    let entries = texts.len();
    texts.retain(|text| !text.is_empty());
    ResolvedTexts { texts, entries }
}

/// Append a recipe's shell text to `texts`, following delegated rules.
///
/// Lowering resolves one hop of rule delegation, so an action can still hold
/// `rule: <name>` when the referenced rule itself delegates. The names are rule
/// names, not shell text, so they are resolved through the manifest's rules.
/// The parser accepts a delegation cycle, and `visited` stops the walk from
/// re-entering a rule it has already read.
fn collect_recipe_texts<'graph>(
    manifest: &'graph NetsukeManifest,
    recipe: &'graph Recipe,
    visited: &mut BTreeSet<&'graph str>,
    texts: &mut Vec<&'graph str>,
) {
    match recipe {
        Recipe::Command { command, .. } => collect_command_texts(command, texts),
        Recipe::Script { script } => texts.push(script),
        Recipe::Rule { rule } => {
            for name in rule_names(rule) {
                collect_named_rule(manifest, name.as_str(), visited, texts);
            }
        }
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

/// Follow one delegated rule name, skipping unknown and already-read rules.
fn collect_named_rule<'graph>(
    manifest: &'graph NetsukeManifest,
    name: &str,
    visited: &mut BTreeSet<&'graph str>,
    texts: &mut Vec<&'graph str>,
) {
    let Some(referenced) = manifest
        .rules
        .iter()
        .find(|entry| entry.name.as_str() == name)
    else {
        return;
    };
    if visited.insert(referenced.name.as_str()) {
        collect_recipe_texts(manifest, &referenced.recipe, visited, texts);
    }
}

#[cfg(test)]
mod tests;
