//! Tests for the recipe-scan budget.

use super::Budget;

/// The budget admits work that exactly consumes its remaining allowance.
#[test]
fn a_charge_at_the_exact_limit_is_admitted() {
    let mut budget = Budget::new(4);
    assert!(
        budget.charge(4),
        "work equal to the limit should be admitted"
    );
    assert!(
        !budget.is_exhausted(),
        "an exact charge must not exhaust the budget"
    );
}

/// One byte over the limit is refused, and the refusal is sticky.
#[test]
fn a_charge_over_the_limit_is_refused_and_sticky() {
    let mut budget = Budget::new(4);
    assert!(!budget.charge(5), "work over the limit should be refused");
    assert!(
        budget.is_exhausted(),
        "a refusal must mark the analysis incomplete"
    );
    assert!(!budget.charge(0), "a refused budget must stay refused");
}

/// Charges accumulate against one allowance rather than resetting per call.
#[test]
fn charges_accumulate_against_one_allowance() {
    let mut budget = Budget::new(4);
    assert!(budget.charge(3), "the first charge should fit");
    assert!(
        !budget.charge(2),
        "the second charge should exceed the total"
    );
    assert!(
        budget.is_exhausted(),
        "the cumulative refusal should be recorded"
    );
}
