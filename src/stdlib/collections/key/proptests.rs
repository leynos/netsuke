//! Property coverage for the bounded collection key walk.
//!
//! Each property compares the charged counters with an independent model of
//! the traversal work: the closed form for a shared two-child chain, the
//! two-charges-per-item shape of a sequence, and the byte length of a string.
//! These models catch a walk that forgets a node, skips a repeated descendant,
//! or charges the wrong counter, without restating the implementation.

use minijinja::value::Value;
use proptest::prelude::*;

use super::{CollectionFilter, KeyBudget, KeyLimits};

/// Return the occurrence count of a two-child chain with `levels` levels.
///
/// The empty chain is one root occurrence, and each level adds a pair whose
/// index and item each cost one occurrence: `O(0) = 1`, `O(n) = 3 + 2 O(n-1)`.
fn shared_pair_occurrences(levels: u32) -> u64 {
    (1_u64 << (levels + 2)) - 3
}

proptest! {
    /// A shared chain is charged once per visited occurrence.
    #[test]
    fn shared_chains_charge_every_occurrence(levels in 0_u32..=14) {
        let mut shared = Value::from(Vec::<Value>::new());
        for _ in 0..levels {
            shared = Value::from(vec![shared.clone(), shared.clone()]);
        }
        let mut budget = KeyBudget::new(KeyLimits::DEFAULT, CollectionFilter::Uniq);
        budget
            .admit(&shared)
            .expect("the chain fits the production occurrence ceiling");
        prop_assert_eq!(budget.occurrences(), shared_pair_occurrences(levels));
    }

    /// A flat sequence charges its root, each index, and each item.
    #[test]
    fn sequences_charge_two_occurrences_per_item(count in 0_usize..=1_000) {
        let value = Value::from((0..count).map(Value::from).collect::<Vec<_>>());
        let mut budget = KeyBudget::new(KeyLimits::DEFAULT, CollectionFilter::Uniq);
        budget
            .admit(&value)
            .expect("a thousand items fit the production occurrence ceiling");
        let item_count = u64::try_from(count).expect("the bounded count fits u64");
        prop_assert_eq!(budget.occurrences(), 1 + 2 * item_count);
    }

    /// A string charges exactly its byte length and one occurrence.
    #[test]
    fn strings_charge_their_bytes(text in "[a-z]{0,64}") {
        let value = Value::from(text.as_str());
        let mut budget = KeyBudget::new(KeyLimits::DEFAULT, CollectionFilter::Uniq);
        budget
            .admit(&value)
            .expect("a short string fits the production budget");
        let bytes = u64::try_from(text.len()).expect("the bounded length fits u64");
        prop_assert_eq!(budget.bytes(), bytes);
        prop_assert_eq!(budget.occurrences(), 1);
    }
}
