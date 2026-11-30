//! Byte-bounded retention of missing-dependency diagnostics.
//!
//! A missing record clones the entry alias and the unresolved path. Count
//! bounding alone still lets a long alias be copied once per absent
//! dependency, so retention also stops once the copied bytes exceed a budget
//! proportional to the path bytes the traversal has already examined. The
//! detector reports each examined path to this log inside its one dependency
//! scan, so the budget adds no second pass over the dependency lists. Keeping
//! the state in its own type lets the detector stay within the repository's
//! file-size cap.

use camino::{Utf8Path, Utf8PathBuf};

/// Retained bytes may not exceed this multiple of the examined path bytes.
const BUDGET_MULTIPLIER: usize = 2;

/// Fixed headroom that keeps small graphs from truncating useful records.
const BUDGET_HEADROOM: usize = 1024;

/// Missing-dependency records retained for one analysis pass.
#[derive(Debug, Default)]
pub(super) struct MissingDependencyLog {
    /// The retained `(dependent, missing_dependency)` pairs.
    records: Vec<(Utf8PathBuf, Utf8PathBuf)>,
    /// Path bytes examined by the traversal so far.
    declared_bytes: usize,
    /// Bytes currently retained in `records`.
    retained_bytes: usize,
    /// Whether a record was dropped because the byte budget was reached.
    truncated: bool,
}

impl MissingDependencyLog {
    /// Clear the retained records, accumulated bytes, and truncation state.
    pub(super) fn reset(&mut self) {
        self.records.clear();
        self.declared_bytes = 0;
        self.retained_bytes = 0;
        self.truncated = false;
    }

    /// Count `path` as examined by the traversal.
    ///
    /// The detector calls this for each entry alias and each dependency entry
    /// while it walks them, so the budget tracks work already being done.
    pub(super) fn observe_path(&mut self, path: &Utf8Path) {
        self.declared_bytes = self.declared_bytes.saturating_add(path.as_str().len());
    }

    /// Record `dep` as missing from the edge entered by `alias`.
    ///
    /// Once a record does not fit the budget, truncation is sticky: no later
    /// record is retained, so the log keeps a prefix of the examined entries.
    pub(super) fn record(&mut self, alias: &Utf8Path, dep: &Utf8Path) {
        if self.truncated {
            return;
        }
        let record_bytes = alias.as_str().len().saturating_add(dep.as_str().len());
        let retained = self.retained_bytes.saturating_add(record_bytes);
        if retained > budget_for(self.declared_bytes) {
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

/// Return the retained-byte budget for the path bytes examined so far.
pub(super) const fn budget_for(declared_bytes: usize) -> usize {
    declared_bytes
        .saturating_mul(BUDGET_MULTIPLIER)
        .saturating_add(BUDGET_HEADROOM)
}
