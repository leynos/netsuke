//! Behavioural coverage for bounded structural hashing in the collection
//! filters.
//!
//! `uniq` and `group_by` hand `MiniJinja` values to native hash tables, and
//! cloning a value shares its host object. A compact graph can therefore
//! describe an exponential number of occurrences, so these tests drive a
//! shared-descendant graph through the registered filters and require a
//! localized refusal rather than unbounded hashing work. The graph one level
//! below the occurrence ceiling is the control: it must still be admitted.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use anyhow::{Result, bail, ensure};
use minijinja::{
    ErrorKind, context,
    value::{Enumerator, Object, ObjectRepr, Value},
};
use rstest::rstest;

use super::fallible;

/// Build a two-child chain that reuses one descendant at every level.
///
/// The walk charges a sequence root, each pair's synthetic index, and each
/// item, so `levels` produces `2^(levels + 2) - 3` occurrences. Fourteen
/// levels are below the 100,000 occurrence ceiling; fifteen cross it.
fn shared_pair_graph(levels: usize) -> Value {
    (0..levels).fold(Value::from(Vec::<Value>::new()), |inner, _| {
        Value::from(vec![inner.clone(), inner])
    })
}

/// Assert the refusal names the filter and the occurrence ceiling.
fn ensure_occurrence_refusal(err: &minijinja::Error, filter: &str) -> Result<()> {
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "the refusal should report InvalidOperation, but was {:?}",
        err.kind()
    );
    let message = err.to_string();
    ensure!(
        message.contains(filter),
        "the refusal should name the {filter} filter: {message}"
    );
    ensure!(
        message.contains("value occurrences"),
        "the refusal should name the occurrence ceiling: {message}"
    );
    Ok(())
}

/// An iterable that records how many items every traversal yields.
///
/// A bounded lookup must stop after the occurrence ceiling, while an
/// unbounded lookup hashes the whole probe. The counter is the observable that
/// tells those implementations apart even though both return no match.
#[derive(Debug)]
struct CountingProbe {
    /// Number of items yielded so far, shared with the test.
    yielded: Arc<AtomicUsize>,
    /// Number of items this iterable can yield.
    items: usize,
}

impl Object for CountingProbe {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Iterable
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        let yielded = Arc::clone(&self.yielded);
        let items = self.items;
        Enumerator::Iter(Box::new((0..items).map(move |index| {
            yielded.fetch_add(1, Ordering::Relaxed);
            Value::from(index)
        })))
    }
}

/// The registered collection filter under test.
#[derive(Clone, Copy, Debug)]
enum FilterCase {
    /// The `uniq` filter.
    Uniq,
    /// The `group_by` filter.
    GroupBy,
}

impl FilterCase {
    /// Return the template that exercises this filter.
    const fn template(self) -> &'static str {
        match self {
            Self::Uniq => "{{ values | uniq | length }}",
            Self::GroupBy => "{{ values | group_by('kind') | list | length }}",
        }
    }

    /// Return the filter name used in diagnostics.
    const fn name(self) -> &'static str {
        match self {
            Self::Uniq => "uniq",
            Self::GroupBy => "group_by",
        }
    }

    /// Return whether the filter resolves a grouping attribute.
    const fn is_grouped(self) -> bool {
        matches!(self, Self::GroupBy)
    }
}

/// Build the subject for either filter from one candidate template.
fn subjects(filter: FilterCase, graph: Value, copies: usize) -> Value {
    let item = if filter.is_grouped() {
        context!(kind => graph)
    } else {
        graph
    };
    Value::from(vec![item; copies])
}

/// The candidate shape an occurrence-ceiling case exercises.
#[derive(Clone, Copy, Debug)]
enum SubjectCase {
    /// A shared two-child chain at the given nesting depth.
    SharedGraph {
        /// Number of two-child levels.
        levels: usize,
    },
    /// Identical scalar candidates.
    Scalars {
        /// Number of candidates.
        copies: usize,
    },
}

/// The outcome an occurrence-ceiling case expects.
#[derive(Clone, Copy, Debug)]
enum Expectation {
    /// The filter renders one entry.
    Admits,
    /// The filter refuses at the occurrence ceiling.
    Refuses,
}

#[rstest]
#[case::uniq_graph_below(FilterCase::Uniq, SubjectCase::SharedGraph { levels: 14 }, Expectation::Admits)]
#[case::uniq_graph_above(FilterCase::Uniq, SubjectCase::SharedGraph { levels: 15 }, Expectation::Refuses)]
#[case::group_by_graph_below(FilterCase::GroupBy, SubjectCase::SharedGraph { levels: 14 }, Expectation::Admits)]
#[case::group_by_graph_above(FilterCase::GroupBy, SubjectCase::SharedGraph { levels: 15 }, Expectation::Refuses)]
#[case::uniq_scalars_at_ceiling(FilterCase::Uniq, SubjectCase::Scalars { copies: 100_000 }, Expectation::Admits)]
#[case::uniq_scalars_past_ceiling(FilterCase::Uniq, SubjectCase::Scalars { copies: 100_001 }, Expectation::Refuses)]
#[case::group_by_scalars_at_ceiling(FilterCase::GroupBy, SubjectCase::Scalars { copies: 100_000 }, Expectation::Admits)]
#[case::group_by_scalars_past_ceiling(FilterCase::GroupBy, SubjectCase::Scalars { copies: 100_001 }, Expectation::Refuses)]
fn filters_apply_the_occurrence_ceiling(
    #[case] filter: FilterCase,
    #[case] subject: SubjectCase,
    #[case] expectation: Expectation,
) -> Result<()> {
    let (candidate, copies) = match subject {
        SubjectCase::SharedGraph { levels } => (shared_pair_graph(levels), 1),
        SubjectCase::Scalars { copies } => (Value::from("tool"), copies),
    };
    let env = fallible::stdlib_env()?;
    let values = subjects(filter, candidate, copies);
    match (
        env.render_str(filter.template(), context!(values => values)),
        expectation,
    ) {
        (Ok(rendered), Expectation::Admits) => ensure!(
            rendered == "1",
            "the admitted subject should render one entry, but rendered {rendered:?}"
        ),
        (Ok(rendered), Expectation::Refuses) => bail!(
            "{} should refuse the subject but rendered {rendered:?}",
            filter.name()
        ),
        (Err(err), Expectation::Refuses) => ensure_occurrence_refusal(&err, filter.name())?,
        (Err(err), Expectation::Admits) => bail!(
            "{} should admit the subject but failed: {err}",
            filter.name()
        ),
    }
    Ok(())
}

#[rstest]
#[case::uniq(FilterCase::Uniq)]
#[case::group_by(FilterCase::GroupBy)]
fn filters_refuse_an_engine_invalid_value(#[case] filter: FilterCase) -> Result<()> {
    let env = fallible::stdlib_env()?;
    let invalid = Value::from(minijinja::Error::new(ErrorKind::InvalidOperation, "boom"));
    let values = subjects(filter, invalid, 1);
    let err = match env.render_str(filter.template(), context!(values => values)) {
        Ok(rendered) => {
            bail!("the filter should refuse an invalid value but rendered {rendered:?}")
        }
        Err(err) => err,
    };
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "the refusal should report InvalidOperation, but was {:?}",
        err.kind()
    );
    ensure!(
        err.to_string().contains("invalid"),
        "the refusal should explain that the value is invalid: {err}"
    );
    Ok(())
}

#[rstest]
fn group_by_resolves_a_composite_key_and_preserves_group_order() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let template = "{% set grouped = values | group_by('kind') %}{{ grouped[probe] | map(attribute='name') | join(',') }}";
    let rendered = env.render_str(
        template,
        context! {
            values => vec![
                context!(kind => vec!["a", "b"], name => "first"),
                context!(kind => vec!["a", "b"], name => "second"),
                context!(kind => "other", name => "third"),
            ],
            probe => vec!["a", "b"],
        },
    )?;
    ensure!(
        rendered == "first,second",
        "the composite key should resolve its group in input order, but rendered {rendered:?}"
    );
    Ok(())
}

#[rstest]
fn group_by_lookup_resolves_an_admitted_probe() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let rendered = env.render_str(
        "{{ (values | group_by('kind'))[probe] | length }}",
        context! {
            values => vec![context!(kind => "tool")],
            probe => "tool",
        },
    )?;
    ensure!(
        rendered == "1",
        "an admitted lookup should resolve one item, but rendered {rendered:?}"
    );
    Ok(())
}

#[rstest]
fn group_by_lookup_stops_an_over_budget_probe_as_missing() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let yielded = Arc::new(AtomicUsize::new(0));
    let probe = Value::from_object(CountingProbe {
        yielded: Arc::clone(&yielded),
        items: 120_000,
    });
    let rendered = env.render_str(
        "{{ (values | group_by('kind'))[probe] is undefined }}",
        context! {
            values => vec![context!(kind => "tool")],
            probe => probe,
        },
    )?;
    ensure!(
        rendered == "true",
        "an over-budget lookup should read as missing, but rendered {rendered:?}"
    );
    // The probe root plus one index and one item per pair exceeds the
    // 100,000-occurrence ceiling after 50,000 items. An unguarded lookup would
    // hash the whole probe, so this counter is the counterfactual.
    let traversed = yielded.load(Ordering::Relaxed);
    ensure!(
        traversed <= 50_000,
        "a refused lookup must stop at the occurrence ceiling, but yielded {traversed} items"
    );
    Ok(())
}

#[rstest]
fn uniq_deduplicates_grouped_results_used_as_keys() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let rendered = env.render_str(
        "{% set grouped = values | group_by('kind') %}{{ [grouped, grouped] | uniq | length }}",
        context! {
            values => vec![context!(kind => "tool"), context!(kind => "tool")],
        },
    )?;
    ensure!(
        rendered == "1",
        "two identical grouped results should deduplicate to one, but rendered {rendered:?}"
    );
    Ok(())
}
