//! `miss/*` rows: selectors and references that name nothing declared.
//!
//! One row holds — an unknown `defaults` entry — because lowering does not
//! resolve `defaults`. The rest preserve `POL-SELECTION` or `POL-ERROR-ORDER`.

use crate::{
    ledger::{Family, Intent, LowerRejection, Observed, Policy, Row},
    observation::RecipeFact,
    rows::{edge, emitted_defaulting, with_deps},
};

/// Issue #1234, which decides whether lowering resolves `defaults`.
const DEFAULTS_ISSUE: u32 = 1234;

/// Every `miss/*` row.
pub static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| {
    vec![
        Row {
            id: "miss/action_rule",
            family: Family::Missing,
            observed: Observed::LowerRejected(LowerRejection::RuleNotFound {
                target: "act".to_owned(),
                rule: "nope".to_owned(),
            }),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "miss/action_before_target",
            family: Family::Missing,
            observed: Observed::LowerRejected(LowerRejection::RuleNotFound {
                target: "act".to_owned(),
                rule: "nope_action".to_owned(),
            }),
            intent: Intent::Preserve(Policy::ErrorOrder),
        },
        Row {
            id: "miss/templated_rule_name",
            family: Family::Missing,
            observed: Observed::LowerRejected(LowerRejection::RuleNotFound {
                target: "out".to_owned(),
                rule: "r".to_owned(),
            }),
            intent: Intent::Preserve(Policy::Selection),
        },
        Row {
            id: "miss/dependency",
            family: Family::Missing,
            observed: crate::rows::emitted(vec![with_deps(
                edge(&["out"], RecipeFact::Command("echo r".to_owned())),
                &["external"],
            )]),
            intent: Intent::Preserve(Policy::NonRuleReferences),
        },
        Row {
            id: "miss/default",
            family: Family::Missing,
            observed: emitted_defaulting(
                vec![edge(&["out"], RecipeFact::Command("echo r".to_owned()))],
                &["nope"],
            ),
            intent: Intent::Hold {
                policy: Policy::NonRuleReferences,
                issue: DEFAULTS_ISSUE,
                until: "the issue decides whether lowering resolves `defaults`",
                review: crate::ledger::HOLD_REVIEW_TASK,
            },
        },
    ]
});

/// Every `miss/*` row, as a slice.
#[must_use]
pub fn rows() -> &'static [Row] {
    &ROWS
}
