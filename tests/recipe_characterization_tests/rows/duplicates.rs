//! `dup/*` rows: duplicate outputs and duplicate rule names.
//!
//! `POL-OUTPUTS` fixes how outputs compare; `POL-RULE-PRECEDENCE` fixes which
//! declaration of a repeated rule name is the rule. Two rows hold: lexical
//! aliases of output paths, which Ninja canonicalizes and rejects.

use crate::{
    ledger::{Family, Intent, LoadRejection, LowerRejection, Observed, Policy, Row},
    observation::RecipeFact,
    rows::{described, edge, emitted, group},
};

/// Issue #1232, which decides lexical aliases of output paths.
const PATH_ALIAS_ISSUE: u32 = 1232;

/// Every `dup/*` row.
pub static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| {
    vec![
        Row {
            id: "dup/rule_last_wins",
            family: Family::Duplicate,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo second".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::RulePrecedence),
        },
        Row {
            id: "dup/rule_description",
            family: Family::Duplicate,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo second".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::RulePrecedence),
        },
        Row {
            id: "dup/rule_hides_delegation",
            family: Family::Duplicate,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo second".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::RulePrecedence),
        },
        Row {
            id: "dup/rule_hidden_by_delegate",
            family: Family::Duplicate,
            observed: crate::rows::backend_rejects(vec![edge(
                &["out"],
                RecipeFact::Unresolved(crate::rows::owned(&["b"])),
            )]),
            intent: Intent::Replace {
                policy: Policy::Delegation,
                by: Observed::LowerRejected(LowerRejection::RuleDelegationUnsupported {
                    target: "out".to_owned(),
                    rule: "r".to_owned(),
                }),
                owner: crate::ledger::RoadmapTask {
                    id: "26.2.2",
                    roadmap: crate::ledger::HARDENING_ROADMAP,
                },
            },
        },
        Row {
            id: "dup/rule_shadowed_invalid",
            family: Family::Duplicate,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::Unselected),
        },
        Row {
            id: "dup/output_siblings",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["out"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/two_outputs_sorted",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["w", "x"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/action_and_target",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["out"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/two_actions",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["act"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/foreach_collision",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["a"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/path_interior_dot",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["x/./out"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/path_double_separator",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["x//out"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/path_trailing_separator",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["x/out/"],
            ))),
            intent: Intent::Preserve(Policy::Outputs),
        },
        Row {
            id: "dup/path_leading_dot",
            family: Family::Duplicate,
            observed: emitted(vec![
                edge(&["out"], RecipeFact::Command("echo 1".to_owned())),
                group(
                    edge(&["./out"], RecipeFact::Command("echo 2".to_owned())),
                    1,
                ),
            ]),
            intent: Intent::Hold {
                policy: Policy::Outputs,
                issue: PATH_ALIAS_ISSUE,
                until: "the issue decides whether a leading `./` collides with its target",
                review: crate::ledger::HOLD_REVIEW_TASK,
            },
        },
        Row {
            id: "dup/path_parent",
            family: Family::Duplicate,
            observed: emitted(vec![
                edge(&["x/out"], RecipeFact::Command("echo 1".to_owned())),
                group(
                    edge(&["x/z/../out"], RecipeFact::Command("echo 2".to_owned())),
                    1,
                ),
            ]),
            intent: Intent::Hold {
                policy: Policy::Outputs,
                issue: PATH_ALIAS_ISSUE,
                until: "the issue decides whether an interior `..` collides with its target",
                review: crate::ledger::HOLD_REVIEW_TASK,
            },
        },
        Row {
            id: "dup/output_before_selection",
            family: Family::Duplicate,
            observed: Observed::LowerRejected(LowerRejection::DuplicateOutput(crate::rows::owned(
                &["out"],
            ))),
            intent: Intent::Preserve(Policy::ErrorOrder),
        },
    ]
});

/// A description-carrying edge, so the `described` helper stays referenced
/// even when no row happens to need it in this family.
const _: fn() = || {
    let _ = described(
        edge(&["out"], RecipeFact::Command("echo 1".to_owned())),
        "D",
    );
};

/// Every `dup/*` row, as a slice.
#[must_use]
pub fn rows() -> &'static [Row] {
    &ROWS
}
