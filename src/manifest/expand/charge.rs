//! Charge the shared manifest budget for `foreach` expansion work.
//!
//! Expansion charges three resources per admitted item: one expanded entry,
//! the bytes retained by the source and item clones, and any serialization
//! growth the item gains when it is written into its `vars` entry. Keeping
//! them in one helper makes the order explicit: the entry and retained-byte
//! charges happen before the source is cloned, and the growth charge happens
//! only after the item has been serialized. Estimator failures are mapped
//! here too, so a value that cannot be enumerated keeps its own diagnostic
//! instead of being reported as budget exhaustion.

use super::ExpansionContext;
use crate::manifest::budget::adapter::BudgetErrorExt;
use crate::manifest::budget::{
    CardinalityLimit, ManifestBudgetExhaustion, ManifestBudgetStage, retained_size,
};
use anyhow::Result;
use minijinja::ErrorKind;

/// Charge one `foreach` expansion against the shared manifest budget.
pub(super) struct ItemCharger<'a> {
    /// Supplies the shared budget and the stage each charge names.
    context: &'a ExpansionContext<'a>,
}

impl<'a> ItemCharger<'a> {
    /// Pair the charger with the expansion it charges for.
    pub(super) const fn new(context: &'a ExpansionContext<'a>) -> Self {
        Self { context }
    }

    /// Charge the item position and one expanded entry.
    ///
    /// Both charges happen before `when`, so a filtered item still consumes
    /// its iterator position and entry count.
    ///
    /// # Errors
    ///
    /// Returns a budget error when either limit is exhausted.
    pub(super) fn charge_entry(&self, index: usize) -> Result<()> {
        self.context
            .budget
            .check_cardinality(index, CardinalityLimit::Foreach)
            .map_err(budget_error)?;
        self.context
            .budget
            .charge_expanded_entry(ManifestBudgetStage::ExpansionAggregate)
            .map_err(budget_error)
    }

    /// Charge the source, item, and injected-key bytes retained by one item.
    ///
    /// # Errors
    ///
    /// Returns a budget error when the modelled total exceeds the remaining
    /// allowance.
    pub(super) fn charge_retained(&self, source_bytes: usize, item_bytes: usize) -> Result<()> {
        let retained_bytes = source_bytes
            .checked_add(item_bytes)
            .and_then(|total| total.checked_add(retained_size::iteration_overhead()))
            .ok_or_else(|| budget_error(self.exhaustion()))?;
        self.charge_bytes(retained_bytes)
    }

    /// Charge modelled serialization growth beyond the item's earlier estimate.
    ///
    /// # Errors
    ///
    /// Returns a budget error when the growth exceeds the remaining allowance.
    pub(super) fn charge_growth(&self, item_bytes: usize, serialized_bytes: usize) -> Result<()> {
        if serialized_bytes <= item_bytes {
            return Ok(());
        }
        self.charge_bytes(serialized_bytes - item_bytes)
    }

    /// Charge a byte amount against the aggregate expansion allowance.
    fn charge_bytes(&self, amount: usize) -> Result<()> {
        self.context
            .budget
            .charge_expanded_bytes(ManifestBudgetStage::ExpansionAggregate, amount)
            .map_err(budget_error)
    }

    /// Describe a byte refusal that carries no manifest data.
    const fn exhaustion(&self) -> ManifestBudgetExhaustion {
        self.context
            .budget
            .expanded_bytes_exhaustion(ManifestBudgetStage::ExpansionAggregate)
    }
}

/// Present an adapter estimate failure as a `MiniJinja` error source.
///
/// `MiniJinja` attaches one concrete error as its source, while the domain
/// keeps a boxed trait object; this wrapper forwards the display and source
/// chain without exposing either type outside the adapter.
#[derive(Debug)]
struct ApiEstimateError(Box<dyn std::error::Error + Send + Sync>);

impl std::fmt::Display for ApiEstimateError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl std::error::Error for ApiEstimateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

/// Convert one budget refusal into an expansion error.
fn budget_error(exhaustion: ManifestBudgetExhaustion) -> anyhow::Error {
    exhaustion.into_error(ErrorKind::InvalidOperation).into()
}

/// Convert one retained-size estimate failure into an expansion error.
///
/// An exhausted estimate is a budget refusal. Any other variant reports the
/// engine failure that stopped the estimate as an invalid operation, keeping
/// its source, so a value that cannot be enumerated is never misreported as
/// budget exhaustion.
pub(super) fn estimate_error(
    context: &ExpansionContext<'_>,
    error: retained_size::EstimateError,
) -> minijinja::Error {
    match error {
        retained_size::EstimateError::Exceeded => context
            .budget
            .expanded_bytes_exhaustion(ManifestBudgetStage::ExpansionAggregate)
            .into_error(ErrorKind::InvalidOperation),
        retained_size::EstimateError::Unreadable { reason } => minijinja::Error::new(
            ErrorKind::InvalidOperation,
            crate::localization::message(
                crate::localization::keys::MANIFEST_FOREACH_SERIALISE_ITEM,
            )
            .to_string(),
        )
        .with_source(ApiEstimateError(reason)),
    }
}
