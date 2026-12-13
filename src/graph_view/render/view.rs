//! Shared read-only surface over owned and borrowed graph projections.
//!
//! The public [`GraphView`] owns its strings, while
//! the `graph` command projects borrowed strings from the IR. Both implement
//! [`RenderGraph`], so every renderer adapter has one implementation over a
//! common borrowed node and edge shape.

use camino::{Utf8Path, Utf8PathBuf};

use super::super::{CommandGraphView, EdgeClass, GraphView, NodeKind};

/// A borrowed node consumed by shared renderer logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RenderNode<'a> {
    /// Path identifying the node.
    pub(crate) path: &'a Utf8Path,
    /// Whether the node is a target or a leaf source.
    pub(crate) kind: NodeKind,
    /// Identifier of the producing action, when a target.
    pub(crate) action_id: Option<&'a str>,
    /// Optional description carried by the producing action.
    pub(crate) description: Option<&'a str>,
}

/// A borrowed edge consumed by shared renderer logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RenderEdge<'a> {
    /// Source of the edge.
    pub(crate) from: &'a Utf8Path,
    /// Destination of the edge.
    pub(crate) to: &'a Utf8Path,
    /// Classification of the edge.
    pub(crate) class: EdgeClass,
}

/// Read-only graph surface shared by the owned and command projections.
pub(crate) trait RenderGraph {
    /// Return the number of nodes in the projection.
    fn node_count(&self) -> usize;

    /// Return the node at `index`, if the index is in range.
    fn node(&self, index: usize) -> Option<RenderNode<'_>>;

    /// Return the number of edges in the projection.
    fn edge_count(&self) -> usize;

    /// Return the edge at `index`, if the index is in range.
    fn edge(&self, index: usize) -> Option<RenderEdge<'_>>;

    /// Return the number of default targets.
    fn default_target_count(&self) -> usize;

    /// Return the default target at `index`, if the index is in range.
    fn default_target(&self, index: usize) -> Option<&Utf8Path>;
}

impl RenderGraph for GraphView {
    fn node_count(&self) -> usize {
        self.nodes.len()
    }

    fn node(&self, index: usize) -> Option<RenderNode<'_>> {
        self.nodes.get(index).map(|node| RenderNode {
            path: node.path.as_path(),
            kind: node.kind,
            action_id: node.action_id.as_deref(),
            description: node.description.as_deref(),
        })
    }

    fn edge_count(&self) -> usize {
        self.edges.len()
    }

    fn edge(&self, index: usize) -> Option<RenderEdge<'_>> {
        self.edges.get(index).map(|edge| RenderEdge {
            from: edge.from.as_path(),
            to: edge.to.as_path(),
            class: edge.class,
        })
    }

    fn default_target_count(&self) -> usize {
        self.default_targets.len()
    }

    fn default_target(&self, index: usize) -> Option<&Utf8Path> {
        self.default_targets.get(index).map(Utf8PathBuf::as_path)
    }
}

impl RenderGraph for CommandGraphView<'_> {
    fn node_count(&self) -> usize {
        self.nodes.len()
    }

    fn node(&self, index: usize) -> Option<RenderNode<'_>> {
        self.nodes.get(index).map(|node| RenderNode {
            path: node.path,
            kind: node.kind,
            action_id: node.action_id,
            description: node.description,
        })
    }

    fn edge_count(&self) -> usize {
        self.edges.len()
    }

    fn edge(&self, index: usize) -> Option<RenderEdge<'_>> {
        self.edges.get(index).map(|edge| RenderEdge {
            from: edge.from,
            to: edge.to,
            class: edge.class,
        })
    }

    fn default_target_count(&self) -> usize {
        self.default_targets.len()
    }

    fn default_target(&self, index: usize) -> Option<&Utf8Path> {
        self.default_targets.get(index).copied()
    }
}
