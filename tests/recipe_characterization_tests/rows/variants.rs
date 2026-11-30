//! `var/*` rows: command, script, and selector forms.
//!
//! `POL-RECIPE-FORMS` fixes the admissible shapes. Two rows hold: empty and
//! blank scalar commands, which lowering accepts and emission emits as an empty
//! Ninja binding that Ninja itself rejects.

use crate::{
    ledger::{Family, Intent, LoadRejection, Observed, Policy, Row},
    observation::RecipeFact,
    rows::{edge, emitted},
};

/// Issue #1233, which decides admission for empty and blank scalar commands.
const BLANK_COMMAND_ISSUE: u32 = 1233;

/// Every `var/*` row.
pub static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| {
    vec![
        Row {
            id: "var/scalar",
            family: Family::Variant,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Command("echo a".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/list",
            family: Family::Variant,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::CommandList {
                    entries: crate::rows::owned(&["echo a", "echo b"]),
                    isolated: false,
                },
            )]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/single_item_list",
            family: Family::Variant,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::CommandList {
                    entries: crate::rows::owned(&["echo a"]),
                    isolated: false,
                },
            )]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/isolated_list",
            family: Family::Variant,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::CommandList {
                    entries: crate::rows::owned(&["echo a", "echo b"]),
                    isolated: true,
                },
            )]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/script",
            family: Family::Variant,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::Script("echo a".to_owned()),
            )]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/empty_script",
            family: Family::Variant,
            observed: emitted(vec![edge(&["out"], RecipeFact::Script("".to_owned()))]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/empty_command",
            family: Family::Variant,
            // An empty *scalar* is a real command, distinct from the
            // dependency-only marker, which only the absent value produces.
            observed: emitted(vec![edge(&["out"], RecipeFact::Command("".to_owned()))]),
            intent: Intent::Hold {
                policy: Policy::RecipeForms,
                issue: BLANK_COMMAND_ISSUE,
                until: "the issue decides whether an empty scalar command is admissible",
                review: crate::ledger::HOLD_REVIEW_TASK,
            },
        },
        Row {
            id: "var/blank_command",
            family: Family::Variant,
            observed: emitted(vec![edge(&["out"], RecipeFact::Command("  ".to_owned()))]),
            intent: Intent::Hold {
                policy: Policy::RecipeForms,
                issue: BLANK_COMMAND_ISSUE,
                until: "the issue decides whether a blank scalar command is admissible",
                review: crate::ledger::HOLD_REVIEW_TASK,
            },
        },
        Row {
            id: "var/blank_list_entries",
            family: Family::Variant,
            observed: emitted(vec![edge(
                &["out"],
                RecipeFact::CommandList {
                    entries: crate::rows::owned(&["", ""]),
                    isolated: false,
                },
            )]),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/null_command",
            family: Family::Variant,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/null_script",
            family: Family::Variant,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/null_rule",
            family: Family::Variant,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/null_delegate",
            family: Family::Variant,
            observed: Observed::LoadRejected(LoadRejection::MissingRecipe),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/all_three",
            family: Family::Variant,
            observed: Observed::LoadRejected(LoadRejection::MutuallyExclusive),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
        Row {
            id: "var/selector_with_isolation",
            family: Family::Variant,
            observed: Observed::LoadRejected(LoadRejection::IsolationNeedsCommandList),
            intent: Intent::Preserve(Policy::RecipeForms),
        },
    ]
});

/// Every `var/*` row, as a slice.
#[must_use]
pub fn rows() -> &'static [Row] {
    &ROWS
}
