//! Cycle detection utilities for the IR target graph.
//!
//! The public entry point is [`analyse`], which accepts the canonical
//! [`BuildGraph`] produced by IR lowering and
//! returns a [`CycleDetectionReport`].  The report carries an optional
//! detected cycle — an ordered, canonicalized list of paths — together
//! with any dependencies referenced by a target but absent from the map.
//! Explicit inputs, implicit dependencies, and order-only dependencies all
//! participate because each must be schedulable. Retained missing-dependency
//! records are bounded by a byte budget proportional to the declared paths, so
//! a long output alias cannot be copied once per absent dependency.
//!
//! Traversal state is owned by the private [`CycleDetector`] struct in the
//! sibling `detector` module; the iteration walks every output alias in
//! the index and resolves its canonical edge through the arena. Detected
//! cycles are normalized by [`support::canonicalize_cycle`] to produce deterministic
//! error messages regardless of traversal order.  Consumed by
//! [`super::from_manifest`] after the full target map is constructed.

use camino::Utf8PathBuf;

use super::graph::BuildGraph;

#[cfg(test)]
mod property_tests;

#[cfg(test)]
mod participation_tests;

pub(super) mod support;

mod detector;

mod diagnostics;

mod scan_counter;
use self::detector::CycleDetector;
use self::detector::VisitState;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod alias_regression_tests;

#[cfg(test)]
mod test_fixtures;

/// The result of a cycle-detection pass over the target graph.
///
/// `cycle` is `Some` when a dependency cycle was found; the vec holds the
/// cycle's nodes in canonical order, with the first node repeated as the
/// last element.  `missing_dependencies` lists unresolved dependencies
/// encountered before the first detected cycle.
pub(crate) struct CycleDetectionReport {
    /// A detected cycle path, when one was found.
    pub(crate) cycle: Option<Vec<Utf8PathBuf>>,
    /// Dependencies referenced by a target but absent from the graph, bounded
    /// by the diagnostic byte budget.
    pub(crate) missing_dependencies: Vec<(Utf8PathBuf, Utf8PathBuf)>,
    /// Whether a record was dropped at the diagnostic byte budget.
    pub(crate) truncated: bool,
}

/// Detect cycles and collect missing dependencies in `graph`.
///
/// Performs a depth-first traversal of each [`BuildEdge`](super::BuildEdge)'s
/// `inputs`, `implicit_deps`, and `order_only_deps`.
///
/// Returns any detected cycle path and missing dependencies encountered
/// before that cycle. Missing dependencies are collected, not logged; the
/// caller decides how to report them. Retention stops at a byte budget
/// proportional to the graph's declared paths, and a truncated report emits a
/// warning.
pub(crate) fn analyse(graph: &BuildGraph) -> CycleDetectionReport {
    let mut detector = CycleDetector::new(graph);
    let cycle = detector.detect();
    let truncated = detector.missing_dependencies.is_truncated();
    if truncated {
        tracing::warn!(
            retained_records = detector.missing_dependencies.len(),
            "missing-dependency diagnostics truncated at the byte budget",
        );
    }
    CycleDetectionReport {
        cycle,
        missing_dependencies: detector.missing_dependencies.into_records(),
        truncated,
    }
}

/// Return whether `targets` contains any dependency cycle.
///
/// This drives [`CycleDetector`]'s production traversal in boolean mode.
#[cfg(kani)]
pub(crate) fn contains_cycle(graph: &BuildGraph) -> bool {
    CycleDetector::new(graph).detect_presence()
}

#[cfg(kani)]
mod verification;
