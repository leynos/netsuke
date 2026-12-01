//! Property tests for the collection allowance boundary.
//!
//! The example cases pin specific ceilings. These properties check the same
//! contract across a generated range: the first refused member sits exactly at
//! the tighter of the call and aggregate ceilings, the refusal reports that
//! ceiling's counter, stage, and limit, and clones drawn from one budget spend
//! a single shared aggregate rather than one each.

use crate::manifest::ManifestBudgetLimits;
use crate::manifest::budget::{
    ManifestBudget, ManifestBudgetExhaustion, ManifestBudgetKind, ManifestBudgetStage,
};
use minijinja::Error;
use proptest::prelude::*;

/// Build accounting with small crate-internal collection ceilings.
fn budget_with(call: usize, aggregate: usize) -> ManifestBudget {
    ManifestBudget::with_collection_limits(ManifestBudgetLimits::default(), call, aggregate)
        .expect("default public limits must construct manifest accounting")
}

/// Find the typed exhaustion beneath a `MiniJinja` error chain.
fn exhaustion_of(error: &Error) -> ManifestBudgetExhaustion {
    let mut source = std::error::Error::source(error);
    while let Some(current) = source {
        if let Some(exhaustion) = current.downcast_ref::<ManifestBudgetExhaustion>() {
            return *exhaustion;
        }
        source = current.source();
    }
    panic!("the adapted error must carry typed budget exhaustion: {error}");
}

/// Charge members in order, returning the first refusal with its exhaustion.
fn first_refusal(
    call: usize,
    aggregate: usize,
    members: usize,
) -> Option<(usize, ManifestBudgetExhaustion)> {
    let allowance = budget_with(call, aggregate).collection_allowance();
    for index in 0..members {
        if let Err(error) = allowance.charge_member(index) {
            return Some((index, exhaustion_of(&error)));
        }
    }
    None
}

proptest! {
    /// The first refusal sits exactly at the tighter ceiling and names it.
    #[test]
    fn first_refusal_matches_the_tighter_ceiling(
        call in 1usize..=8,
        aggregate in 1usize..=16,
        members in 0usize..=24,
    ) {
        let boundary = call.min(aggregate);
        let observed = first_refusal(call, aggregate, members);

        if members <= boundary {
            prop_assert!(
                observed.is_none(),
                "call={call} aggregate={aggregate} members={members} must fit, but {observed:?} refused"
            );
            return Ok(());
        }

        let (index, exhaustion) = observed
            .expect("a member past the tighter ceiling must be refused");
        prop_assert_eq!(index, boundary, "the refusal must sit at the tighter ceiling");

        if call <= aggregate {
            prop_assert_eq!(
                exhaustion.kind,
                ManifestBudgetKind::CollectionCallItems,
                "the call ceiling must report its own counter"
            );
            prop_assert_eq!(exhaustion.stage, ManifestBudgetStage::Collection);
            prop_assert_eq!(exhaustion.limit, call as u64);
        } else {
            prop_assert_eq!(
                exhaustion.kind,
                ManifestBudgetKind::CollectionItems,
                "the aggregate must report the manifest-wide counter"
            );
            prop_assert_eq!(
                exhaustion.stage,
                ManifestBudgetStage::CollectionAggregate
            );
            prop_assert_eq!(exhaustion.limit, aggregate as u64);
        }
    }
}

proptest! {
    /// Clones spend one shared aggregate, each with its own call width.
    #[test]
    fn clones_spend_one_aggregate(
        call in 1usize..=8,
        aggregate in 1usize..=16,
        left in 0usize..=10,
        right in 0usize..=10,
    ) {
        let budget = budget_with(call, aggregate);
        let first = budget.collection_allowance();
        let second = budget.collection_allowance();

        let first_charges = left.min(call).min(aggregate);
        for index in 0..first_charges {
            prop_assert!(
                first.charge_member(index).is_ok(),
                "call={call} aggregate={aggregate}: first clone should charge {first_charges} members"
            );
        }

        let remaining = aggregate - first_charges;
        let second_charges = right.min(call).min(remaining);
        for index in 0..second_charges {
            prop_assert!(
                second.charge_member(index).is_ok(),
                "call={call} aggregate={aggregate}: second clone should charge {second_charges} members"
            );
        }

        // The next charge fails exactly when a ceiling is still in force.
        let next_index = second_charges;
        let next_fits_call = next_index < call;
        let next_fits_aggregate = second_charges < remaining;
        let refusal = second.charge_member(next_index);
        if next_fits_call && next_fits_aggregate {
            prop_assert!(
                refusal.is_ok(),
                "call={call} aggregate={aggregate}: member {next_index} should still fit"
            );
        } else {
            let error = refusal.expect_err("a member past a ceiling must be refused");
            let exhaustion = exhaustion_of(&error);
            if next_fits_call {
                prop_assert_eq!(exhaustion.kind, ManifestBudgetKind::CollectionItems);
                prop_assert_eq!(exhaustion.stage, ManifestBudgetStage::CollectionAggregate);
                prop_assert_eq!(exhaustion.limit, aggregate as u64);
            } else {
                prop_assert_eq!(exhaustion.kind, ManifestBudgetKind::CollectionCallItems);
                prop_assert_eq!(exhaustion.stage, ManifestBudgetStage::Collection);
                prop_assert_eq!(exhaustion.limit, call as u64);
            }
        }
    }
}
