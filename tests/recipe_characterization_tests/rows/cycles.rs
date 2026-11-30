//! `cyc/*` rows: prerequisite cycles.
//!
//! Every row preserves `POL-CYCLES`: the cycle is a closed path starting at its
//! smallest member, and it is reported only when every entry lowered.

use crate::ledger::{Family, Intent, LowerRejection, Observed, Policy, Row};

/// Every `cyc/*` row.
pub static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| {
    vec![
        Row {
            id: "cyc/two_targets",
            family: Family::Cycle,
            observed: Observed::LowerRejected(LowerRejection::CircularDependency(
                crate::rows::owned(&["a", "b", "a"]),
            )),
            intent: Intent::Preserve(Policy::Cycles),
        },
        Row {
            id: "cyc/self_dependency",
            family: Family::Cycle,
            observed: Observed::LowerRejected(LowerRejection::CircularDependency(
                crate::rows::owned(&["a", "a"]),
            )),
            intent: Intent::Preserve(Policy::Cycles),
        },
        Row {
            id: "cyc/dependency_only",
            family: Family::Cycle,
            observed: Observed::LowerRejected(LowerRejection::CircularDependency(
                crate::rows::owned(&["a", "b", "a"]),
            )),
            intent: Intent::Preserve(Policy::Cycles),
        },
        Row {
            id: "cyc/selection_error_first",
            family: Family::Cycle,
            observed: Observed::LowerRejected(LowerRejection::RuleNotFound {
                target: "c".to_owned(),
                rule: "nope".to_owned(),
            }),
            intent: Intent::Preserve(Policy::ErrorOrder),
        },
    ]
});

/// Every `cyc/*` row, as a slice.
#[must_use]
pub fn rows() -> &'static [Row] {
    &ROWS
}
