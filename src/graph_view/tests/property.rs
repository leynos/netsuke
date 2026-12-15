//! Property tests for [`crate::graph_view::GraphView`]: the projected view
//! and its renderings must be invariant under graph insertion order.

use std::io::Write as _;

use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

use crate::graph_view::CommandGraphView;
use crate::graph_view::budget::{GraphViewError, ProjectionLimits};
use crate::graph_view::render::{ArtifactBudgetError, BoundedBuffer};
use crate::ir::BuildGraph;

use super::support::{EdgeFixture, add_edge, make_action, project, render_dot, render_html};

/// Build one edge whose outputs and inputs multiply to the cross product.
fn cross_product_graph(output_count: usize, dependency_count: usize) -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph.actions.insert("a".into(), make_action(None));
    let input_names: Vec<String> = (0..dependency_count)
        .map(|index| format!("in/{index}"))
        .collect();
    let output_names: Vec<String> = (0..output_count)
        .map(|index| format!("out/{index}"))
        .collect();
    let inputs: Vec<&str> = input_names.iter().map(String::as_str).collect();
    let outputs: Vec<&str> = output_names.iter().map(String::as_str).collect();
    add_edge(
        &mut graph,
        EdgeFixture {
            action_id: "a",
            inputs: &inputs,
            explicit_outputs: &outputs,
            ..EdgeFixture::default()
        },
    );
    graph
}

#[derive(Debug, Clone)]
struct EdgeSpec {
    action_id: String,
    inputs: Vec<String>,
    implicit_deps: Vec<String>,
    explicit_outputs: Vec<String>,
    implicit_outputs: Vec<String>,
    order_only_deps: Vec<String>,
}

fn build_graph_from_edge_specs(
    actions: &[(String, Option<String>)],
    edge_specs: &[EdgeSpec],
) -> BuildGraph {
    let mut graph = BuildGraph::default();
    for (id, desc) in actions {
        graph
            .actions
            .insert(id.clone(), make_action(desc.as_deref()));
    }
    for spec in edge_specs {
        let inputs: Vec<&str> = spec.inputs.iter().map(String::as_str).collect();
        let implicit_deps: Vec<&str> = spec.implicit_deps.iter().map(String::as_str).collect();
        let explicit_outputs: Vec<&str> =
            spec.explicit_outputs.iter().map(String::as_str).collect();
        let implicit_outputs: Vec<&str> =
            spec.implicit_outputs.iter().map(String::as_str).collect();
        let order_only_deps: Vec<&str> = spec.order_only_deps.iter().map(String::as_str).collect();
        add_edge(
            &mut graph,
            EdgeFixture {
                action_id: &spec.action_id,
                inputs: &inputs,
                implicit_deps: &implicit_deps,
                explicit_outputs: &explicit_outputs,
                implicit_outputs: &implicit_outputs,
                order_only_deps: &order_only_deps,
                phony: false,
                always: false,
            },
        );
    }
    graph
}

/// Retain only edges whose combined explicit and implicit outputs are globally
/// disjoint. `BuildGraph::targets` is keyed by output path, so two edges sharing
/// an output collide at insertion time (`from_manifest` rejects them as
/// `DuplicateOutput`); this restricts the generator's input space to that
/// realistic case.
fn retain_disjoint_output_edges(edges: Vec<EdgeSpec>) -> Vec<EdgeSpec> {
    let mut owned_outputs = std::collections::BTreeSet::new();
    edges
        .into_iter()
        .filter(|edge| {
            let mut all = edge.explicit_outputs.clone();
            all.extend(edge.implicit_outputs.iter().cloned());
            let mut edge_outputs = std::collections::BTreeSet::new();
            if all
                .iter()
                .any(|output| owned_outputs.contains(output) || !edge_outputs.insert(output))
            {
                return false;
            }
            owned_outputs.extend(all);
            true
        })
        .collect()
}

fn arb_path() -> impl Strategy<Value = String> {
    // Draw from a wide alphabet and length range so output-path collisions are
    // rare; the disjoint-output filter in the invariance property otherwise
    // discards most multi-edge cases.
    "[a-zA-Z0-9]{1,8}".prop_map(String::from)
}

fn arb_edge_spec(action_id: String) -> impl Strategy<Value = EdgeSpec> {
    (
        prop::collection::vec(arb_path(), 0..3),
        prop::collection::vec(arb_path(), 0..2),
        prop::collection::vec(arb_path(), 1..3),
        prop::collection::vec(arb_path(), 0..2),
        prop::collection::vec(arb_path(), 0..2),
    )
        .prop_map(
            move |(inputs, implicit_deps, explicit_outputs, implicit_outputs, order_only_deps)| {
                EdgeSpec {
                    action_id: action_id.clone(),
                    inputs,
                    implicit_deps,
                    explicit_outputs,
                    implicit_outputs,
                    order_only_deps,
                }
            },
        )
}

fn arb_graph_inputs() -> impl Strategy<Value = (Vec<(String, Option<String>)>, Vec<EdgeSpec>)> {
    prop::collection::vec(0u8..4, 1..4).prop_flat_map(|action_ids| {
        let actions: Vec<(String, Option<String>)> = action_ids
            .into_iter()
            .enumerate()
            .map(|(i, _)| (format!("a{i}"), Some(format!("desc-{i}"))))
            .collect();
        let edge_strategies: Vec<_> = actions
            .iter()
            .map(|(id, _)| arb_edge_spec(id.clone()))
            .collect();
        let actions_clone = actions.clone();
        edge_strategies.prop_map(move |edges| (actions_clone.clone(), edges))
    })
}

/// Convert a fallible render outcome into a proptest case failure.
fn render_failure(err: &anyhow::Error) -> TestCaseError {
    TestCaseError::fail(err.to_string())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        .. ProptestConfig::default()
    })]

    /// Property: `GraphView` is invariant under non-deterministic insertion
    /// order. The same logical graph projected through two distinct
    /// construction sequences must produce equal views.
    #[test]
    fn graphview_is_insertion_order_invariant(
        (actions, raw_edges) in arb_graph_inputs(),
    ) {
        // Restrict to globally-disjoint outputs so `from_manifest` does not
        // reject the input as `DuplicateOutput` (see
        // `retain_disjoint_output_edges`).
        let edges = retain_disjoint_output_edges(raw_edges);

        let mut reversed_actions = actions.clone();
        reversed_actions.reverse();
        let mut reversed_edges = edges.clone();
        reversed_edges.reverse();

        // Each call constructs fresh `HashMap`s with independent
        // `RandomState` seeds; combined with the reversed insertion order,
        // any leak of iteration ordering into `GraphView` shows up here.
        let g_forward = build_graph_from_edge_specs(&actions, &edges);
        let g_reversed = build_graph_from_edge_specs(&reversed_actions, &reversed_edges);

        let view_a = project(&g_forward);
        let view_b = project(&g_reversed);
        prop_assert_eq!(&view_a, &view_b);
        let dot_a = render_dot(&view_a).map_err(|err| render_failure(&err))?;
        let dot_b = render_dot(&view_b).map_err(|err| render_failure(&err))?;
        prop_assert_eq!(dot_a, dot_b);
        let html_a = render_html(&view_a).map_err(|err| render_failure(&err))?;
        let html_b = render_html(&view_b).map_err(|err| render_failure(&err))?;
        prop_assert_eq!(html_a, html_b);
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        .. ProptestConfig::default()
    })]

    /// Property: the projection admits exactly its lowered edge count and
    /// refuses one edge less.
    #[test]
    fn projection_admits_exactly_the_lowered_edge_ceiling(
        output_count in 1usize..10,
        dependency_count in 1usize..10,
    ) {
        let graph = cross_product_graph(output_count, dependency_count);
        let pairs = output_count * dependency_count;
        let admitted = CommandGraphView::try_from_build_graph_with_limits(
            &graph,
            ProjectionLimits {
                edges: pairs,
                references: usize::MAX,
                bytes: usize::MAX,
            },
        )
        .is_ok();
        let refused = matches!(
            CommandGraphView::try_from_build_graph_with_limits(
                &graph,
                ProjectionLimits {
                    edges: pairs - 1,
                    references: usize::MAX,
                    bytes: usize::MAX,
                },
            ),
            Err(GraphViewError::TooManyEdges { required, limit, .. })
                if required == pairs && limit == pairs - 1
        );
        prop_assert!(admitted);
        prop_assert!(refused);
    }

    /// Property: the bounded buffer retains every byte it admits and refuses
    /// exactly when the total would cross its ceiling.
    #[test]
    fn bounded_buffer_retains_only_within_its_ceiling(
        limit in 0usize..48,
        chunks in prop::collection::vec("[a-z]{0,7}", 0..8),
    ) {
        let total: usize = chunks.iter().map(String::len).sum();
        let mut buffer = BoundedBuffer::new(limit);
        let mut write_failed = false;
        for chunk in &chunks {
            if buffer.write_all(chunk.as_bytes()).is_err() {
                write_failed = true;
                break;
            }
        }
        prop_assert!(write_failed == (total > limit));
        match buffer.into_string() {
            Ok(text) => {
                prop_assert!(total <= limit);
                prop_assert_eq!(text, chunks.concat());
            }
            Err(_) => prop_assert!(total > limit),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        .. ProptestConfig::default()
    })]

    /// Property: the reported required lower bound is the bytes retained
    /// before the crossing write plus the whole crossing write, and it never
    /// exceeds the bytes the stream actually contained.
    #[test]
    fn buffer_required_bound_is_prefix_plus_crossing_write(
        limit in 0usize..32,
        chunks in prop::collection::vec("[a-z]{0,7}", 0..8),
    ) {
        let stream: usize = chunks.iter().map(String::len).sum();
        let mut prefix = 0usize;
        let mut expected = None;
        for chunk in &chunks {
            if prefix + chunk.len() > limit && expected.is_none() {
                expected = Some(prefix + chunk.len());
            }
            prefix += chunk.len();
        }
        let mut buffer = BoundedBuffer::new(limit);
        for chunk in &chunks {
            buffer.write_all(chunk.as_bytes()).ok();
        }
        match (expected, buffer.into_string()) {
            (Some(bound), Err(error)) => {
                prop_assert!(bound <= stream);
                let ArtifactBudgetError::Exceeded { required, .. } = error else {
                    panic!("expected a byte-budget refusal: {error}");
                };
                prop_assert_eq!(required, bound);
            }
            (None, Ok(text)) => prop_assert_eq!(text, chunks.concat()),
            (None, Err(error)) => prop_assert!(false, "unexpected refusal: {error}"),
            (Some(_), Ok(_)) => prop_assert!(false, "refused output was admitted"),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        .. ProptestConfig::default()
    })]

    /// Property: the modelled byte total never wraps; an unrepresentable
    /// measurement saturates at `usize::MAX` and is refused.
    #[test]
    fn modelled_bytes_never_wrap(
        left in any::<usize>(),
        right in any::<usize>(),
        extra in any::<usize>(),
    ) {
        let mut size = crate::graph_view::budget::ProjectionSize::default();
        size.charge_product(left, right);
        let first = size.bytes();
        prop_assert!(first == left.saturating_mul(right));
        size.charge_product(usize::MAX, extra);
        prop_assert_eq!(
            size.bytes(),
            first.saturating_add(usize::MAX.saturating_mul(extra))
        );
        let ceiling = crate::graph_view::budget::DEFAULT_MAX_PROJECTED_BYTES;
        let measured = size.bytes();
        let admitted = size.check(ProjectionLimits {
            edges: usize::MAX,
            references: usize::MAX,
            bytes: ceiling,
        });
        // The ceiling is an inclusive allowance: exactly `ceiling` is admitted,
        // and only a larger total is refused.
        if measured > ceiling {
            // Bind the match first: `prop_assert!` formats its literal text,
            // so the brace-bearing pattern cannot appear inside the macro.
            let named = matches!(
                admitted,
                Err(GraphViewError::ProjectionTooLarge {
                    required,
                    limit,
                    ..
                }) if required == measured && limit == ceiling
            );
            prop_assert!(named);
        } else {
            prop_assert!(admitted.is_ok());
        }
    }
}
