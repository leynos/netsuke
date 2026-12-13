//! Property tests for the directory-rule classifier.
//!
//! The classifier propagates a positive reachability result backwards over
//! reverse delegation edges. The oracle answers the same question with a plain
//! depth-first search over the forward graph, so agreement across generated
//! graphs is independent evidence that the memoized pass preserves the
//! recursive answer.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;

use crate::ast::{CommandIsolation, Recipe, Rule, StringOrList};

use super::budget::budget_for;
use super::classify::{DirectoryRules, NoScanObserver};
use super::directory_recipe::recipe_creates_directory;
use super::scan_counter::{self, CountingScanObserver, delegation_scans, rule_scans};

/// A rule name drawn from a small alphabet so duplicates are common.
fn rule_name() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["a", "b", "c", "d"]).prop_map(str::to_owned)
}

/// A delegation list, possibly empty or naming undeclared rules.
fn delegation() -> impl Strategy<Value = StringOrList> {
    prop_oneof![
        3 => rule_name().prop_map(StringOrList::String),
        2 => prop::collection::vec(rule_name(), 0..=3).prop_map(StringOrList::List),
    ]
}

/// A command list, including empty and mixed shapes.
fn command_list() -> impl Strategy<Value = StringOrList> {
    prop::collection::vec(
        prop::sample::select(vec!["mkdir -p out", "echo plain"]),
        0..=3,
    )
    .prop_map(|items| StringOrList::List(items.into_iter().map(str::to_owned).collect()))
}

/// A recipe of any supported shape.
fn recipe() -> impl Strategy<Value = Recipe> {
    prop_oneof![
        3 => prop::sample::select(vec!["mkdir -p out", "echo plain", ""])
            .prop_map(|text| Recipe::Command {
                isolation: CommandIsolation::Shared,
                command: StringOrList::String(text.to_owned()),
            }),
        2 => command_list().prop_map(|command| Recipe::Command {
            isolation: CommandIsolation::Shared,
            command,
        }),
        1 => delegation().prop_map(|rule| Recipe::Rule { rule }),
        1 => prop::sample::select(vec!["mkdir -p out", "echo plain"])
            .prop_map(|text| Recipe::Script { script: text.to_owned() }),
    ]
}

/// One rule declaration.
fn rule() -> impl Strategy<Value = Rule> {
    (rule_name(), recipe()).prop_map(|(name, recipe)| Rule {
        name,
        recipe,
        description: None,
    })
}

/// A bounded rule section, with duplicate names allowed.
fn rules() -> impl Strategy<Value = Vec<Rule>> {
    prop::collection::vec(rule(), 0..=8)
}

/// Resolve `recipe` with a depth-first search over the forward graph.
///
/// The visited set makes a delegation cycle terminate; a node that cannot
/// reach a seed stays negative for the rest of this root's search.
fn reaches_directory(
    recipe: &Recipe,
    rules: &BTreeMap<&str, &Recipe>,
    visited: &mut BTreeSet<String>,
) -> bool {
    match recipe {
        Recipe::Rule { rule } => names(rule).into_iter().any(|name| {
            if !visited.insert(name.to_owned()) {
                return false;
            }
            rules
                .get(name)
                .is_some_and(|referenced| reaches_directory(referenced, rules, visited))
        }),
        Recipe::Command { .. } | Recipe::Script { .. } => recipe_creates_directory(recipe),
    }
}

/// Borrow the entries of a string-or-list.
fn names(list: &StringOrList) -> Vec<&str> {
    match list {
        StringOrList::Empty => Vec::new(),
        StringOrList::String(name) => vec![name.as_str()],
        StringOrList::List(values) => values.iter().map(String::as_str).collect(),
    }
}

/// Index `rules` with the last declaration winning a duplicate name.
fn index(rules: &[Rule]) -> BTreeMap<&str, &Recipe> {
    rules
        .iter()
        .map(|rule| (rule.name.as_str(), &rule.recipe))
        .collect()
}

/// Build the selector that asks whether a named rule resolves to a directory.
fn selector(name: &str) -> Recipe {
    Recipe::Rule {
        rule: StringOrList::String(name.to_owned()),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The memoized classifier agrees with the depth-first oracle.
    #[test]
    fn classification_matches_the_reference_oracle(rules in rules()) {
        let indexed = index(&rules);
        let classified = DirectoryRules::classify(&rules, &mut NoScanObserver)
            .expect("the derived budget should complete");
        for (&name, &recipe) in &indexed {
            let mut visited = BTreeSet::new();
            let expected = reaches_directory(recipe, &indexed, &mut visited);
            prop_assert_eq!(
                classified.creates_directory(&selector(name)),
                expected,
                "rule {} should match the oracle",
                name
            );
        }
    }

    /// A truncated pass never marks a rule the full pass rejects, and the
    /// derived budget always completes.
    #[test]
    fn an_exhausted_budget_never_exceeds_the_full_classification(rules in rules()) {
        let indexed = index(&rules);
        let full = DirectoryRules::classify(&rules, &mut NoScanObserver)
            .expect("the derived budget should complete");
        let limit = budget_for(&rules);
        for budget in 0..=limit {
            let mut observer = NoScanObserver;
            let partial = match DirectoryRules::classify_with_budget(&rules, budget, &mut observer) {
                Ok(completed) => completed,
                Err(exhausted) => exhausted.into_partial(),
            };
            for &name in indexed.keys() {
                if partial.creates_directory(&selector(name)) {
                    prop_assert!(
                        full.creates_directory(&selector(name)),
                        "a truncated pass marked {} that the full pass rejects",
                        name
                    );
                }
            }
        }
        prop_assert!(
            DirectoryRules::classify_with_budget(&rules, limit, &mut NoScanObserver).is_ok(),
            "the derived budget must complete a correct pass"
        );
    }

    /// The observed scans stay within the derived budget, and each distinct
    /// rule is scanned once.
    #[test]
    fn observed_scans_stay_within_the_derived_budget(rules in rules()) {
        scan_counter::reset();
        let result = DirectoryRules::classify(&rules, &mut CountingScanObserver);
        prop_assert!(result.is_ok(), "the derived budget should complete");
        let observed = rule_scans().saturating_add(delegation_scans());
        prop_assert!(
            observed <= budget_for(&rules),
            "observed work {} exceeded the derived budget {}",
            observed,
            budget_for(&rules)
        );
        let distinct: BTreeSet<&str> = rules.iter().map(|rule| rule.name.as_str()).collect();
        prop_assert_eq!(
            rule_scans(),
            distinct.len(),
            "each distinct rule should be scanned once"
        );
    }
}
