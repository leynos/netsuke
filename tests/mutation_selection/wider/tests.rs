//! The difference is a multiset, and the seeded control must be non-empty.

use std::time::Duration;

use super::budget::Budget;
use super::observation::difference;
use super::{Outcome, Violation, require_clean, require_seeded_rejected};
use crate::mutation_selection::catalogue::{Mutant, Position, Span};

/// A minimal record at one line and column.
fn record(file: &str, line: usize, column: usize, replacement: &str) -> Mutant {
    Mutant {
        file: file.to_owned(),
        function: None,
        span: Span {
            start: Position { line, column },
            end: Position {
                line,
                column: column.saturating_add(1),
            },
        },
        replacement: replacement.to_owned(),
    }
}

#[test]
fn duplicate_records_are_counted_rather_than_duplicated() {
    let one = record("src/a.rs", 4, 5, "0");
    let suppressed = difference(&[one.clone(), one.clone()], std::slice::from_ref(&one))
        .expect("the multiset difference is defined");

    assert_eq!(
        suppressed.len(),
        1,
        "two counterfactual records minus one effective record leave one"
    );
}

#[test]
fn an_effective_record_absent_from_the_counterfactual_is_an_error() {
    let effective = record("src/a.rs", 4, 5, "0");
    let error = difference(&[], &[effective]).expect_err("an exclusion cannot add a mutation");
    assert!(
        error.to_string().contains("selection changed"),
        "the failure must name the inconsistency: {error}"
    );
}

#[test]
fn an_expired_budget_is_an_error() {
    let error = Budget::new(Duration::ZERO)
        .remaining()
        .expect_err("a zero budget has no time left");
    assert!(
        error.to_string().contains("deadline"),
        "the failure must name the deadline: {error}"
    );
}

#[test]
fn a_compiled_scope_violation_is_reported() {
    let finding = Violation {
        file: "src/hasher.rs".to_owned(),
        label: "hash".to_owned(),
        line: 7,
        column: 9,
        mutations: 2,
    };
    require_clean(std::slice::from_ref(&finding)).expect_err("a violation must fail the contract");
    assert!(
        finding.describe().contains("src/hasher.rs:7:9"),
        "the finding must name its coordinates: {}",
        finding.describe()
    );
}

#[test]
fn a_seeded_finding_must_name_the_seeded_file() {
    let finding = Violation {
        file: "src/hasher.rs".to_owned(),
        label: "hash".to_owned(),
        line: 7,
        column: 9,
        mutations: 1,
    };
    let wrong = Outcome {
        violations: Vec::new(),
        seeded_file: "src/other.rs".to_owned(),
        seeded_violations: vec![finding],
    };
    require_seeded_rejected(&wrong)
        .expect_err("a finding for another file is not the seeded control");
}

#[test]
fn a_seeded_finding_rejects_the_seed_for_its_own_reason() {
    let finding = Violation {
        file: "src/hasher.rs".to_owned(),
        label: "hash".to_owned(),
        line: 7,
        column: 9,
        mutations: 1,
    };
    let outcome = Outcome {
        violations: Vec::new(),
        seeded_file: "src/hasher.rs".to_owned(),
        seeded_violations: vec![finding],
    };
    require_clean(&outcome.violations).expect("the effective lane is clean");
    require_seeded_rejected(&outcome).expect("the seed is rejected");
}
