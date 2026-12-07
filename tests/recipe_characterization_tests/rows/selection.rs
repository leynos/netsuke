//! `sel/*` rows: which rule an entry selects.
//!
//! Every row here observes a successful lowering, so the family carries
//! `POL-SELECTION` and is the control set for the `del/*` family.

use crate::{
    ledger::{Family, Intent, Observed, Policy, Row},
    observation::RecipeFact,
    rows::{described, edge, emitted, group, serial, with_deps},
};

/// Every `sel/*` row.
pub static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| {
    vec![
        Row {
            id: "sel/direct_command",
            family: Family::Selection,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo r".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/direct_script",
            family: Family::Selection,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Script("echo r".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/isolated_list",
            family: Family::Selection,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::CommandList {
                    entries: crate::rows::owned(&["echo a", "echo b"]),
                    isolated: true,
                },
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/from_action",
            family: Family::Selection,
            observed: emitted(vec![crate::rows::phony(edge(
                &["act"],
                RecipeFact::Command("echo r".to_owned()),
            ))]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/single_item_list",
            family: Family::Selection,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo r".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/repeated_name",
            family: Family::Selection,
            observed: Observed::LowerRejected(crate::ledger::LowerRejection::MultipleRules {
                target: "out".to_owned(),
                rules: crate::rows::owned(&["r", "r"]),
            }),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/multiple",
            family: Family::Selection,
            observed: Observed::LowerRejected(crate::ledger::LowerRejection::MultipleRules {
                target: "out".to_owned(),
                rules: crate::rows::owned(&["r", "s"]),
            }),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/empty_list",
            family: Family::Selection,
            observed: Observed::LowerRejected(crate::ledger::LowerRejection::EmptyRule {
                target: "out".to_owned(),
            }),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/empty_string",
            family: Family::Selection,
            observed: Observed::LowerRejected(crate::ledger::LowerRejection::RuleNotFound {
                target: "out".to_owned(),
                rule: String::new(),
            }),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/declared_blank_name",
            family: Family::Selection,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo blank".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/templated_selector",
            family: Family::Selection,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo r".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/rule_description",
            family: Family::Selection,
            observed: emitted(vec![described(
                edge(&["out"], RecipeFact::Command("echo r".to_owned())),
                "RD",
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/rule_without_description",
            family: Family::Selection,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo r".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/shared_action",
            family: Family::Selection,
            observed: emitted(vec![
                edge(&["o1"], RecipeFact::Command("echo r".to_owned())),
                group(edge(&["o2"], RecipeFact::Command("echo r".to_owned())), 0),
            ]),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "sel/serial_deps",
            family: Family::Selection,
            observed: emitted(vec![
                serial(with_deps(
                    edge(&["out"], RecipeFact::Command("echo r".to_owned())),
                    &["p", "q"],
                )),
                group(edge(&["p"], RecipeFact::Command("echo p".to_owned())), 1),
                group(edge(&["q"], RecipeFact::Command("echo q".to_owned())), 2),
            ]),
            intent: Intent::Preserve(Policy::Selection),
        },
    ]
});

/// Every `sel/*` row, as a slice.
#[must_use]
pub fn rows() -> &'static [Row] {
    &ROWS
}
