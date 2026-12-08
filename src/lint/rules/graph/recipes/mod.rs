//! Reuse one shell-activity analysis across the undeclared-input rule's targets.
//!
//! `undeclared-target-input` asks, for every target, which graph outputs its
//! recipe names. Analysing each target-and-output pair separately would rebuild
//! the quote mask for every pair, so cost would grow with targets multiplied by
//! outputs. This module analyses each action's recipe text once, caches the
//! outputs that text names, and replays that answer for every target sharing
//! the action. A cumulative budget bounds the bytes one check may scan and the
//! matches it may replay; when the budget refuses work the rule reports that
//! its analysis was incomplete instead of spending unbounded time.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};

use crate::ast::{NetsukeManifest, Recipe, StringOrList};
use crate::ir::BuildGraph;
use crate::lint::rules::shellscan::Needles;

/// Cumulative scanning work one `netsuke check` may spend in this rule.
///
/// The budget covers this rule's recipe matching and the replay of its results.
/// Manifest expansion, graph lowering, dependency traversal, and every other
/// rule have their own costs and are not charged here. The value is deliberately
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

/// Cached per-action analysis with one cumulative budget.
pub(super) struct RecipeScans<'graph> {
    /// Indexed graph outputs to match against recipe text.
    needles: Needles<'graph>,
    /// Remaining scanning work.
    budget: Budget,
    /// Outputs named by each analysed action's recipe, keyed by action id.
    cache: HashMap<&'graph str, Vec<&'graph str>>,
    /// How many distinct actions had their recipe text scanned.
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
            cache: HashMap::new(),
            #[cfg(test)]
            scanned: 0,
        }
    }

    /// Borrow the graph outputs this action's recipe names.
    ///
    /// The first call for an action scans its recipe text once; later targets
    /// sharing the action reuse the cached answer. A refused scan or replay
    /// returns no matches, leaves the cache populated, and marks the analysis
    /// incomplete.
    pub(super) fn referenced(
        &mut self,
        graph: &'graph BuildGraph,
        manifest: &'graph NetsukeManifest,
        action_id: &'graph str,
    ) -> &[&'graph str] {
        let source = RecipeSource {
            graph,
            manifest,
            action_id,
        };
        let cached = match self.cache.entry(action_id) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let analysed = analyse(&self.needles, &mut self.budget, &source);
                #[cfg(test)]
                {
                    self.scanned += 1;
                }
                entry.insert(analysed)
            }
        };
        if self.budget.charge(cached.len()) {
            cached.as_slice()
        } else {
            &[]
        }
    }

    /// Report whether the budget refused any scan or replay.
    #[must_use]
    pub(super) const fn is_incomplete(&self) -> bool {
        self.budget.is_exhausted()
    }

    /// Report how many distinct actions the cache holds, for threshold tests.
    #[cfg(test)]
    #[must_use]
    pub(super) fn analysed_actions(&self) -> usize {
        self.cache.len()
    }

    /// Report how many recipe scans ran, for threshold tests.
    #[cfg(test)]
    #[must_use]
    pub(super) const fn scan_count(&self) -> usize {
        self.scanned
    }
}

/// Scan one action's recipe text for graph outputs, charging the budget first.
fn analyse<'graph>(
    needles: &Needles<'graph>,
    budget: &mut Budget,
    source: &RecipeSource<'graph>,
) -> Vec<&'graph str> {
    let texts = recipe_texts(source);
    let cost = texts.iter().fold(0usize, |total, text| {
        total.saturating_add(needles.cost(text))
    });
    if !budget.charge(cost) {
        return Vec::new();
    }
    let mut referenced = BTreeSet::new();
    for text in &texts {
        needles.find(text, &mut referenced);
    }
    referenced.into_iter().collect()
}

/// Collect the shell text of the action an edge refers to.
fn recipe_texts<'graph>(source: &RecipeSource<'graph>) -> Vec<&'graph str> {
    let Some(action) = source.graph.actions.get(source.action_id) else {
        return Vec::new();
    };
    let mut texts = Vec::new();
    collect_recipe_texts(
        source.manifest,
        &action.recipe,
        &mut BTreeSet::new(),
        &mut texts,
    );
    texts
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
        Recipe::Command { command, .. } => match command {
            StringOrList::Empty => {}
            StringOrList::String(text) => texts.push(text),
            StringOrList::List(items) => texts.extend(items.iter().map(String::as_str)),
        },
        Recipe::Script { script } => texts.push(script),
        Recipe::Rule { rule } => {
            let names: &[String] = match rule {
                StringOrList::Empty => &[],
                StringOrList::String(name) => std::slice::from_ref(name),
                StringOrList::List(items) => items.as_slice(),
            };
            for name in names {
                let Some(referenced) = manifest
                    .rules
                    .iter()
                    .find(|entry| entry.name.as_str() == name.as_str())
                else {
                    continue;
                };
                if visited.insert(referenced.name.as_str()) {
                    collect_recipe_texts(manifest, &referenced.recipe, visited, texts);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
