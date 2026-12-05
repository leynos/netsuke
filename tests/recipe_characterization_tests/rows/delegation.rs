//! `del/*` rows: rules whose own recipe delegates to another rule.
//!
//! These are the rows `POL-DELEGATION` replaces. Each observes lowering that
//! succeeds and leaves an unresolved rule reference, which emission rejects;
//! the replacement is `RuleDelegationUnsupported`, specified by ADR-0089 and
//! implemented by roadmap task 26.2.2.

use crate::{
    ledger::{
        Family, HARDENING_ROADMAP, Intent, LowerRejection, Observed, Policy, RoadmapTask, Row,
    },
    observation::RecipeFact,
    rows::{backend_rejects, edge, emitted, group, phony, serial, with_deps},
};

/// The task that implements `RuleDelegationUnsupported`.
const OWNER: RoadmapTask = RoadmapTask {
    id: "26.2.2",
    roadmap: HARDENING_ROADMAP,
};

/// Build a `Replace` intent for a delegating selection.
fn replace(target: &str, rule: &str) -> Intent {
    Intent::Replace {
        policy: Policy::Delegation,
        by: Observed::LowerRejected(LowerRejection::RuleDelegationUnsupported {
            target: target.to_owned(),
            rule: rule.to_owned(),
        }),
        owner: OWNER,
    }
}

/// A graph whose single edge runs an unresolved reference.
fn delegating(outputs: &[&str], names: &[&str]) -> Observed {
    crate::rows::backend_rejects(vec![edge(
        outputs,
        RecipeFact::Unresolved(crate::rows::owned(names)),
    )])
}

/// Every `del/*` row.
pub static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| {
    vec![
        Row {
            id: "del/one_hop",
            family: Family::Delegation,
            observed: delegating(&["out"], &["b"]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/two_hops",
            family: Family::Delegation,
            observed: delegating(&["out"], &["b"]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/missing_delegate",
            family: Family::Delegation,
            observed: delegating(&["out"], &["nope"]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/self_reference",
            family: Family::Delegation,
            observed: delegating(&["out"], &["a"]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/cycle",
            family: Family::Delegation,
            observed: delegating(&["out"], &["b"]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/plural_delegates",
            family: Family::Delegation,
            observed: delegating(&["out"], &["b", "c"]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/empty_delegates",
            family: Family::Delegation,
            observed: delegating(&["out"], &[]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/blank_delegate",
            family: Family::Delegation,
            observed: delegating(&["out"], &[""]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/templated_delegate",
            family: Family::Delegation,
            observed: delegating(&["out"], &["b"]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/from_action",
            family: Family::Delegation,
            observed: backend_rejects(vec![phony(edge(
                &["act"],
                RecipeFact::Unresolved(crate::rows::owned(&["b"])),
            ))]),
            intent: replace("act", "a"),
        },
        Row {
            id: "del/serial_deps",
            family: Family::Delegation,
            observed: backend_rejects(vec![
                serial(with_deps(
                    edge(&["out"], RecipeFact::Unresolved(crate::rows::owned(&["b"]))),
                    &["p", "q"],
                )),
                group(edge(&["p"], RecipeFact::Command("echo p".to_owned())), 1),
                group(edge(&["q"], RecipeFact::Command("echo q".to_owned())), 2),
            ]),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/not_default",
            family: Family::Delegation,
            observed: crate::rows::backend_rejects_defaulting(
                vec![
                    group(edge(&["ok"], RecipeFact::Command("echo ok".to_owned())), 0),
                    group(
                        edge(&["out"], RecipeFact::Unresolved(crate::rows::owned(&["b"]))),
                        1,
                    ),
                ],
                &["ok"],
            ),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/in_dependency_cycle",
            family: Family::Delegation,
            // The cycle is detected before emission, so lowering reports it and the
            // delegation is never the reported failure.
            observed: Observed::LowerRejected(LowerRejection::CircularDependency(
                crate::rows::owned(&["p", "q", "p"]),
            )),
            intent: replace("p", "a"),
        },
        Row {
            id: "del/before_later_duplicate",
            family: Family::Delegation,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["p"],
            ))),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/before_later_missing",
            family: Family::Delegation,
            observed: Observed::LowerRejected(LowerRejection::RuleNotFound {
                target: "p".to_owned(),
                rule: "nope".to_owned(),
            }),
            intent: replace("out", "a"),
        },
        Row {
            id: "del/after_duplicate_output",
            family: Family::Delegation,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["out"],
            ))),
            intent: Intent::Preserve(Policy::ErrorOrder),
        },
        Row {
            id: "del/plural_selector",
            family: Family::Delegation,
            observed: Observed::LowerRejected(LowerRejection::MultipleRules {
                target: "out".to_owned(),
                rules: crate::rows::owned(&["a", "b"]),
            }),
            intent: Intent::Preserve(Policy::ErrorOrder),
        },
        Row {
            id: "del/unselected",
            family: Family::Delegation,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo b".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Unselected),
        },
        Row {
            id: "del/unselected_cycle",
            family: Family::Delegation,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo b".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Unselected),
        },
        Row {
            id: "del/conditional_entry",
            family: Family::Delegation,
            // Build loading evaluates `when` and drops the false entry, so the
            // delegating selection never reaches lowering.
            observed: emitted(vec![edge(
                &["ok"],
                RecipeFact::Command("echo ok".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::Unselected),
        },
    ]
});

/// Every `del/*` row, as a slice.
#[must_use]
pub fn rows() -> &'static [Row] {
    &ROWS
}
