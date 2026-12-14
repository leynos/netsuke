//! Borrowed graph projection used by the bounded `graph` command.
//!
//! The public [`GraphView`](super::GraphView) owns its paths and metadata so
//! library callers keep their existing interface. The command starts from a
//! [`BuildGraph`] it will not mutate, so it projects borrowed paths and action
//! metadata instead of cloning them per edge. Both projections feed the shared
//! read-only renderer logic.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use camino::{Utf8Path, Utf8PathBuf};

use super::budget::{GraphViewError, ProjectionLimits, ProjectionSize};
use super::{EdgeClass, NodeKind, all_outputs, dependency_paths};
use crate::ir::{BuildEdge, BuildGraph};

/// Borrowed deterministic projection consumed by the command renderers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandGraphView<'a> {
    /// Targets built when no explicit target is requested, sorted lexically.
    pub(crate) default_targets: Vec<&'a Utf8Path>,
    /// Every node referenced by the graph, sorted by path.
    pub(crate) nodes: Vec<CommandNode<'a>>,
    /// Every edge, sorted by `(from, to, class)`.
    pub(crate) edges: Vec<CommandEdge<'a>>,
}

/// A borrowed node in the command's rendered graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CommandNode<'a> {
    /// Path identifying the node.
    pub(crate) path: &'a Utf8Path,
    /// Whether the node is a target or a leaf source.
    pub(crate) kind: NodeKind,
    /// Identifier of the producing action, when a target.
    pub(crate) action_id: Option<&'a str>,
    /// Optional description carried by the producing action.
    pub(crate) description: Option<&'a str>,
}

/// A borrowed directed edge in the command's rendered graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CommandEdge<'a> {
    /// Source of the edge.
    pub(crate) from: &'a Utf8Path,
    /// Destination of the edge.
    pub(crate) to: &'a Utf8Path,
    /// Classification of the edge.
    pub(crate) class: EdgeClass,
}

impl Ord for CommandEdge<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.from, self.to, self.class).cmp(&(other.from, other.to, other.class))
    }
}

impl PartialOrd for CommandEdge<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<'a> CommandGraphView<'a> {
    /// Project `graph` under the fixed command ceilings.
    ///
    /// # Errors
    ///
    /// Returns [`GraphViewError`] when the projection exceeds a fixed edge,
    /// reference, or byte ceiling.
    pub(crate) fn try_from_build_graph(graph: &'a BuildGraph) -> Result<Self, GraphViewError> {
        Self::try_from_build_graph_with_limits(graph, ProjectionLimits::default())
    }

    /// Project `graph` under explicit ceilings for boundary tests.
    ///
    /// # Errors
    ///
    /// Returns [`GraphViewError`] when the projection exceeds `limits`.
    pub(crate) fn try_from_build_graph_with_limits(
        graph: &'a BuildGraph,
        limits: ProjectionLimits,
    ) -> Result<Self, GraphViewError> {
        ProjectionSize::measure(graph).check(limits)?;
        Ok(Self::project(graph))
    }

    /// Materialize the borrowed projection after its size has been admitted.
    fn project(graph: &'a BuildGraph) -> Self {
        let mut builder = ProjectionBuilder::default();
        for edge in graph.edges() {
            builder.register_edge(graph, edge);
        }
        let mut default_targets: Vec<&'a Utf8Path> = graph
            .default_targets
            .iter()
            .map(Utf8PathBuf::as_path)
            .collect();
        default_targets.sort_unstable();
        default_targets.dedup();
        Self {
            default_targets,
            nodes: builder.nodes.into_values().collect(),
            edges: builder.edges.into_iter().collect(),
        }
    }
}

/// Accumulates the borrowed projection while each edge is registered.
///
/// The builder owns the mutable projection state, so one registration method
/// can update nodes and edges without threading several mutable references
/// through every helper.
#[derive(Default)]
struct ProjectionBuilder<'a> {
    /// Nodes keyed by their representative path spelling.
    nodes: BTreeMap<&'a Utf8Path, CommandNode<'a>>,
    /// Edges keyed by their endpoints and class.
    edges: BTreeSet<CommandEdge<'a>>,
    /// One representative spelling per component-normalized path.
    spellings: HashMap<PathKey, &'a Utf8Path>,
}

impl<'a> ProjectionBuilder<'a> {
    /// Register one canonical edge's nodes and dependency-output edges.
    fn register_edge(&mut self, graph: &'a BuildGraph, edge: &'a BuildEdge) {
        let action = graph.actions.get(&edge.action_id);
        let action_id = Some(edge.action_id.as_str());
        let description = action.and_then(|metadata| metadata.description.as_deref());
        let outputs: Vec<&'a Utf8Path> = all_outputs(edge)
            .map(|output| self.claim_spelling(output.as_path()))
            .collect();
        for &path in &outputs {
            self.nodes.insert(
                path,
                CommandNode {
                    path,
                    kind: NodeKind::Target {
                        phony: edge.phony,
                        always: edge.always,
                    },
                    action_id,
                    description,
                },
            );
        }
        for dependency in dependency_paths(edge) {
            let path = self.claim_spelling(dependency.as_path());
            self.nodes.entry(path).or_insert(CommandNode {
                path,
                kind: NodeKind::Source,
                action_id: None,
                description: None,
            });
        }
        let implicit: BTreeSet<&'a Utf8Path> = edge
            .implicit_outputs
            .iter()
            .map(|output| self.claim_spelling(output.as_path()))
            .collect();
        self.insert_dependency_edges(edge.inputs.as_slice(), &outputs, |path| {
            if implicit.contains(path) {
                EdgeClass::ImplicitOutput
            } else {
                EdgeClass::Explicit
            }
        });
        self.insert_dependency_edges(edge.implicit_deps.as_slice(), &outputs, |_| {
            EdgeClass::ImplicitDep
        });
        self.insert_dependency_edges(edge.order_only_deps.as_slice(), &outputs, |_| {
            EdgeClass::OrderOnly
        });
    }

    /// Insert one edge from every dependency to every output.
    fn insert_dependency_edges(
        &mut self,
        dependencies: &'a [Utf8PathBuf],
        outputs: &[&'a Utf8Path],
        class_for: impl Fn(&Utf8Path) -> EdgeClass,
    ) {
        for dependency in dependencies {
            let from = self.claim_spelling(dependency.as_path());
            for &output in outputs {
                self.edges.insert(CommandEdge {
                    from,
                    to: output,
                    class: class_for(output),
                });
            }
        }
    }

    /// Return the representative spelling for `path`, recording the first seen.
    fn claim_spelling(&mut self, path: &'a Utf8Path) -> &'a Utf8Path {
        let key: PathKey = path.components().map(|c| c.as_str().to_owned()).collect();
        self.spellings.entry(key).or_insert(path)
    }
}

/// Component-normalized key: each path is compared by its sequence of
/// components, so `a/./b` and `a/b` collapse to one logical path.
type PathKey = Vec<String>;
