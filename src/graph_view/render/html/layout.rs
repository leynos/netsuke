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
pub(super) const fn axis_fits_canvas(elements: usize, spacing: i32) -> bool {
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
    use proptest::collection::vec;
    use proptest::prelude::*;
    use rstest::rstest;

    /// Predecessor map keyed by destination, as `collect_predecessors` builds it.
    type PredecessorMap = BTreeMap<&'static Utf8Path, Vec<&'static Utf8Path>>;

    /// Node names for the property test, few enough that sharing and cycles recur.
    static NODE_NAMES: &[&str] = &["n0", "n1", "n2", "n3", "n4", "n5"];
    /// Largest number of inputs generated for one node in the property test.
    const MAX_INPUTS: usize = 3;

    /// Return the path for a static node name.
    fn node(name: &'static str) -> &'static Utf8Path {
        Utf8Path::new(name)
    }

    /// Build a predecessor map from `(from, to)` edges, keeping their order.
    ///
    /// Edge order fixes each destination's input order, which decides the visit
    /// order, so the named cases state it explicitly.
    fn predecessor_map(edges: &[(&'static str, &'static str)]) -> PredecessorMap {
        let mut predecessors: PredecessorMap = BTreeMap::new();
        for &(from, to) in edges {
            predecessors.entry(node(to)).or_default().push(node(from));
        }
        predecessors
    }

    /// Build a predecessor map from one input list per entry of `NODE_NAMES`.
    ///
    /// Empty lists are omitted, as `collect_predecessors` never stores one.
    fn predecessor_map_from_lists(lists: &[Vec<&'static str>]) -> PredecessorMap {
        NODE_NAMES
            .iter()
            .copied()
            .zip(lists)
            .filter(|(_, inputs)| !inputs.is_empty())
            .map(|(owner, inputs)| (node(owner), inputs.iter().map(|&i| node(i)).collect()))
            .collect()
    }

    /// Build an expected depth cache from `(name, depth)` pairs.
    fn expected_cache(entries: &[(&'static str, i32)]) -> BTreeMap<&'static Utf8Path, i32> {
        entries.iter().map(|&(n, d)| (node(n), d)).collect()
    }

    /// Return the depth of `path` by the recursive traversal this module replaced.
    ///
    /// The body is the former `origin/main` recursion, kept as the oracle.
    fn compute_depth_recursive<'a>(
        path: &'a Utf8Path,
        predecessors: &BTreeMap<&'a Utf8Path, Vec<&'a Utf8Path>>,
        cache: &mut BTreeMap<&'a Utf8Path, i32>,
    ) -> i32 {
        if let Some(depth) = cache.get(path) {
            return *depth;
        }
        // Insert 0 first to break any unexpected cycle defensively.
        cache.insert(path, 0);
        let depth = predecessors.get(path).map_or(0, |preds| {
            preds
                .iter()
                .map(|pred| compute_depth_recursive(pred, predecessors, cache))
                .max()
                .map_or(0, |m| m.saturating_add(1))
        });
        cache.insert(path, depth);
        depth
    }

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

    /// A node with a shallow and a deep predecessor takes the deep depth plus one.
    ///
    /// Scenario: `join` takes `src` (depth 0) and `c` (depth 2 on `a -> b -> c`)
    /// in either edge order. Invariant: depth(join) is 3 whatever the order.
    #[rstest]
    #[case::shallow_input_first(&[("src", "join"), ("a", "b"), ("b", "c"), ("c", "join")])]
    #[case::deep_input_first(&[("a", "b"), ("b", "c"), ("c", "join"), ("src", "join")])]
    fn fan_in_takes_deepest_predecessor_in_either_input_order(
        #[case] edges: &'static [(&'static str, &'static str)],
    ) {
        let predecessors = predecessor_map(edges);
        let mut cache = BTreeMap::new();

        let depth = compute_depth(node("join"), &predecessors, &mut cache);

        assert_eq!(depth, 3, "join must be the deepest input (c at 2) plus one");
        assert_eq!(
            cache,
            expected_cache(&[("a", 0), ("b", 1), ("c", 2), ("join", 3), ("src", 0)]),
            "the cache must hold the depth of every node reached from join"
        );
    }

    /// A deeper predecessor still wins when a shallower one is already cached.
    ///
    /// Scenario: `src` is computed first, then `join` meets the cached `src`
    /// after its deep input `c`. Invariant: a cached input is combined by taking
    /// the maximum, so the shallow value cannot replace depth 3.
    #[test]
    fn fan_in_keeps_deepest_depth_when_shallow_predecessor_is_cached() {
        let predecessors =
            predecessor_map(&[("a", "b"), ("b", "c"), ("c", "join"), ("src", "join")]);
        let mut cache = BTreeMap::new();
        compute_depth(node("src"), &predecessors, &mut cache);

        let depth = compute_depth(node("join"), &predecessors, &mut cache);

        assert_eq!(depth, 3, "cached shallow input must not lower join");
        assert_eq!(
            cache,
            expected_cache(&[("a", 0), ("b", 1), ("c", 2), ("join", 3), ("src", 0)]),
            "the cache must match the fresh-cache result for every node"
        );
    }

    /// A node shared by two roots is computed once and read from the cache.
    ///
    /// Scenario: `x` has inputs `b` (depth 1) and `q` (depth 0), so depth(x) is
    /// 2, and `y` and `z` both take `x`. Invariant: whichever root runs first,
    /// `x` is cached at 2, both roots report 3, and the final cache is the same.
    #[rstest]
    #[case::y_root_first("y", "z")]
    #[case::z_root_first("z", "y")]
    fn shared_node_is_cached_and_seen_identically_by_both_roots(
        #[case] first: &'static str,
        #[case] second: &'static str,
    ) {
        let predecessors =
            predecessor_map(&[("a", "b"), ("b", "x"), ("q", "x"), ("x", "y"), ("x", "z")]);
        let mut cache = BTreeMap::new();

        let first_depth = compute_depth(node(first), &predecessors, &mut cache);
        assert_eq!(first_depth, 3, "first root {first} must sit at depth 3");
        let cached_x = cache.get(node("x")).copied();
        assert_eq!(cached_x, Some(2), "shared x must be cached at 2");

        let second_depth = compute_depth(node(second), &predecessors, &mut cache);
        assert_eq!(second_depth, 3, "second root {second} reads cache");
        assert_eq!(
            cache,
            expected_cache(&[("a", 0), ("b", 1), ("q", 0), ("x", 2), ("y", 3), ("z", 3)]),
            "both root orders must leave the same final cache"
        );
    }

    /// A cycle through a shared predecessor yields the depths of the recursive version.
    ///
    /// Scenario: `a` and `b` form a cycle and `s` is a shared input of `a`. A
    /// node still in progress contributes its provisional zero, so the depths
    /// depend on the root. Invariant: each root matches the recursive traversal.
    #[rstest]
    #[case::root_a("a", 2, &[("a", 2), ("b", 1), ("s", 0)])]
    #[case::root_b("b", 2, &[("a", 1), ("b", 2), ("s", 0)])]
    fn cycle_through_shared_predecessor_matches_recursive_depths(
        #[case] root: &'static str,
        #[case] expected_depth: i32,
        #[case] expected_entries: &'static [(&'static str, i32)],
    ) {
        let predecessors = predecessor_map(&[("b", "a"), ("s", "a"), ("a", "b")]);
        let mut cache = BTreeMap::new();

        let depth = compute_depth(node(root), &predecessors, &mut cache);

        assert_eq!(depth, expected_depth, "root {root} must match recursion");
        assert_eq!(
            cache,
            expected_cache(expected_entries),
            "the cache after root {root} must match the recursive traversal"
        );
    }

    /// Generate, for each node in `NODE_NAMES`, a list of input names.
    fn predecessor_lists() -> impl Strategy<Value = Vec<Vec<&'static str>>> {
        let input = proptest::sample::select(NODE_NAMES);
        vec(vec(input, 0..=MAX_INPUTS), NODE_NAMES.len())
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 256,
            ..ProptestConfig::default()
        })]

        /// The iterative traversal matches the recursive reference on random graphs.
        ///
        /// Scenario: random predecessor lists over six nodes, with repeated
        /// inputs, self-loops and cycles, walked from random start nodes that
        /// share one cache per implementation. Invariant: each call returns the
        /// reference depth and leaves the reference cache behind.
        #[test]
        fn iterative_depths_match_recursive_reference(
            lists in predecessor_lists(),
            roots in vec(proptest::sample::select(NODE_NAMES), 1..=12),
        ) {
            let predecessors = predecessor_map_from_lists(&lists);
            let mut iterative_cache = BTreeMap::new();
            let mut reference_cache = BTreeMap::new();
            for root in roots {
                let actual = compute_depth(node(root), &predecessors, &mut iterative_cache);
                let expected =
                    compute_depth_recursive(node(root), &predecessors, &mut reference_cache);
                prop_assert_eq!(actual, expected, "depth of {} for lists {:?}", root, lists);
                prop_assert_eq!(&iterative_cache, &reference_cache, "cache for lists {:?}", lists);
            }
        }
    }
}
