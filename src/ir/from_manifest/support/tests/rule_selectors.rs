//! Regression coverage for rejecting multi-name rule selectors.
//!
//! Rule resolution used to clone the whole selector and insertion-sort it
//! before building the rejection, so reverse-ordered input cost a quadratic
//! number of comparisons and swaps for a message that could never show more
//! than a handful of names. These tests drive the production entry point and
//! measure the comparisons it makes, so a return to full-list sorting fails
//! here rather than in a stalled validating process.

use super::super::sort_utils::{reset_string_comparisons, smallest_names, string_comparisons};
use super::super::*;
use proptest::prelude::*;
use test_support::fluent::normalize_fluent_isolates;
use test_support::{EnLocalizer, en_localizer};

/// Names large enough that a quadratic comparison count is unmistakable.
///
/// The selector is rejected before any rule lookup, so no rule map is needed.
const OVERSIZED_SELECTOR_LEN: usize = 1024;

/// Names the diagnostic is documented to report before summarising the rest.
///
/// Stated here rather than imported from the implementation, so the test pins
/// the published contract rather than agreeing with whatever the cap becomes.
const MAX_REPORTED_RULE_SELECTORS: usize = 8;

/// Build `count` reverse-ordered, zero-padded rule names.
///
/// Zero-padding makes lexical order the reverse of input order: a selector
/// merely echoed or partially sorted would not match the expected prefix.
fn reverse_ordered_names(count: usize) -> Vec<String> {
    (0..count)
        .rev()
        .map(|index| format!("name_{index:04}"))
        .collect()
}

/// Return the lexically smallest `count` names, in ascending order.
fn ascending_names(count: usize) -> Vec<String> {
    (0..count).map(|index| format!("name_{index:04}")).collect()
}

/// Reject an oversized selector after at most a linear number of comparisons.
#[rstest::rstest]
fn oversized_rule_selector_is_rejected_with_a_bounded_sample(en_localizer: EnLocalizer) {
    let _localizer = en_localizer;
    let names = reverse_ordered_names(OVERSIZED_SELECTOR_LEN);
    reset_string_comparisons();

    let error = resolve_rule(
        &StringOrList::List(names.clone()),
        &IrHashMap::default(),
        "app",
    )
    .expect_err("a selector naming many rules must be rejected");

    let comparisons = string_comparisons();
    let IrGenError::MultipleRules {
        target_name,
        rules,
        message,
    } = error
    else {
        panic!("a multi-name selector must report MultipleRules, got {error:?}");
    };

    assert_eq!(
        target_name, "app",
        "the rejection must preserve the target display name"
    );
    // The guard against a vacuous counter: zero comparisons would mean the
    // comparison seam stopped being driven at all.
    assert!(
        comparisons > 0,
        "the comparison counter must observe the retained-name comparisons"
    );
    let bound = OVERSIZED_SELECTOR_LEN * (MAX_REPORTED_RULE_SELECTORS + 1);
    assert!(
        comparisons <= bound,
        "selecting the reported sample must cost at most {bound} comparisons, made {comparisons}"
    );
    assert_eq!(
        rules,
        ascending_names(MAX_REPORTED_RULE_SELECTORS),
        "the rejection must report the lexically smallest names in ascending order"
    );

    // Fluent isolates every placeable with direction marks, which would sit
    // between the numeral and its noun in the rendered text.
    let rendered = normalize_fluent_isolates(&message.to_string());
    let omitted = OVERSIZED_SELECTOR_LEN - MAX_REPORTED_RULE_SELECTORS;
    assert!(
        rendered.contains(&format!("{omitted} more names")),
        "the message must report the {omitted} omitted names: {rendered}"
    );
}

/// Keep the existing diagnostic byte-identical for a selector small enough to
/// report in full.
#[rstest::rstest]
fn small_rule_selector_keeps_the_untruncated_diagnostic(en_localizer: EnLocalizer) {
    let _localizer = en_localizer;
    let names = vec!["c".to_owned(), "a".to_owned(), "b".to_owned()];
    let error = resolve_rule(&StringOrList::List(names), &IrHashMap::default(), "app")
        .expect_err("a selector naming three rules must be rejected");
    let IrGenError::MultipleRules { rules, message, .. } = error else {
        panic!("a multi-name selector must report MultipleRules, got {error:?}");
    };

    assert_eq!(
        rules,
        vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
        "a reportable selector must still be sorted ascending"
    );
    let expected = localization::message(keys::IR_MULTIPLE_RULES)
        .with_arg("target", "app")
        .with_arg("rules", format!("{rules:?}"));
    assert_eq!(
        message.to_string(),
        expected.to_string(),
        "a selector with nothing omitted must render the existing message unchanged"
    );
}

/// Select the singular plural form when exactly one name is omitted.
///
/// Nine names is the smallest selector that omits any, so it is the only
/// reachable case that selects the `[one]` variant. A plural-only message
/// would render "1 more names" and pass every larger-count test.
#[rstest::rstest]
fn one_omitted_name_selects_the_singular_variant(en_localizer: EnLocalizer) {
    let _localizer = en_localizer;
    let names: Vec<String> = (0..=MAX_REPORTED_RULE_SELECTORS)
        .rev()
        .map(|index| format!("name_{index:02}"))
        .collect();
    let error = resolve_rule(&StringOrList::List(names), &IrHashMap::default(), "app")
        .expect_err("a selector naming nine rules must be rejected");
    let IrGenError::MultipleRules { rules, message, .. } = error else {
        panic!("a multi-name selector must report MultipleRules, got {error:?}");
    };

    assert_eq!(
        rules.len(),
        MAX_REPORTED_RULE_SELECTORS,
        "the reported sample must stay at the documented cap"
    );
    let rendered = normalize_fluent_isolates(&message.to_string());
    assert!(
        rendered.contains("1 more name."),
        "one omitted name must render the singular form: {rendered}"
    );
}

proptest! {
    /// The selection is exactly the prefix a full sort would report.
    ///
    /// Generated names repeat over a small alphabet. Equal `String` values are
    /// indistinguishable in the output, so this oracle checks the retained
    /// values and their multiplicity rather than the identity order of equal
    /// names: it cannot observe whether two `"a"` entries swapped. The
    /// implementation's scan inserts after equal entries, so inspection shows
    /// their input order survives. What the property does prove is that no
    /// name a full sort ranks after the cap is ever retained.
    #[test]
    fn smallest_names_is_the_prefix_of_a_full_sort(
        names in prop::collection::vec("[a-c]{1,3}", 0..40),
    ) {
        let mut expected = names.clone();
        expected.sort();
        expected.truncate(MAX_REPORTED_RULE_SELECTORS);
        prop_assert_eq!(smallest_names(&names, MAX_REPORTED_RULE_SELECTORS), expected);
    }

    /// The selection never exceeds the cap or the supplied count.
    #[test]
    fn smallest_names_never_exceeds_its_limit(
        names in prop::collection::vec("[a-z]{0,8}", 0..64),
        limit in 0usize..12,
    ) {
        let selected = smallest_names(&names, limit);
        prop_assert!(selected.len() <= limit.min(names.len()));
        prop_assert!(
            selected
                .iter()
                .zip(selected.iter().skip(1))
                .all(|(left, right)| left <= right)
        );
    }
}
