//! Seeded faults that the comparator must reject.
//!
//! A property that passes is only evidence if the oracle would fail on a real
//! violation. These faults mutate an annotated graph so a neighbour's shared
//! action changes, and the comparator must reject each one — naming the
//! neighbour. A seeded fault that passed would mean the property is vacuous.
//!
//! Scope and reuse policy: local to the non-contagion test crate.

use camino::{Utf8Path, Utf8PathBuf};
use netsuke::ir::{BuildEdge, BuildGraph};

/// A fault that changes a neighbour's shared action.
#[derive(Debug, Clone)]
pub struct SeededFault {
    /// A human-readable description of the corruption.
    pub description: &'static str,
    /// The neighbour the fault must be reported against.
    pub neighbour: Utf8PathBuf,
}

/// Seed the fault into `graph`, changing the shared action a neighbour uses.
///
/// The `restat` flag is flipped on every action a neighbour edge references, so
/// a projection that folds the resolved action into the edge sees the change.
/// An edge that referenced a missing action is left alone, which keeps the fault
/// from masking its own precondition.
///
/// # Errors
///
/// Returns an error when no neighbour edge is found, since a fault that changed
/// nothing would prove nothing.
pub fn seed_restat_on_neighbour(
    graph: &mut BuildGraph,
    neighbour: &Utf8Path,
) -> anyhow::Result<SeededFault> {
    let action_id = neighbour_action_id(graph, neighbour)?;
    let Some(action) = graph.actions.get_mut(&action_id) else {
        anyhow::bail!("the neighbour {neighbour} should reference an existing action");
    };
    action.restat = !action.restat;
    Ok(SeededFault {
        description: "a neighbour's shared action had its restat flag flipped",
        neighbour: neighbour.to_path_buf(),
    })
}

/// Return the action id the edge producing `neighbour` references.
fn neighbour_action_id(graph: &BuildGraph, neighbour: &Utf8Path) -> anyhow::Result<String> {
    graph
        .target_for_output(neighbour)
        .map(|(_, edge): (_, &BuildEdge)| edge.action_id.clone())
        .ok_or_else(|| anyhow::anyhow!("the neighbour {neighbour} should be a node in the graph"))
}
