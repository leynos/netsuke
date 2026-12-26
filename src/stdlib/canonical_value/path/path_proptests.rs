//! Property tests over refusal paths of any shape.
//!
//! A path mixes item and member edges in any order, and a long name may sit on
//! any edge. These properties cover what the fixed examples cannot: that the
//! rendering rule, the borrowing of names and the silence about elided names
//! hold wherever that name falls.

use proptest::prelude::*;

use super::{PathRef, PathStep};

/// Edges past which the middle of a path is omitted.
const WHOLE: usize = 8;

/// Edges kept at each end of a path whose middle is omitted.
const KEPT: usize = 3;

/// One generated edge, owning the name that the path under test borrows.
#[derive(Clone, Debug)]
enum Edge {
    /// A sequence index.
    Item(usize),
    /// A mapping member name.
    Member(String),
}

/// Generate a member name, either short or up to 16 KiB long.
fn name() -> impl Strategy<Value = String> {
    prop_oneof![
        prop::collection::vec(any::<char>(), 0..8)
            .prop_map(|characters| characters.into_iter().collect()),
        (any::<char>(), 1_usize..4096).prop_map(|(character, count)| {
            std::iter::repeat_n(character, count).collect::<String>()
        }),
    ]
}

/// Generate a path of up to twenty edges, mixed in any order.
fn edges() -> impl Strategy<Value = Vec<Edge>> {
    let edge = prop_oneof![
        any::<usize>().prop_map(Edge::Item),
        name().prop_map(Edge::Member)
    ];
    prop::collection::vec(edge, 0..=20)
}

/// Extend `parent` by `rest` as traversal does, then observe the whole path.
///
/// Each link borrows the one before it, so the chain lives only as long as
/// this recursion.
fn with_path<T>(parent: PathRef<'_>, rest: &[Edge], observe: impl FnOnce(PathRef<'_>) -> T) -> T {
    match rest.split_first() {
        None => observe(parent),
        Some((Edge::Item(index), tail)) => with_path(parent.with_item(*index), tail, observe),
        Some((Edge::Member(key), tail)) => with_path(parent.with_member(key), tail, observe),
    }
}

/// Render `edges` in full by the documented form of each edge.
fn reference_steps(edges: &[Edge]) -> String {
    edges
        .iter()
        .map(|edge| match edge {
            Edge::Item(index) => format!("[{index}]"),
            Edge::Member(key) => format!("[{key:?}]"),
        })
        .collect()
}

/// Render `edges` by the documented rule, independently of the implementation.
fn reference(edges: &[Edge]) -> String {
    if edges.is_empty() {
        return "<root>".to_owned();
    }
    if edges.len() <= WHOLE {
        return reference_steps(edges);
    }
    let (head, rest) = edges.split_at(KEPT);
    let (middle, tail) = rest.split_at(rest.len() - KEPT);
    format!(
        "{} … ({} more) … {}",
        reference_steps(head),
        middle.len(),
        reference_steps(tail)
    )
}

/// Report whether `step` is `edge`, sharing the storage of a member name.
fn is_borrowed_from(step: &PathStep<'_>, edge: &Edge) -> bool {
    match (step, edge) {
        (PathStep::Item(found), Edge::Item(index)) => found == index,
        (PathStep::Member(found), Edge::Member(key)) => std::ptr::eq(*found, key.as_str()),
        _ => false,
    }
}

/// Lengthen every name in the middle that rendering omits.
fn with_other_elided_names(edges: &[Edge]) -> Vec<Edge> {
    let last_elided = edges.len().saturating_sub(KEPT);
    edges
        .iter()
        .enumerate()
        .map(|(position, edge)| match edge {
            Edge::Member(key) if (KEPT..last_elided).contains(&position) => {
                Edge::Member(format!("{key}-changed"))
            }
            other => other.clone(),
        })
        .collect()
}

proptest! {
    /// Any path renders by the documented rule.
    #[test]
    fn a_path_renders_by_the_elision_rule(edges in edges()) {
        let rendered = with_path(PathRef::root(), &edges, |path| path.render());
        prop_assert_eq!(rendered, reference(&edges), "the elision rule must hold");
    }

    /// Every collected step keeps its place and borrows its original name.
    #[test]
    fn every_collected_name_shares_its_original_storage(edges in edges()) {
        let is_borrowed = with_path(PathRef::root(), &edges, |path| {
            let snapshot = path.to_snapshot_path();
            snapshot.steps.len() == edges.len()
                && snapshot
                    .steps
                    .iter()
                    .zip(&edges)
                    .all(|(step, edge)| is_borrowed_from(step, edge))
        });
        prop_assert!(is_borrowed, "a step was copied, lost or moved");
    }

    /// Names in the omitted middle cannot change the text.
    #[test]
    fn elided_names_do_not_reach_the_text(
        edges in edges().prop_filter("the middle must be omitted", |edges| edges.len() > WHOLE)
    ) {
        let changed = with_other_elided_names(&edges);
        let before = with_path(PathRef::root(), &edges, |path| path.render());
        let after = with_path(PathRef::root(), &changed, |path| path.render());
        prop_assert_eq!(before, after, "an omitted name reached the text");
    }
}
