//! Behavioural coverage for bounded structural hashing in the collection
//! filters.
//!
//! `uniq` and `group_by` hand `MiniJinja` values to native hash tables, and
//! cloning a value shares its host object. A compact graph can therefore
//! describe an exponential number of occurrences, so these tests drive a
//! shared-descendant graph through the registered filters and require a
//! localized refusal rather than unbounded hashing work. The graph one level
//! below the occurrence ceiling is the control: it must still be admitted.

use anyhow::{Result, bail, ensure};
use minijinja::{ErrorKind, context, value::Value};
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

#[rstest]
#[case::uniq("{{ values | uniq | length }}", false, "uniq")]
#[case::group_by("{{ values | group_by('kind') | list | length }}", true, "group_by")]
fn filters_refuse_a_shared_graph_above_the_occurrence_ceiling(
    #[case] template: &str,
    #[case] is_grouped: bool,
    #[case] filter: &str,
) -> Result<()> {
    let env = fallible::stdlib_env()?;
    let graph = shared_pair_graph(15);
    let values = if is_grouped {
        vec![context!(kind => graph)]
    } else {
        vec![graph]
    };
    let err = match env.render_str(template, context!(values => values)) {
        Ok(rendered) => bail!("{filter} should refuse the shared graph but rendered {rendered:?}"),
        Err(err) => err,
    };
    ensure_occurrence_refusal(&err, filter)
}

#[rstest]
#[case::uniq("{{ values | uniq | length }}", false, "1")]
#[case::group_by("{{ values | group_by('kind') | list | length }}", true, "1")]
fn filters_admit_a_shared_graph_below_the_occurrence_ceiling(
    #[case] template: &str,
    #[case] is_grouped: bool,
    #[case] expected: &str,
) -> Result<()> {
    let env = fallible::stdlib_env()?;
    let graph = shared_pair_graph(14);
    let values = if is_grouped {
        vec![context!(kind => graph)]
    } else {
        vec![graph]
    };
    let rendered = env.render_str(template, context!(values => values))?;
    ensure!(
        rendered == expected,
        "the admitted graph should render {expected:?}, but rendered {rendered:?}"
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
fn group_by_lookup_treats_an_over_budget_probe_as_missing() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let probe = shared_pair_graph(15);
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
