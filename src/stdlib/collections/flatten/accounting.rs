//! Check per-counter admission at exhaustion and under contention.

use super::{Charge, FlattenBudget, FlattenLimits, Ordering};
use proptest::prelude::*;
use rstest::rstest;

#[rstest]
#[case(0, 0)]
#[case(2, 0)]
#[case(usize::MAX, usize::MAX - 1)]
fn exhaustion_preserves_both_counters(#[case] ceiling: usize, #[case] initial: usize) {
    let budget = FlattenBudget::new(FlattenLimits::for_test(1, ceiling, ceiling));
    for (charge, counter) in [
        (Charge::Visit, &budget.counters.visits),
        (Charge::Leaf, &budget.counters.leaves),
    ] {
        counter.store(initial, Ordering::Relaxed);
        for _ in initial..ceiling {
            assert!(budget.record(charge).is_ok(), "{charge:?} should fit");
        }
        for _ in 0..2 {
            assert!(budget.record(charge).is_err(), "{charge:?} should refuse");
            assert_eq!(
                counter.load(Ordering::Relaxed),
                ceiling,
                "refused {charge:?} changed usage"
            );
        }
    }
}

proptest! {
    #[test]
    fn exhaustion_is_monotone(limit in 0usize..16, attempts in 1usize..32) {
        let budget = FlattenBudget::new(FlattenLimits::for_test(1, limit, 0));
        for prior in 0..attempts {
            prop_assert_eq!(budget.record(Charge::Visit).is_ok(), prior < limit);
            prop_assert_eq!(budget.counters.visits.load(Ordering::Relaxed), limit.min(prior + 1));
        }
    }
}

#[test]
fn only_one_contender_takes_the_last_unit() {
    use loom::sync::{Arc, atomic::AtomicUsize};
    loom::model(|| {
        let count = Arc::new(AtomicUsize::new(usize::MAX - 1));
        let contender = Arc::clone(&count);
        let charge = |counter: &AtomicUsize| {
            counter
                .fetch_update(
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                    super::admit_unit(usize::MAX),
                )
                .is_ok()
        };
        let worker = loom::thread::spawn(move || charge(&contender));
        let admitted = charge(&count);
        assert_ne!(
            admitted,
            worker.join().expect("worker should finish"),
            "exactly one charge should succeed"
        );
        assert_eq!(
            count.load(Ordering::Relaxed),
            usize::MAX,
            "refusal should preserve exhaustion"
        );
    });
}
