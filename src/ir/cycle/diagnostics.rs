//! Byte-bounded retention of missing-dependency diagnostics.
//!
//! A missing record clones the entry alias and the unresolved path. Count
//! bounding alone still lets a long alias be copied once per absent
//! dependency, so retention also stops once the copied bytes exceed a budget
//! proportional to the graph's declared path bytes. Keeping this state in its
//! own type lets the detector stay within the repository's file-size cap.

use camino::{Utf8Path, Utf8PathBuf};

use super::super::graph::BuildGraph;

/// Retained bytes may not exceed this multiple of the declared path bytes.
const BUDGET_MULTIPLIER: usize = 2;

/// Fixed headroom that keeps small graphs from truncating useful records.
const BUDGET_HEADROOM: usize = 1024;

/// Missing-dependency records retained for one analysis pass.
#[derive(Debug)]
pub(super) struct MissingDependencyLog {
    /// The retained `(dependent, missing_dependency)` pairs.
    records: Vec<(Utf8PathBuf, Utf8PathBuf)>,
    /// Byte budget for this pass, proportional to the graph's declared paths.
    budget: usize,
    /// Bytes currently retained in `records`.
    retained_bytes: usize,
    /// Whether a record was dropped because the byte budget was reached.
    truncated: bool,
}

impl MissingDependencyLog {
    /// Create an empty log with the budget for `graph`.
    pub(super) fn for_graph(graph: &BuildGraph) -> Self {
        Self {
            records: Vec::new(),
            budget: missing_dependency_budget(graph),
            retained_bytes: 0,
            truncated: false,
        }
    }

    /// Clear the retained records and truncation state.
    pub(super) fn reset(&mut self) {
        self.records.clear();
        self.retained_bytes = 0;
        self.truncated = false;
    }

    /// Record `dep` as missing from the edge entered by `alias`.
    ///
    /// Once the retained path bytes reach the pass budget, later records are
    /// dropped and the truncation is reported by [`Self::is_truncated`].
    pub(super) fn record(&mut self, alias: &Utf8Path, dep: &Utf8Path) {
        let record_bytes = alias.as_str().len().saturating_add(dep.as_str().len());
        let retained = self.retained_bytes.saturating_add(record_bytes);
        if retained > self.budget {
            self.truncated = true;
            return;
        }
        self.retained_bytes = retained;
        self.records.push((alias.to_path_buf(), dep.to_path_buf()));
    }

    /// Return the retained records in recording order.
    #[cfg(test)]
    pub(super) fn records(&self) -> &[(Utf8PathBuf, Utf8PathBuf)] {
        &self.records
    }

    /// Return the number of retained records.
    pub(super) const fn len(&self) -> usize {
        self.records.len()
    }

    /// Return whether a record was dropped at the byte budget.
    pub(super) const fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Consume the log and return its retained records.
    pub(super) fn into_records(self) -> Vec<(Utf8PathBuf, Utf8PathBuf)> {
        self.records
    }
}

/// Return the byte budget for one analysis pass over `graph`.
///
/// The declared path bytes count every output alias and every declared
/// dependency entry once, so the budget is linear in the manifest's own path
/// data rather than in the alias and dependency counts multiplied together.
pub(super) fn missing_dependency_budget(graph: &BuildGraph) -> usize {
    let aliases: usize = graph.output_paths().map(|path| path.as_str().len()).sum();
    let dependencies: usize = graph
        .edges()
        .map(|edge| {
            edge.inputs
                .iter()
                .chain(&edge.implicit_deps)
                .chain(&edge.order_only_deps)
                .map(|dependency| dependency.as_str().len())
                .sum::<usize>()
        })
        .sum();
    aliases
        .saturating_add(dependencies)
        .saturating_mul(BUDGET_MULTIPLIER)
        .saturating_add(BUDGET_HEADROOM)
}
