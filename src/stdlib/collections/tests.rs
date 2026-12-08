//! Unit tests for the stdlib collection helpers and the traversal allowances.
//!
//! The flatten cases use [`FlattenLimits::for_test`]; `key::tests` pins each key
//! ceiling exactly, and the shared-graph cases here use production key ceilings.

use super::flatten::{FlattenBudget, FlattenLimits, flatten_filter};
use super::key::KeyLimits;
use super::*;
use anyhow::{Context, Result, anyhow, bail, ensure};
use minijinja::context;
use rstest::rstest;
use std::sync::{Arc, OnceLock};

/// Render one filter expression against a freshly registered environment.
fn render_filter(template: &str, ctx: Value) -> Result<Value, Error> {
    let mut env = Environment::new();
    register_filters(&mut env, &CollectionAllowance::standalone());
    env.compile_expression(template)?.eval(ctx)
}

/// Assert that `err` is an `InvalidOperation` containing `fragment`.
fn ensure_limit_error(err: &Error, fragment: &str) -> Result<()> {
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "the allowance should report InvalidOperation, but was {:?}",
        err.kind()
    );
    ensure!(
        err.to_string().contains(fragment),
        "the allowance should report {fragment:?}: {err}"
    );
    Ok(())
}

/// Wrap `leaf` in `levels` single-member lists.
fn nested(leaf: Value, levels: usize) -> Value {
    (0..levels).fold(leaf, |inner, _| Value::from(vec![inner]))
}

#[rstest]
#[case::uniq_keeps_first_seen_order(
    "values | uniq | join(',')",
    context! { values => vec![1, 1, 2, 2, 3, 1] },
    "1,2,3"
)]
#[case::flatten_is_depth_first(
    "values | flatten | join(',')",
    context! { values => vec![vec![vec![1], vec![2]], vec![vec![3]]] },
    "1,2,3"
)]
fn filters_render_expected_values(
    #[case] expression: &str,
    #[case] ctx: Value,
    #[case] expected: &str,
) -> Result<()> {
    let rendered = render_filter(expression, ctx)?;
    ensure!(
        format!("{rendered}") == expected,
        "{expression} should render {expected:?}, but rendered {rendered:?}"
    );
    Ok(())
}

#[rstest]
#[case::flatten_rejects_scalars("values | flatten", context! { values => vec!["a", "b"] })]
#[case::group_by_rejects_empty_attribute(
    "values | group_by('')",
    context! { values => vec![context!(kind => "tool")] }
)]
fn filters_reject_invalid_input(#[case] expression: &str, #[case] ctx: Value) -> Result<()> {
    match render_filter(expression, ctx) {
        Ok(value) => Err(anyhow!("{expression} should fail but returned {value:?}")),
        Err(err) => {
            ensure!(
                err.kind() == ErrorKind::InvalidOperation,
                "{expression} should report InvalidOperation, but was {:?}",
                err.kind()
            );
            Ok(())
        }
    }
}

/// The outcome one exact-threshold case expects.
#[derive(Clone, Copy, Debug)]
enum Expectation {
    /// The traversal succeeds and retains this many leaves.
    Retains(usize),
    /// The traversal is rejected with this message fragment.
    Rejects(&'static str),
}

#[rstest]
#[case::depth_at_ceiling(
    FlattenLimits::for_test(4, 100, 100),
    Value::from(vec![nested(Value::from(1), 3)]),
    Expectation::Retains(1)
)]
#[case::depth_past_ceiling(
    FlattenLimits::for_test(4, 100, 100),
    Value::from(vec![nested(Value::from(1), 4)]),
    Expectation::Rejects("exceeded the nesting depth limit")
)]
#[case::visits_at_ceiling(
    FlattenLimits::for_test(8, 2, 10),
    Value::from(vec![
        Value::from(Vec::<Value>::new()),
        Value::from(Vec::<Value>::new()),
    ]),
    Expectation::Retains(0)
)]
#[case::visits_past_ceiling(
    FlattenLimits::for_test(8, 1, 10),
    Value::from(vec![
        Value::from(Vec::<Value>::new()),
        Value::from(Vec::<Value>::new()),
    ]),
    Expectation::Rejects("exceeded the traversal visit limit")
)]
#[case::leaves_at_ceiling(
    FlattenLimits::for_test(8, 10, 3),
    Value::from(vec![
        Value::from(vec![Value::from(1), Value::from(2)]),
        Value::from(vec![Value::from(3)]),
    ]),
    Expectation::Retains(3)
)]
#[case::leaves_past_ceiling(
    FlattenLimits::for_test(8, 10, 2),
    Value::from(vec![
        Value::from(vec![Value::from(1), Value::from(2)]),
        Value::from(vec![Value::from(3)]),
    ]),
    Expectation::Rejects("exceeded the retained item limit")
)]
fn flatten_threshold_cases(
    #[case] limits: FlattenLimits,
    #[case] subject: Value,
    #[case] expectation: Expectation,
) -> Result<()> {
    let budget = FlattenBudget::new(limits);
    match (flatten_filter(&subject, &budget), expectation) {
        (Ok(flattened), Expectation::Retains(expected)) => {
            let retained = flattened.try_iter()?.count();
            ensure!(
                retained == expected,
                "the traversal should retain {expected} leaves, but retained {retained}"
            );
            Ok(())
        }
        (Ok(flattened), Expectation::Rejects(fragment)) => Err(anyhow!(
            "the traversal should be rejected with {fragment:?}, but flattened to {flattened:?}"
        )),
        (Err(err), Expectation::Rejects(fragment)) => ensure_limit_error(&err, fragment),
        (Err(err), Expectation::Retains(expected)) => Err(anyhow!(
            "the traversal should retain {expected} leaves, but failed: {err}"
        )),
    }
}

/// One unbounded graph shape the traversal must reject.
#[derive(Clone, Copy, Debug)]
enum UnboundedGraph {
    /// A shared graph with no leaf at all.
    SharedEmptyList,
    /// An iterable that never ends, with a panic sentinel.
    EndlessIterable,
    /// A lazily self-nesting object.
    SelfNesting,
}

/// Build the subject for one unbounded graph shape.
fn unbounded_graph(graph: UnboundedGraph) -> Value {
    match graph {
        UnboundedGraph::SharedEmptyList => {
            let mut shared = Value::from(Vec::<Value>::new());
            for _ in 0..20 {
                shared = Value::from(vec![shared.clone(), shared.clone()]);
            }
            Value::from(vec![shared])
        }
        UnboundedGraph::EndlessIterable => {
            let endless = Value::make_iterable(|| {
                (0_u32..).map(|index| {
                    assert!(
                        index <= 8,
                        "the traversal must stop at the visit ceiling but read item {index}"
                    );
                    Value::from(index)
                })
            });
            Value::from(vec![endless])
        }
        UnboundedGraph::SelfNesting => {
            let cell: Arc<OnceLock<Value>> = Arc::new(OnceLock::new());
            let nesting = Value::make_object_iterable(Arc::clone(&cell), |stored| {
                let reference = stored
                    .get()
                    .expect("the self reference is stored before traversal")
                    .clone();
                Box::new(std::iter::once(reference))
            });
            cell.set(nesting.clone())
                .expect("the cell is empty before the first store");
            Value::from(vec![nesting])
        }
    }
}

#[rstest]
#[case::shared_empty_list(
    UnboundedGraph::SharedEmptyList,
    FlattenLimits::for_test(64, 32, 8),
    "exceeded the traversal visit limit"
)]
#[case::endless_iterable(
    UnboundedGraph::EndlessIterable,
    FlattenLimits::for_test(8, 4, 16),
    "exceeded the traversal visit limit"
)]
#[case::self_nesting(
    UnboundedGraph::SelfNesting,
    FlattenLimits::for_test(4, 100, 100),
    "exceeded the nesting depth limit"
)]
fn flatten_bounds_unbounded_graphs(
    #[case] graph: UnboundedGraph,
    #[case] limits: FlattenLimits,
    #[case] fragment: &str,
) -> Result<()> {
    let subject = unbounded_graph(graph);
    let budget = FlattenBudget::new(limits);
    let Err(err) = flatten_filter(&subject, &budget) else {
        bail!("{graph:?} must be rejected with {fragment:?}");
    };
    ensure_limit_error(&err, fragment)
}

/// Every call on one budget draws from the same allowance.
///
/// This is the property the per-call design lacked: a template loop calling
/// the filter repeatedly must not multiply the native work. The first row
/// charges visits only (two empty containers, no leaf), the second charges
/// leaves, so a design that reset either counter per call fails here.
#[rstest]
#[case::visits(
    FlattenLimits::for_test(8, 4, 10),
    Value::from(vec![Value::from(Vec::<Value>::new())]),
    4,
    "exceeded the traversal visit limit"
)]
// Two leaves per call against a ceiling of three: the first call fits, the
// second would retain four.
#[case::leaves(
    FlattenLimits::for_test(8, 100, 3),
    Value::from(vec![Value::from(vec![Value::from(1), Value::from(2)])]),
    1,
    "exceeded the retained item limit"
)]
fn flatten_charges_every_call_against_one_budget(
    #[case] limits: FlattenLimits,
    #[case] subject: Value,
    #[case] calls_before_breach: usize,
    #[case] fragment: &str,
) -> Result<()> {
    let budget = FlattenBudget::new(limits);
    for call in 0..calls_before_breach {
        flatten_filter(&subject, &budget)
            .with_context(|| format!("call {call} should fit the shared allowance"))?;
    }
    let err = flatten_filter(&subject, &budget)
        .expect_err("the call after the last fitting one must exceed the shared allowance");
    ensure_limit_error(&err, fragment)
}

/// A template loop through `register_filters` shares one allowance.
///
/// The cases above pass a budget straight to the filter, so they hold for any
/// registration that creates one. This case renders a template loop instead:
/// each `flatten` call fits the ceiling on its own, and only their cumulative
/// charge breaches it. A registration that built a fresh budget per call — or
/// per filter invocation — would render every iteration successfully and fail
/// this test, which is the counterfactual the unit cases cannot express.
#[rstest]
#[case::leaves_per_call(
    FlattenLimits::for_test(8, 100, 3),
    "{% for _ in range(3) %}{{ [[1, 2]] | flatten | length }}{% endfor %}",
    "exceeded the retained item limit"
)]
#[case::visits_per_call(
    FlattenLimits::for_test(8, 4, 100),
    "{% for _ in range(5) %}{{ [ns] | flatten | length }}{% endfor %}",
    "exceeded the traversal visit limit"
)]
fn flatten_loop_through_registration_shares_one_budget(
    #[case] limits: FlattenLimits,
    #[case] template: &str,
    #[case] fragment: &str,
) -> Result<()> {
    let mut env = Environment::new();
    register_filters_with_limits(
        &mut env,
        limits,
        KeyLimits::DEFAULT,
        &CollectionAllowance::standalone(),
    );
    // One empty list is one visit and no leaf per call.
    let ctx = context! { ns => Value::from(Vec::<Value>::new()) };
    let err = match env.render_str(template, ctx) {
        Ok(rendered) => {
            bail!("the loop should exceed the shared allowance, but rendered {rendered:?}")
        }
        Err(err) => err,
    };
    ensure_limit_error(&err, fragment)
}

#[rstest]
fn group_by_filter_clusters_items_and_preserves_key_types() -> Result<()> {
    #[derive(serde::Serialize)]
    struct Item {
        kind: Value,
        value: &'static str,
    }

    let ctx = context! { values => vec![
        Item { kind: Value::from(1), value: "one" },
        Item { kind: Value::from(1), value: "two" },
        Item { kind: Value::from("label"), value: "three" },
    ]};
    let result = render_filter("values | group_by('kind')", ctx)?;

    let numeric_iter = result.get_item(&Value::from(1))?.try_iter()?;
    let numeric_group = numeric_iter.count();
    let labelled_iter = result.get_attr("label")?.try_iter()?;
    let labelled_group = labelled_iter.count();

    ensure!(
        numeric_group == 2,
        "expected numeric group length 2 but observed {numeric_group}"
    );
    ensure!(
        labelled_group == 1,
        "expected labelled group length 1 but observed {labelled_group}"
    );
    Ok(())
}

/// Build a shared two-child chain with `2^(levels + 2) - 3` occurrences.
///
/// Fourteen levels sit below the 100,000 occurrence ceiling; fifteen cross it.
fn shared_pair_graph(levels: usize) -> Value {
    (0..levels).fold(Value::from(Vec::<Value>::new()), |inner, _| {
        Value::from(vec![inner.clone(), inner])
    })
}

/// Build the filter subject for one shared-graph case.
fn shared_graph_subject(levels: usize, is_grouped: bool) -> Value {
    let graph = shared_pair_graph(levels);
    if is_grouped {
        context! { values => vec![context!(kind => graph)] }
    } else {
        context! { values => vec![graph] }
    }
}

#[rstest]
#[case::uniq("values | uniq | length", false, "uniq")]
#[case::group_by("values | group_by('kind') | list | length", true, "group_by")]
fn filters_refuse_a_shared_graph_above_the_occurrence_ceiling(
    #[case] expression: &str,
    #[case] is_grouped: bool,
    #[case] filter: &str,
) -> Result<()> {
    let ctx = shared_graph_subject(15, is_grouped);
    let err = match render_filter(expression, ctx) {
        Ok(rendered) => bail!("{filter} should refuse the shared graph but rendered {rendered:?}"),
        Err(err) => err,
    };
    ensure_limit_error(&err, filter)?;
    ensure_limit_error(&err, "value occurrences")
}

#[rstest]
#[case::uniq("values | uniq | length", false)]
#[case::group_by("values | group_by('kind') | list | length", true)]
fn filters_admit_a_shared_graph_below_the_occurrence_ceiling(
    #[case] expression: &str,
    #[case] is_grouped: bool,
) -> Result<()> {
    let ctx = shared_graph_subject(14, is_grouped);
    let rendered = render_filter(expression, ctx)?;
    ensure!(
        format!("{rendered}") == "1",
        "the admitted graph should render one entry, but rendered {rendered:?}"
    );
    Ok(())
}
