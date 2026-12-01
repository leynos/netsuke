//! Verify collection consumption is bounded through manifest loading.
//!
//! The `compact` filter charges a crate-internal allowance that the public
//! limit type deliberately does not expose. These cases construct small
//! ceilings directly so they can assert the exact stage and limit without
//! pulling millions of members, and so a regression cannot hide behind a
//! default that is merely large.

use crate::manifest::budget::{
    ManifestBudget, ManifestBudgetExhaustion, ManifestBudgetKind, ManifestBudgetStage,
};
use crate::manifest::{
    ManifestBudgetLimits, from_path_for_manifest_query_with_budget, from_str, from_str_with_budget,
};
use anyhow::{Context, Result, ensure};
use metrics_util::{
    MetricKind,
    debugging::{DebugValue, DebuggingRecorder},
};
use rstest::rstest;
use std::fmt::Write as _;
use tempfile::tempdir;
use test_support::{EnLocalizer, en_localizer, fluent::normalize_fluent_isolates};

/// Build manifest accounting with small crate-internal collection ceilings.
fn budget_with(collection_call_items: usize, collection_items: usize) -> Result<ManifestBudget> {
    ManifestBudget::with_collection_limits(
        ManifestBudgetLimits::default(),
        collection_call_items,
        collection_items,
    )
}

/// Render the diagnostic exactly as a user sees it.
fn rendered(error: &anyhow::Error) -> String {
    normalize_fluent_isolates(&format!("{error:#}"))
}

/// Find the typed exhaustion carried by a manifest-load failure.
fn exhaustion_of(error: &anyhow::Error) -> ManifestBudgetExhaustion {
    error
        .chain()
        .find_map(|source| source.downcast_ref::<ManifestBudgetExhaustion>())
        .copied()
        .expect("the load failure must carry typed budget exhaustion")
}

/// Copy one metric key's labels so they outlive the snapshot entry.
fn owned_labels(key: &metrics::Key) -> Vec<(String, String)> {
    key.labels()
        .map(|label| (label.key().to_owned(), label.value().to_owned()))
        .collect()
}

/// Report whether the labels are exactly the expected pairs, in any order.
///
/// An equality check rather than a membership check: an extra label would
/// still satisfy a membership test, but it would widen the counter's
/// cardinality and violate the closed-label contract.
fn has_exact_labels(labels: &[(String, String)], wanted: [(&str, &str); 2]) -> bool {
    // Sort both sides through one helper so neither the parameter nor a copy
    // is rebound to a mutable name.
    let observed = sorted_pairs(
        labels
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str())),
    );
    let expected = sorted_pairs(wanted.into_iter());
    observed == expected
}

/// Collect pairs into a vector sorted by key, then by value.
fn sorted_pairs<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<(&'a str, &'a str)> {
    let mut collected: Vec<(&str, &str)> = pairs.collect();
    collected.sort_unstable();
    collected
}

#[rstest]
fn call_ceiling_rejects_a_huge_lazy_repetition_quickly(en_localizer: EnLocalizer) -> Result<()> {
    let _en = en_localizer;
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "targets:\n",
        "  - name: huge\n",
        "    command: \"{{ ([''] * 1000000000000) | compact | length }}\"\n",
    );
    let error = from_str_with_budget(yaml, budget_with(4, 8)?)
        .expect_err("a trillion-member repetition must stop at the call ceiling");
    let message = rendered(&error);
    ensure!(
        message.contains("resource budget exhausted"),
        "the failure must report the resource limit: {message}"
    );
    ensure!(
        message.contains("during collection"),
        "the failure must name the collection stage: {message}"
    );
    ensure!(
        message.contains('4'),
        "the failure must report the configured call limit: {message}"
    );
    ensure!(
        !message.contains("1000000000000"),
        "the diagnostic must not echo manifest data: {message}"
    );
    Ok(())
}

#[rstest]
fn aggregate_ceiling_spans_two_compact_calls(en_localizer: EnLocalizer) -> Result<()> {
    let _en = en_localizer;
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "targets:\n",
        "  - name: first\n",
        "    command: \"{{ ([''] * 4) | compact | length }}\"\n",
        "  - name: second\n",
        "    command: \"{{ ([''] * 4) | compact | length }}\"\n",
    );
    let error = from_str_with_budget(yaml, budget_with(4, 6)?)
        .expect_err("the second four-member call must exhaust the six-member aggregate");
    let message = rendered(&error);
    ensure!(
        message.contains("during collection_aggregate"),
        "the failure must name the aggregate stage: {message}"
    );
    ensure!(
        message.contains('6'),
        "the failure must report the configured aggregate limit: {message}"
    );
    Ok(())
}

#[rstest]
fn a_separate_load_restores_the_collection_aggregate(en_localizer: EnLocalizer) -> Result<()> {
    let _en = en_localizer;
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "targets:\n",
        "  - name: first\n",
        "    command: \"{{ ([''] * 4) | compact | length }}\"\n",
    );
    let first = from_str_with_budget(yaml, budget_with(4, 4)?)
        .context("the exact aggregate must load in its own manifest")?;
    ensure!(
        first.targets.len() == 1,
        "the fixture must load its single target"
    );

    let second = from_str_with_budget(yaml, budget_with(4, 4)?)
        .context("a fresh budget must restore the aggregate for a second load")?;
    ensure!(
        second.targets.len() == 1,
        "the second manifest must load its single target"
    );
    Ok(())
}

#[rstest]
fn full_load_records_collection_exhaustion_telemetry(en_localizer: EnLocalizer) -> Result<()> {
    let _en = en_localizer;
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "targets:\n",
        "  - name: bounded\n",
        "    command: \"{{ ([''] * 5) | compact | length }}\"\n",
    );
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let budget = budget_with(4, 8)?;
    let error = metrics::with_local_recorder(&recorder, move || {
        from_str_with_budget(yaml, budget)
            .expect_err("five members must exceed the four-member call ceiling")
    });
    ensure!(rendered(&error).contains("during collection"));

    let counters = snapshotter
        .snapshot()
        .into_vec()
        .into_iter()
        .filter_map(|(key, _, _, value)| {
            (key.kind() == MetricKind::Counter
                && key.key().name() == "netsuke_manifest_budget_exhausted_total")
                .then_some((owned_labels(key.key()), value))
        })
        .collect::<Vec<_>>();
    ensure!(
        counters.len() == 1,
        "the collection exhaustion must be recorded exactly once"
    );
    let (labels, value) = counters
        .first()
        .expect("the asserted counter must carry labels and a value");
    ensure!(
        has_exact_labels(
            labels,
            [("stage", "collection"), ("budget", "collection_call_items")]
        ),
        "the counter must carry exactly the stage and budget labels: {labels:?}"
    );
    ensure!(
        matches!(value, DebugValue::Counter(1)),
        "the counter value must be one: {value:?}"
    );
    Ok(())
}

#[rstest]
fn query_load_enforces_the_ceiling_without_budget_telemetry(
    en_localizer: EnLocalizer,
) -> Result<()> {
    let _en = en_localizer;
    let workspace = tempdir().context("create collection query workspace")?;
    let path = workspace.path().join("Netsukefile");
    test_support::fs::write(
        &path,
        concat!(
            "netsuke_version: 1.0.0\n",
            "targets:\n",
            "  - name: query\n",
            "    description: \"{{ ([''] * 5) | compact | length }}\"\n",
            "    command: echo ok\n",
        ),
    )?;

    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let budget = budget_with(4, 8)?;
    let error = metrics::with_local_recorder(&recorder, move || {
        from_path_for_manifest_query_with_budget(&path, budget, None)
            .expect_err("query rendering must enforce the same collection ceiling")
    });
    ensure!(
        rendered(&error).contains("during collection"),
        "the query failure must name the collection stage: {error:#}"
    );
    ensure!(
        snapshotter
            .snapshot()
            .into_vec()
            .iter()
            .all(|(key, _, _, _)| {
                key.key().name() != "netsuke_manifest_budget_exhausted_total"
            }),
        "a query failure must not emit build-shaped budget telemetry"
    );
    Ok(())
}

#[rstest]
fn telemetry_uses_only_the_closed_collection_labels(en_localizer: EnLocalizer) -> Result<()> {
    let _en = en_localizer;
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "targets:\n",
        "  - name: first\n",
        "    command: \"{{ ([''] * 4) | compact | length }}\"\n",
        "  - name: second\n",
        "    command: \"{{ ([''] * 4) | compact | length }}\"\n",
    );
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let budget = budget_with(4, 6)?;
    let error = metrics::with_local_recorder(&recorder, move || {
        from_str_with_budget(yaml, budget).expect_err("the second call must exhaust the aggregate")
    });
    ensure!(rendered(&error).contains("during collection_aggregate"));

    let labels = snapshotter
        .snapshot()
        .into_vec()
        .into_iter()
        .filter_map(|(key, _, _, _)| {
            (key.key().name() == "netsuke_manifest_budget_exhausted_total")
                .then_some(owned_labels(key.key()))
        })
        .collect::<Vec<_>>();
    ensure!(
        labels.len() == 1,
        "the aggregate exhaustion must be recorded exactly once"
    );
    let counter_labels = labels.first().expect("the counter must carry labels");
    ensure!(
        has_exact_labels(
            counter_labels,
            [
                ("stage", "collection_aggregate"),
                ("budget", "collection_items"),
            ]
        ),
        "the counter must carry exactly the stage and budget labels: {counter_labels:?}"
    );
    Ok(())
}

#[rstest]
fn default_budget_admits_the_exact_call_ceiling() -> Result<()> {
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "targets:\n",
        "  - name: exact\n",
        "    command: \"{{ ([''] * 100000) | compact | length }}\"\n",
    );
    let manifest = from_str(yaml).context("the default call ceiling must admit 100,000 members")?;
    ensure!(
        manifest.targets.len() == 1,
        "the exact-ceiling manifest must load its single target"
    );
    Ok(())
}

#[rstest]
fn default_call_ceiling_rejects_the_hundred_thousand_and_first_member() -> Result<()> {
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "targets:\n",
        "  - name: over\n",
        "    command: \"{{ ([''] * 100001) | compact | length }}\"\n",
    );
    let error =
        from_str(yaml).expect_err("the 100,001st member must exceed the default call ceiling");
    let exhaustion = exhaustion_of(&error);
    ensure!(
        exhaustion.kind == ManifestBudgetKind::CollectionCallItems,
        "the default call ceiling must report its own counter: {exhaustion:?}"
    );
    ensure!(
        exhaustion.stage == ManifestBudgetStage::Collection,
        "the default call ceiling must report the per-call stage: {exhaustion:?}"
    );
    ensure!(
        exhaustion.limit == 100_000,
        "the default call ceiling must be 100,000: {exhaustion:?}"
    );
    Ok(())
}

/// Build a manifest whose targets each compact exactly 100,000 members.
fn full_call_manifest(calls: usize) -> String {
    let mut yaml = String::from("netsuke_version: 1.0.0\ntargets:\n");
    for index in 0..calls {
        writeln!(
            yaml,
            "  - name: call-{index}\n    command: \"{{{{ ([''] * 100000) | compact | length }}}}\""
        )
        .expect("write manifest fixture");
    }
    yaml
}

#[rstest]
fn default_aggregate_admits_ten_full_calls() -> Result<()> {
    let manifest = from_str(&full_call_manifest(10))
        .context("ten 100,000-member calls must fit the default aggregate")?;
    ensure!(
        manifest.targets.len() == 10,
        "the exact-aggregate manifest must load all ten targets"
    );
    Ok(())
}

#[rstest]
fn default_aggregate_rejects_the_eleventh_full_call() -> Result<()> {
    let error = from_str(&full_call_manifest(11))
        .expect_err("the eleventh full call must exhaust the manifest aggregate");
    let exhaustion = exhaustion_of(&error);
    ensure!(
        exhaustion.kind == ManifestBudgetKind::CollectionItems,
        "the default aggregate must report the manifest-wide counter: {exhaustion:?}"
    );
    ensure!(
        exhaustion.stage == ManifestBudgetStage::CollectionAggregate,
        "the default aggregate must report the aggregate stage: {exhaustion:?}"
    );
    ensure!(
        exhaustion.limit == 1_000_000,
        "the default aggregate must be 1,000,000: {exhaustion:?}"
    );
    Ok(())
}
