//! Account delayed recipe-binding expansion against one shared byte budget.
//!
//! Manifest rendering bounds the template text that carries `{{ ins }}` and
//! `{{ outs }}` markers, but each accepted marker is replaced later by a
//! complete path list. One aggregate budget spans every action and target in a
//! lowering pass so splitting the expansion across commands cannot multiply the
//! ceiling. Only binding bytes are charged: literal template text was already
//! bounded during rendering.

use crate::ir::IrGenError;
use crate::localization::{self, keys};

/// Track the binding bytes remaining across one manifest-to-IR lowering pass.
#[derive(Debug)]
pub(crate) struct RecipeExpansionBudget {
    /// Configured rendered-manifest byte ceiling.
    limit: u64,
    /// Bytes still available to delayed binding appends.
    remaining: u64,
}

impl RecipeExpansionBudget {
    /// Create a budget from the configured rendered-manifest byte ceiling.
    pub(crate) fn new(limit: usize) -> Self {
        let ceiling = u64::try_from(limit).unwrap_or(u64::MAX);
        Self {
            limit: ceiling,
            remaining: ceiling,
        }
    }

    /// Charge one binding append against the remaining allowance.
    ///
    /// The charge is accepted at exact equality and subtracted only after the
    /// comparison succeeds, so a rejected append never consumes allowance.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError::RecipeExpansionBudgetExceeded`] when the binding
    /// would take the aggregate past the configured ceiling. The diagnostic
    /// carries only the numeric ceiling, never command text or path data.
    pub(crate) fn charge(&mut self, bytes: usize) -> Result<(), IrGenError> {
        let charged = u64::try_from(bytes).unwrap_or(u64::MAX);
        if charged > self.remaining {
            return Err(IrGenError::RecipeExpansionBudgetExceeded {
                limit: self.limit,
                message: localization::message(keys::IR_RECIPE_EXPANSION_BUDGET_EXCEEDED)
                    .with_arg("limit", self.limit),
            });
        }
        self.remaining -= charged;
        Ok(())
    }

    /// Return the bytes still available, for property-test observation.
    #[cfg(test)]
    const fn remaining(&self) -> u64 {
        self.remaining
    }
}

impl Default for RecipeExpansionBudget {
    /// Use the production rendered-manifest ceiling for test-only entry points.
    fn default() -> Self {
        Self::new(crate::manifest::ManifestBudgetLimits::default().rendered_manifest_bytes)
    }
}

#[cfg(test)]
mod tests {
    //! Verify the aggregate charge boundaries.

    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    proptest! {
        #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

        /// Accepted charges never exceed the ceiling, and refusals preserve it.
        ///
        /// A refusal must happen exactly when the next charge is larger than
        /// the remaining allowance, and the rejected charge must not consume
        /// any of it.
        #[test]
        fn arbitrary_charge_sequences_preserve_the_aggregate_invariant(
            limit in 0usize..=4_096,
            charges in prop::collection::vec(0usize..=8_192, 0..32),
        ) {
            let ceiling = u64::try_from(limit).expect("a test ceiling must fit u64");
            let mut budget = RecipeExpansionBudget::new(limit);
            let mut accepted = 0u64;
            for bytes in charges {
                let before = budget.remaining();
                let charged = u64::try_from(bytes).expect("a test charge must fit u64");
                match budget.charge(bytes) {
                    Ok(()) => {
                        prop_assert!(
                            charged <= before,
                            "an accepted {charged}-byte charge exceeded the {before}-byte allowance"
                        );
                        prop_assert_eq!(
                            budget.remaining(),
                            before - charged,
                            "an accepted charge must consume exactly its byte count"
                        );
                        accepted += charged;
                    }
                    Err(error) => {
                        prop_assert!(
                            charged > before,
                            "a {charged}-byte charge was refused with {before} bytes remaining"
                        );
                        prop_assert_eq!(
                            budget.remaining(),
                            before,
                            "a refused charge must not consume allowance"
                        );
                        prop_assert!(
                            matches!(
                                error,
                                IrGenError::RecipeExpansionBudgetExceeded { limit: reported, .. }
                                    if reported == ceiling
                            ),
                            "a refusal must report the configured ceiling {ceiling}: {error:?}"
                        );
                    }
                }
                prop_assert!(
                    accepted <= ceiling,
                    "accepted charges totalled {accepted} above the {ceiling}-byte ceiling"
                );
            }
            prop_assert_eq!(
                accepted + budget.remaining(),
                ceiling,
                "accepted charges plus the remaining allowance must equal the ceiling"
            );
        }
    }

    #[rstest]
    #[case::exact_limit(8, true)]
    #[case::one_byte_over(9, false)]
    fn charge_accepts_the_exact_allowance_and_rejects_one_more(
        #[case] requested_bytes: usize,
        #[case] should_succeed: bool,
    ) {
        const LIMIT: usize = 8;
        let mut budget = RecipeExpansionBudget::new(LIMIT);
        let result = budget.charge(requested_bytes);

        assert_eq!(
            result.is_ok(),
            should_succeed,
            "a {requested_bytes}-byte charge against a {LIMIT}-byte budget had the wrong outcome"
        );
        if let Err(IrGenError::RecipeExpansionBudgetExceeded { limit, .. }) = result {
            assert_eq!(limit, LIMIT as u64, "the refusal must name the ceiling");
        }
    }

    #[test]
    fn repeated_charges_share_one_remaining_allowance() {
        let mut budget = RecipeExpansionBudget::new(4);
        budget
            .charge(3)
            .expect("three bytes must fit a four-byte budget");
        let error = budget
            .charge(2)
            .expect_err("the second charge must exceed the remaining byte");
        assert!(
            matches!(
                error,
                IrGenError::RecipeExpansionBudgetExceeded { limit: 4, .. }
            ),
            "unexpected error after partial consumption: {error:?}"
        );
        budget
            .charge(1)
            .expect("the remaining byte must still admit an exact charge");
        let depleted_error = budget
            .charge(1)
            .expect_err("a depleted budget must refuse the next byte");
        assert!(
            matches!(
                depleted_error,
                IrGenError::RecipeExpansionBudgetExceeded { limit: 4, .. }
            ),
            "unexpected error for a depleted budget: {depleted_error:?}"
        );
    }
}
