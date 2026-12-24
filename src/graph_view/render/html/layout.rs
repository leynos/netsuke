//! Hand-rolled topological-depth layered layout for the HTML renderer.
//!
//! The layout places sources at depth 0 and assigns each downstream node a
//! depth one greater than the maximum depth of any predecessor. Cycles are
//! rejected upstream by [`BuildGraph::from_manifest`](crate::ir::BuildGraph),
//! so the depth computation does not need a cycle-breaking pass beyond a
//! defensive cache insert.

use std::collections::BTreeMap;

use camino::Utf8Path;

use super::super::super::budget::{DEFAULT_MAX_PROJECTED_EDGES, DEFAULT_MAX_PROJECTION_REFERENCES};
use super::super::view::RenderGraph;

/// Horizontal spacing between depth columns, in pixels.
pub(super) const COL_WIDTH: i32 = 240;
/// Vertical spacing between rows within a column, in pixels.
pub(super) const ROW_HEIGHT: i32 = 70;
/// Width of a node body, in pixels.
pub(super) const NODE_WIDTH: i32 = 200;
/// Height of a node body, in pixels.
pub(super) const NODE_HEIGHT: i32 = 44;
/// Half the node height, used to centre the vertical axis.
pub(super) const NODE_HEIGHT_HALF: i32 = NODE_HEIGHT >> 1;
/// Padding between the canvas edge and the outermost nodes, in pixels.
pub(super) const MARGIN: i32 = 24;

// The renderer admits no more columns than the edge ceiling and no more rows
// than the reference ceiling, so no canvas coordinate can leave `i32`. Raising
// either ceiling far enough to break that fails the build here.
const _: () = assert!(
    axis_fits_canvas(DEFAULT_MAX_PROJECTED_EDGES, COL_WIDTH),
    "the edge ceiling admits horizontal coordinates beyond i32"
);
const _: () = assert!(
    axis_fits_canvas(DEFAULT_MAX_PROJECTION_REFERENCES, ROW_HEIGHT),
    "the reference ceiling admits vertical coordinates beyond i32"
);

/// Report whether an axis of `elements` slots, `spacing` pixels apart, fits.
///
/// The slot count is rounded up to a power of two, and one column of slack
/// covers the node body and both margins.
const fn axis_fits_canvas(elements: usize, spacing: i32) -> bool {
    let Some(slots) = 2_i32.checked_pow(elements.ilog2().saturating_add(1)) else {
        return false;
    };
    let Some(extent) = slots.checked_mul(spacing) else {
        return false;
    };
    extent
        .checked_add(COL_WIDTH.saturating_add(MARGIN.saturating_mul(2)))
        .is_some()
}

/// A cursor position on the drawing canvas.
#[derive(Debug, Clone, Copy)]
pub(super) struct Position {
    /// Horizontal position, in pixels.
    pub x: i32,
    /// Vertical position, in pixels.
    pub y: i32,
}

/// Compute positions for every node, laid out left-to-right by depth.
pub(super) fn layout_positions(view: &dyn RenderGraph) -> BTreeMap<&Utf8Path, Position> {
    let predecessors = collect_predecessors(view);
    let depths = compute_depths(view, &predecessors);
    let by_depth = group_by_depth(view, &depths);
    assign_positions(&by_depth)
}

/// Compute the layout depth of every node from its predecessors.
fn compute_depths<'a>(
    view: &'a dyn RenderGraph,
    predecessors: &BTreeMap<&'a Utf8Path, Vec<&'a Utf8Path>>,
) -> BTreeMap<&'a Utf8Path, i32> {
    let mut depths = BTreeMap::new();
    for node in (0..view.node_count()).filter_map(|index| view.node(index)) {
        compute_depth(node.path, predecessors, &mut depths);
    }
    depths
}

/// Group every node path by its computed layout depth.
fn group_by_depth<'a>(
    view: &'a dyn RenderGraph,
    depths: &BTreeMap<&'a Utf8Path, i32>,
) -> BTreeMap<i32, Vec<&'a Utf8Path>> {
    let mut by_depth: BTreeMap<i32, Vec<&'a Utf8Path>> = BTreeMap::new();
    for node in (0..view.node_count()).filter_map(|index| view.node(index)) {
        let depth = depths.get(node.path).copied().unwrap_or(0);
        by_depth.entry(depth).or_default().push(node.path);
    }
    by_depth
}

/// Assign a canvas position to every path in each depth column.
fn assign_positions<'a>(
    by_depth: &BTreeMap<i32, Vec<&'a Utf8Path>>,
) -> BTreeMap<&'a Utf8Path, Position> {
    by_depth
        .iter()
        .flat_map(|(&depth, paths)| {
            paths.iter().enumerate().map(move |(row, path)| {
                (
                    *path,
                    Position {
                        x: MARGIN + depth * COL_WIDTH,
                        // `row * ROW_HEIGHT` fits in i32 for any realistic graph.
                        y: MARGIN + i32::try_from(row).unwrap_or(i32::MAX) * ROW_HEIGHT,
                    },
                )
            })
        })
        .collect()
}

/// Group every edge destination with its direct source nodes.
pub(super) fn collect_predecessors(view: &dyn RenderGraph) -> BTreeMap<&Utf8Path, Vec<&Utf8Path>> {
    let mut preds: BTreeMap<&Utf8Path, Vec<&Utf8Path>> = BTreeMap::new();
    for index in 0..view.edge_count() {
        if let Some(edge) = view.edge(index) {
            preds.entry(edge.to).or_default().push(edge.from);
        }
    }
    preds
}

/// Return the depth of `path`: one greater than its deepest predecessor.
fn compute_depth<'a>(
    path: &'a Utf8Path,
    predecessors: &BTreeMap<&'a Utf8Path, Vec<&'a Utf8Path>>,
    cache: &mut BTreeMap<&'a Utf8Path, i32>,
) -> i32 {
    if let Some(depth) = cache.get(path) {
        return *depth;
    }
    // Keep one frame per active path. Visiting predecessors in their original
    // order preserves the provisional zero used for synthetic back edges.
    let frame = |node: &'a Utf8Path| {
        let inputs = predecessors.get(node).map_or(&[][..], Vec::as_slice);
        (node, inputs.iter().copied(), 0_i32)
    };
    cache.insert(path, 0);
    let mut stack = vec![frame(path)];
    while let Some((node, mut inputs, depth)) = stack.pop() {
        if let Some(input) = inputs.next() {
            if let Some(known) = cache.get(input) {
                stack.push((node, inputs, depth.max(known.saturating_add(1))));
            } else {
                cache.insert(input, 0);
                stack.push((node, inputs, depth));
                stack.push(frame(input));
            }
        } else {
            cache.insert(node, depth);
            if let Some((_, _, parent_depth)) = stack.last_mut() {
                *parent_depth = (*parent_depth).max(depth.saturating_add(1));
            } else {
                return depth;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    //! Unit tests for the deterministic layered graph layout.

    use super::*;
    use camino::Utf8PathBuf;

    #[test]
    fn compute_depth_terminates_for_synthetic_cycle() {
        let a = Utf8PathBuf::from("a");
        let b = Utf8PathBuf::from("b");
        let mut predecessors: BTreeMap<&Utf8Path, Vec<&Utf8Path>> = BTreeMap::new();
        predecessors.insert(a.as_path(), vec![b.as_path()]);
        predecessors.insert(b.as_path(), vec![a.as_path()]);
        let mut cache = BTreeMap::new();

        let depth = compute_depth(a.as_path(), &predecessors, &mut cache);

        assert_eq!(depth, 2);
        assert_eq!(cache.get(a.as_path()), Some(&2));
        assert_eq!(cache.get(b.as_path()), Some(&1));
    }
}
