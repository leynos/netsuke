//! Collision-checked cache of recipe-text analyses.
//!
//! One analysis belongs to one distinct resolved recipe text set. Actions that
//! resolve to the same texts share it; the fingerprint narrows the search and
//! the stored texts reject a hash collision, so a clash costs one extra scan
//! but can never return another recipe's answer. The cache owns no budget and
//! performs no scanning; [`super::RecipeScans`] charges for those and asks the
//! cache to store the result.

use std::collections::HashMap;

/// One distinct recipe text and the graph outputs it names.
struct RecipeAnalysis<'graph> {
    /// The resolved shell texts, retained to reject fingerprint collisions.
    texts: Vec<&'graph str>,
    /// The graph outputs those texts name.
    referenced: Vec<&'graph str>,
}

/// Analyses grouped by a fingerprint of their resolved texts.
pub(super) struct AnalysisCache<'graph> {
    /// One analysis per distinct recipe text, in first-seen order.
    analyses: Vec<RecipeAnalysis<'graph>>,
    /// Analysis indices grouped by recipe-text fingerprint.
    index: HashMap<u64, Vec<usize>>,
}

impl<'graph> AnalysisCache<'graph> {
    /// Start an empty cache.
    #[must_use]
    pub(super) fn new() -> Self {
        Self {
            analyses: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// Find an existing analysis whose resolved texts equal `texts`.
    #[must_use]
    pub(super) fn cached(&self, texts: &[&'graph str], fingerprint: u64) -> Option<usize> {
        self.index.get(&fingerprint)?.iter().copied().find(|index| {
            self.analyses
                .get(*index)
                .is_some_and(|analysis| analysis.texts.as_slice() == texts)
        })
    }

    /// Store one analysis and return its identifier.
    pub(super) fn insert(
        &mut self,
        texts: Vec<&'graph str>,
        referenced: Vec<&'graph str>,
        fingerprint: u64,
    ) -> usize {
        let index = self.analyses.len();
        self.analyses.push(RecipeAnalysis { texts, referenced });
        self.index.entry(fingerprint).or_default().push(index);
        index
    }

    /// Borrow the graph outputs `index` names, or `None` for an unknown id.
    #[must_use]
    pub(super) fn referenced(&self, index: usize) -> Option<&[&'graph str]> {
        self.analyses
            .get(index)
            .map(|analysis| analysis.referenced.as_slice())
    }
}

#[cfg(test)]
mod tests;
