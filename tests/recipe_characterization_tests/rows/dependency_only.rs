//! `dep/*` rows: dependency-only entries.
//!
//! `POL-DEPENDENCY-ONLY` says an entry with no recipe is dependency-only if and
//! only if its rendered `deps` are non-blank. Every success row observes the
//! empty-command encoding 26.2.1 replaces, read back by `recipe_fact` as
//! [`RecipeFact::DependencyOnly`].

use crate::{
    ledger::{Family, Intent, LoadRejection, Observed, Policy, Row},
    observation::{EdgeFact, RecipeFact},
    rows::{always, edge, emitted, group, phony, serial, with_deps, with_inputs},
};

/// A dependency-only aggregate depending on `deps`.
fn aggregate(outputs: &[&str], deps: &[&str]) -> EdgeFact {
    with_deps(edge(outputs, RecipeFact::DependencyOnly), deps)
}

/// An ordinary command edge, placed in its own action group.
fn command(output: &str, text: &str, group_id: u8) -> EdgeFact {
    group(
        edge(&[output], RecipeFact::Command(text.to_owned())),
        group_id,
    )
}

/// Every `dep/*` row.
pub static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| {
    vec![
        Row {
            id: "dep/explicit_phony",
            family: Family::DependencyOnly,
            observed: emitted(vec![
                group(phony(aggregate(&["agg"], &["x"])), 0),
                command("x", "echo x", 1),
            ]),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/action",
            family: Family::DependencyOnly,
            // The manifest declares `agg` under `actions`, and an action is
            // marked phony; that is what distinguishes it from a target.
            observed: emitted(vec![
                group(phony(aggregate(&["agg"], &["x"])), 0),
                command("x", "echo x", 1),
            ]),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/sources_and_deps",
            family: Family::DependencyOnly,
            observed: emitted(vec![
                group(with_inputs(aggregate(&["agg"], &["x"]), &["w"]), 0),
                command("x", "echo x", 1),
            ]),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/several_outputs",
            family: Family::DependencyOnly,
            observed: emitted(vec![
                group(aggregate(&["agg", "agg2"], &["x"]), 0),
                command("x", "echo x", 1),
            ]),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/two_aggregates",
            family: Family::DependencyOnly,
            // Both aggregates run the same empty recipe, so they share one
            // action and differ only in their outputs.
            observed: emitted(vec![
                group(aggregate(&["agg"], &["x"]), 0),
                group(aggregate(&["agg2"], &["x"]), 0),
                command("x", "echo x", 1),
            ]),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/always",
            family: Family::DependencyOnly,
            observed: emitted(vec![
                group(always(aggregate(&["agg"], &["x"])), 0),
                command("x", "echo x", 1),
            ]),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/serial",
            family: Family::DependencyOnly,
            observed: emitted(vec![
                group(serial(aggregate(&["agg"], &["x", "w"])), 0),
                command("x", "echo x", 1),
                command("w", "echo w", 2),
            ]),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/null_command",
            family: Family::DependencyOnly,
            observed: emitted(vec![
                group(aggregate(&["agg"], &["x"]), 0),
                command("x", "echo x", 1),
            ]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "dep/nothing",
            family: Family::DependencyOnly,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/sources_only",
            family: Family::DependencyOnly,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/order_only",
            family: Family::DependencyOnly,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/rule_without_recipe",
            family: Family::DependencyOnly,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::DependencyOnly),
        },
        Row {
            id: "dep/unselected_rule_blank",
            family: Family::DependencyOnly,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::Unselected),
        },
    ]
});

/// Every `dep/*` row, as a slice.
#[must_use]
pub fn rows() -> &'static [Row] {
    &ROWS
}
