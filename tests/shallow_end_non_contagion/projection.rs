//! Project a lowered build graph onto a per-node, fully resolved view.
//!
//! The non-contagion property is about edges: opting one node into a feature
//! must not change any other node's lowered build edge. Comparing raw edges
//! would miss a shared action whose recipe changed, because the edge stores only
//! an action id. The projection therefore resolves each edge's action and folds
//! it into the edge, so a change to a shared action is visible at every node
//! that uses it.
//!
//! Scope and reuse policy: local to the non-contagion test crate.

use camino::{Utf8Path, Utf8PathBuf};
use netsuke::ir::{Action, BuildEdge, BuildGraph};
use std::collections::BTreeMap;

/// One edge, keyed by its outputs, with its action resolved.
///
/// The stored edge is a clone with `action_id` cleared: the identifier is a
/// content hash that legitimately changes when the edge's or a shared action's
/// recipe changes, while every other field — including any field added to
/// `BuildEdge` later — participates in equality automatically. The resolved
/// `Action` sits beside it and compares all its fields, including any future
/// additions.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectedEdge {
    /// The edge with its action identifier cleared.
    pub edge: BuildEdge,
    /// The resolved action used by the edge, or `None` when the graph lacks it.
    pub action: Option<Action>,
}

impl ProjectedEdge {
    /// Project `edge` with its action resolved from `graph`.
    fn project(graph: &BuildGraph, edge: &BuildEdge) -> Self {
        let mut normalized = edge.clone();
        normalized.action_id.clear();
        Self {
            edge: normalized,
            action: graph.actions.get(&edge.action_id).cloned(),
        }
    }
}

/// The whole-graph projection: every edge keyed by explicit outputs, plus the
/// default targets and the action key set.
#[derive(Debug, Clone, PartialEq)]
pub struct Projection {
    /// Each edge, keyed by its first explicit output.
    pub edges: BTreeMap<Utf8PathBuf, ProjectedEdge>,
    /// The graph's default targets, in order.
    pub default_targets: Vec<Utf8PathBuf>,
    /// The set of action identifiers the graph holds.
    pub action_keys: Vec<String>,
}

impl Projection {
    /// Project `graph` into a comparable per-node view.
    ///
    /// Each edge is keyed by its *first* explicit output, which is the node's
    /// canonical name; the graph's own output index aliases every explicit and
    /// implicit output to the same edge, so keying by the canonical name keeps
    /// one entry per node.
    #[must_use]
    pub fn of(graph: &BuildGraph) -> Self {
        let mut edges = BTreeMap::new();
        for edge in graph.edges() {
            if let Some(output) = edge.explicit_outputs.first() {
                edges.insert(output.clone(), ProjectedEdge::project(graph, edge));
            }
        }
        let mut action_keys: Vec<String> = graph.actions.keys().cloned().collect();
        action_keys.sort();
        Self {
            edges,
            default_targets: graph.default_targets.clone(),
            action_keys,
        }
    }

    /// Return the projection for one node, or `None` when the graph lacks it.
    #[must_use]
    pub fn node(&self, output: &Utf8Path) -> Option<&ProjectedEdge> {
        self.edges.get(output)
    }

    /// Return every node's output path, sorted.
    #[must_use]
    pub fn node_paths(&self) -> Vec<Utf8PathBuf> {
        self.edges.keys().cloned().collect()
    }

    /// Return the nodes whose projection differs from `other`'s for the same
    /// node, naming each.
    #[must_use]
    pub fn differing_nodes(&self, other: &Self) -> Vec<Utf8PathBuf> {
        let mut differing: Vec<Utf8PathBuf> = self
            .edges
            .iter()
            .filter(|&(output, edge)| other.edges.get(output) != Some(edge))
            .map(|(output, _)| output.clone())
            .collect();
        for output in other.edges.keys() {
            if !self.edges.contains_key(output) {
                differing.push(output.clone());
            }
        }
        differing.sort();
        differing.dedup();
        differing
    }
}
