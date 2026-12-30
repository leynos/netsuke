//! Charges macro evaluation to the shared manifest budget.
//!
//! Every macro evaluation reserves fuel before it runs and refunds what it did
//! not use after it succeeds. Keeping those steps here leaves
//! [`super::invocation`] to resolve and evaluate macros. Only macro evaluation
//! may use this module: other stages reserve their own fuel, so a refusal names
//! the stage that caused it.

use crate::manifest::budget::adapter::{BudgetErrorExt, preserves_budget_exhaustion};
use crate::manifest::budget::{ManifestBudget, ManifestBudgetStage};
use minijinja::{Environment, Error, ErrorKind, State};

/// Reserve one macro evaluation and return a copy of `env` limited to it.
///
/// Invocation needs the copy because a callback only borrows the environment.
/// The copy includes every loaded template, so a caller that can change the
/// environment should use [`with_reserved_macro_fuel`] instead.
///
/// # Errors
///
/// Reject the evaluation when the shared manifest fuel is exhausted.
pub(super) fn reserve_macro_environment<'a>(
    env: &Environment<'a>,
    budget: &ManifestBudget,
) -> Result<Environment<'a>, Error> {
    let fuel = reserve_macro_fuel(budget)?;
    let mut bounded = env.clone();
    bounded.set_fuel(Some(fuel));
    Ok(bounded)
}

/// Run `evaluate` on `env` under reserved fuel, then restore its fuel setting.
///
/// Nothing is copied, so registering many macros does not copy the growing
/// template store once per macro.
///
/// # Errors
///
/// Reject the evaluation when the shared manifest fuel is exhausted, and
/// propagate the error `evaluate` returns.
pub(super) fn with_reserved_macro_fuel<T>(
    env: &mut Environment<'_>,
    budget: &ManifestBudget,
    evaluate: impl FnOnce(&Environment<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let fuel = reserve_macro_fuel(budget)?;
    let previous = env.fuel();
    env.set_fuel(Some(fuel));
    let outcome = evaluate(env);
    env.set_fuel(previous);
    outcome
}

/// Return the fuel a successful macro evaluation left unused to `budget`.
pub(super) fn refund_unused_macro_fuel(state: &State<'_, '_>, budget: &ManifestBudget) {
    if let Some((_, unused)) = state.fuel_levels() {
        budget.refund_unused_fuel(unused);
    }
}

/// Translate engine fuel exhaustion into the manifest budget diagnostic.
///
/// A macro body may call a native callback that reports its own exhausted
/// counter as `OutOfFuel`. That error already carries typed exhaustion, so
/// replacing it here would misreport the stage and counter.
pub(super) fn map_macro_fuel_exhaustion(error: Error, budget: &ManifestBudget) -> Error {
    if error.kind() == ErrorKind::OutOfFuel && !preserves_budget_exhaustion(&error) {
        budget
            .fuel_exhaustion(ManifestBudgetStage::Macro)
            .into_error(ErrorKind::OutOfFuel)
    } else {
        error
    }
}

/// Take one macro evaluation's fuel from the shared allowance.
fn reserve_macro_fuel(budget: &ManifestBudget) -> Result<u64, Error> {
    budget
        .reserve_fuel(ManifestBudgetStage::Macro)
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::OutOfFuel))
}
