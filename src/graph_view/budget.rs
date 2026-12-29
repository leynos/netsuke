//! Aggregate budgets for projecting a build graph and publishing its rendering.
//!
//! [`GraphView`](super::GraphView) expands every dependency/output pair into its
//! own edge. A manifest can describe that cross product compactly: two
//! independent lists of length `n` produce `n * n` edges even though the
//! manifest itself is linear. The manifest loader's budgets bound the lists,
//! not their product, so the projection measures the expanded size before it
//! allocates and refuses a graph that would exceed these fixed ceilings.
//!
//! The byte ceiling is a model of the expanded work, not an allocator or
//! resident-set measurement. It charges each projected edge's path payload and
//! a fixed structural allowance per edge, node, and map key, and it charges a
//! description once per edge because that edge's target nodes share the
//! allocation. Owned projections charge additional copies per output.
//! Deduplicated dependencies are charged once per occurrence, so the model
//! over-counts a graph with repeated input paths and remains an upper bound on
//! the expanded path and metadata text it models.
//!
//! The limits are fixed rather than configurable. They bound a diagnostic
//! command whose useful output sits far below them, and the supported manifest
//! domain stays well inside; a caller needing a different ceiling needs a
//! different API, not another configuration key. The stdlib resource-bounds
//! module is deliberately not reused: its cardinality and byte ceilings model
//! materializing template values, and its refusals belong to that domain.

use camino::Utf8Path;

use super::{all_outputs, dependency_paths};
use crate::ir::{BuildEdge, BuildGraph};
use crate::localization::{self, LocalizedMessage, keys};

/// Fixed maximum number of expanded dependency-to-output edges.
pub(crate) const DEFAULT_MAX_PROJECTED_EDGES: usize = 100_000;

/// Fixed maximum node and default-target references in one projection.
pub(crate) const DEFAULT_MAX_PROJECTION_REFERENCES: usize = 200_000;

/// Fixed maximum modelled bytes of an expanded graph projection.
pub(crate) const DEFAULT_MAX_PROJECTED_BYTES: usize = 32 * 1024 * 1024;

/// Fixed maximum bytes of a rendered DOT or HTML artefact.
pub(crate) const DEFAULT_MAX_RENDERED_BYTES: usize = 16 * 1024 * 1024;

/// Fixed maximum bytes of the JSON document that embeds a rendered artefact.
pub(crate) const DEFAULT_MAX_JSON_RESULT_BYTES: usize = 32 * 1024 * 1024;

/// Structural bytes charged for each projected edge beyond its path payload.
const EDGE_MODEL_BYTES: usize = 64;

/// Structural bytes charged for each registered node beyond its path payload.
const NODE_MODEL_BYTES: usize = 64;

/// Ceilings applied to one graph projection.
///
/// Each field is a maximum: the struct name supplies the "limit" qualifier, so
/// the fields stay free of a repeated prefix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ProjectionLimits {
    /// Maximum expanded dependency-to-output edges.
    pub(crate) edges: usize,
    /// Maximum node and default-target references.
    pub(crate) references: usize,
    /// Maximum modelled bytes.
    pub(crate) bytes: usize,
}

impl Default for ProjectionLimits {
    /// Return the fixed production ceilings.
    fn default() -> Self {
        Self {
            edges: DEFAULT_MAX_PROJECTED_EDGES,
            references: DEFAULT_MAX_PROJECTION_REFERENCES,
            bytes: DEFAULT_MAX_PROJECTED_BYTES,
        }
    }
}

/// Checked aggregate size of one projection, accumulated before allocation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ProjectionSize {
    /// Expanded dependency-to-output edges, before deduplication.
    edges: usize,
    /// Node and default-target references, before deduplication.
    references: usize,
    /// Modelled bytes of the expanded projection.
    bytes: usize,
}

impl ProjectionSize {
    /// Measure `graph` without allocating any part of the projection.
    ///
    /// An unrepresentable product or sum is recorded as [`usize::MAX`], which
    /// no production ceiling admits, rather than wrapping or panicking.
    #[must_use]
    pub(crate) fn measure(graph: &BuildGraph) -> Self {
        let mut size = Self::default();
        for edge in graph.edges() {
            size.add_edge(graph, edge);
        }
        for target in &graph.default_targets {
            size.add_node(target);
            size.references = added(size.references, 1);
        }
        size
    }

    /// Include metadata duplicated into the public owned node fields.
    ///
    /// The command measurement already includes one copy per edge. Only
    /// subsequent outputs add a copy, including implicit outputs.
    pub(super) fn measure_owned(graph: &BuildGraph) -> Self {
        let mut size = Self::measure(graph);
        for edge in graph.edges() {
            let count = added(edge.explicit_outputs.len(), edge.implicit_outputs.len());
            size.charge(multiplied(
                count.saturating_sub(1),
                metadata_bytes(graph, edge),
            ));
        }
        size
    }

    /// Describe an already materialized view by its element counts.
    ///
    /// The view's text is already owned by the caller, so no bytes are charged.
    #[must_use]
    pub(crate) const fn from_counts(edges: usize, references: usize) -> Self {
        Self {
            edges,
            references,
            bytes: 0,
        }
    }

    /// Return the expanded edge count this measurement recorded.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn edges(&self) -> usize {
        self.edges
    }

    /// Return the reference count this measurement recorded.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn references(&self) -> usize {
        self.references
    }

    /// Return the modelled byte count this measurement recorded.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn bytes(&self) -> usize {
        self.bytes
    }

    /// Refuse the measurement when any ceiling is exceeded.
    ///
    /// A measurement equal to a ceiling is admitted: the limit is an inclusive
    /// allowance, and only the next unit is refused.
    pub(crate) fn check(self, limits: ProjectionLimits) -> Result<(), GraphViewError> {
        if self.edges > limits.edges {
            return Err(GraphViewError::edge_budget(self.edges, limits.edges));
        }
        if self.references > limits.references {
            return Err(GraphViewError::reference_budget(
                self.references,
                limits.references,
            ));
        }
        if self.bytes > limits.bytes {
            return Err(GraphViewError::byte_budget(self.bytes, limits.bytes));
        }
        Ok(())
    }

    /// Charge the cross product of one edge's dependencies and outputs.
    fn add_edge(&mut self, graph: &BuildGraph, edge: &BuildEdge) {
        let output_count = added(edge.explicit_outputs.len(), edge.implicit_outputs.len());
        let dependency_count = added(
            added(edge.inputs.len(), edge.implicit_deps.len()),
            edge.order_only_deps.len(),
        );
        let pairs = multiplied(output_count, dependency_count);
        self.edges = added(self.edges, pairs);
        self.references = added(self.references, added(output_count, dependency_count));
        self.charge(multiplied(pairs, EDGE_MODEL_BYTES));

        for dependency in dependency_paths(edge) {
            self.add_node(dependency);
            self.charge(multiplied(dependency.as_str().len(), output_count));
        }

        self.charge(metadata_bytes(graph, edge));

        for output in all_outputs(edge) {
            self.add_node(output);
            let output_bytes = output.as_str().len();
            // The registry key and the metadata key each own a copy.
            self.charge(output_bytes);
            self.charge(multiplied(output_bytes, dependency_count));
        }
    }

    /// Charge one node path, its registry key, and its structural allowance.
    fn add_node(&mut self, path: &Utf8Path) {
        self.charge(path.as_str().len());
        self.charge(NODE_MODEL_BYTES);
    }

    /// Charge `amount` modelled bytes, saturating at the address-space limit.
    const fn charge(&mut self, amount: usize) {
        self.bytes = added(self.bytes, amount);
    }

    /// Charge the product of two byte factors for a boundary test.
    #[cfg(test)]
    pub(crate) const fn charge_product(&mut self, left: usize, right: usize) {
        self.charge(multiplied(left, right));
    }
}

/// Return `left * right`, or [`usize::MAX`] when the product is unrepresentable.
#[must_use]
const fn multiplied(left: usize, right: usize) -> usize {
    match left.checked_mul(right) {
        Some(product) => product,
        None => usize::MAX,
    }
}

/// Return `left + right`, or [`usize::MAX`] when the sum is unrepresentable.
#[must_use]
const fn added(left: usize, right: usize) -> usize {
    match left.checked_add(right) {
        Some(sum) => sum,
        None => usize::MAX,
    }
}

/// Measure one action identifier and its optional description in UTF-8 bytes.
fn metadata_bytes(graph: &BuildGraph, edge: &BuildEdge) -> usize {
    let action_id_bytes = edge.action_id.len();
    let description_bytes = graph
        .actions
        .get(&edge.action_id)
        .and_then(|action| action.description.as_deref())
        .map_or(0, str::len);
    added(action_id_bytes, description_bytes)
}

/// Refusal raised while projecting a [`BuildGraph`](crate::ir::BuildGraph).
#[derive(Debug, Clone, thiserror::Error)]
pub enum GraphViewError {
    /// The expanded dependency-to-output cross product exceeds the edge ceiling.
    #[error("{message}")]
    TooManyEdges {
        /// Localized diagnostic naming the ceiling and the required size.
        message: LocalizedMessage,
        /// Expanded edges the projection would materialize, or [`usize::MAX`]
        /// when the cross product is unrepresentable.
        required: usize,
        /// Edge ceiling that was exceeded.
        limit: usize,
    },
    /// The node and default-target reference count exceeds its ceiling.
    #[error("{message}")]
    ReferenceOverflow {
        /// Localized diagnostic naming the ceiling and the required size.
        message: LocalizedMessage,
        /// References the projection would register, or [`usize::MAX`] when the
        /// count is unrepresentable.
        required: usize,
        /// Reference ceiling that was exceeded.
        limit: usize,
    },
    /// The modelled projection bytes exceed the byte ceiling.
    #[error("{message}")]
    ProjectionTooLarge {
        /// Localized diagnostic naming the ceiling and the required size.
        message: LocalizedMessage,
        /// Modelled bytes the projection requires, or [`usize::MAX`] when the
        /// estimate is unrepresentable.
        required: usize,
        /// Byte ceiling that was exceeded.
        limit: usize,
    },
}

impl GraphViewError {
    /// Build the localized refusal for an exceeded edge ceiling.
    fn edge_budget(required: usize, limit: usize) -> Self {
        Self::TooManyEdges {
            message: localization::message(keys::GRAPH_PROJECTION_EDGE_BUDGET_EXCEEDED)
                .with_arg("required", required)
                .with_arg("limit", limit),
            required,
            limit,
        }
    }

    /// Build the localized refusal for an exceeded reference ceiling.
    fn reference_budget(required: usize, limit: usize) -> Self {
        Self::ReferenceOverflow {
            message: localization::message(keys::GRAPH_PROJECTION_REFERENCE_BUDGET_EXCEEDED)
                .with_arg("required", required)
                .with_arg("limit", limit),
            required,
            limit,
        }
    }

    /// Build the localized refusal for an exceeded byte ceiling.
    fn byte_budget(required: usize, limit: usize) -> Self {
        Self::ProjectionTooLarge {
            message: localization::message(keys::GRAPH_PROJECTION_BYTE_BUDGET_EXCEEDED)
                .with_arg("required", required)
                .with_arg("limit", limit),
            required,
            limit,
        }
    }
}
