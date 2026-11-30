//! Byte budget for retained missing-dependency diagnostics.
//!
//! A missing record clones the entry alias and the unresolved path. Count
//! bounding alone still lets a long alias be copied once per absent
//! dependency, so retention also stops once the copied bytes exceed a budget
//! proportional to the graph's declared path bytes.

use super::super::graph::BuildGraph;

/// Retained bytes may not exceed this multiple of the declared path bytes.
const BUDGET_MULTIPLIER: usize = 2;

/// Fixed headroom that keeps small graphs from truncating useful records.
const BUDGET_HEADROOM: usize = 1024;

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
