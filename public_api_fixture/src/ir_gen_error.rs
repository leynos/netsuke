//! Type-check the public IR-generation error surface.

use netsuke::ir::IrGenError;
use netsuke::localization::{self, keys};

/// Report whether `error` is the manifest-validation error for a missing recipe.
#[must_use]
pub fn is_missing_recipe(error: &IrGenError) -> bool {
    matches!(error, IrGenError::InvalidManifest { message } if *message == "missing recipe")
}

/// Construct the manifest-validation error as an external caller.
#[must_use]
pub const fn missing_recipe() -> IrGenError {
    IrGenError::InvalidManifest {
        message: "missing recipe",
    }
}

/// Report whether `error` is delayed recipe expansion exhausting its ceiling.
#[must_use]
pub const fn is_expansion_budget_exceeded(error: &IrGenError) -> bool {
    matches!(
        error,
        IrGenError::RecipeExpansionBudgetExceeded { limit, .. } if *limit > 0
    )
}

/// Construct the delayed-expansion error as an external caller.
#[must_use]
pub fn expansion_budget_exceeded() -> IrGenError {
    IrGenError::RecipeExpansionBudgetExceeded {
        limit: 64,
        message: localization::message(keys::IR_RECIPE_EXPANSION_BUDGET_EXCEEDED)
            .with_arg("limit", 64),
    }
}

/// Return the ceiling and localized message carried by the expansion error.
#[must_use]
pub fn expansion_budget_parts(error: &IrGenError) -> Option<(u64, String)> {
    match error {
        IrGenError::RecipeExpansionBudgetExceeded { limit, message } => {
            Some((*limit, message.to_string()))
        }
        _ => None,
    }
}
