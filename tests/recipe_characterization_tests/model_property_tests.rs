//! Properties about the model alone: `L-REFINE` and `L-NO-DEREFERENCE`.
//!
//! These constrain the specification task 26.2.2 will implement, not the
//! current implementation, and the `ExecPlan` says so. They are stated over the
//! model because that is the artefact they are about: a claim checked against
//! production would be a claim about today's lowering instead.
//!
//! Both run over the same generated domain as the other properties, so a
//! manifest shape the generator cannot produce is outside them by construction.

use proptest::prelude::*;

use crate::{
    generator,
    selection_model::{self, Body, IntendedOutcome, ModelManifest},
};

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    /// `L-REFINE`: the intended outcome differs from the observed one exactly
    /// when a selected delegating entry precedes the first failure.
    ///
    /// The two closed forms are computed independently — `observed_outcome`
    /// scans for the first failure, `intended_outcome` stops at a selected
    /// delegation — so agreement here is a correspondence between two
    /// statements, not a tautology.
    #[test]
    fn l_refine(generated in generator::manifest_strategy()) {
        let model = &generated.model;
        let observed = selection_model::observed_outcome(model);
        let intended = selection_model::intended_outcome(model);
        let differs = observed != intended;
        prop_assert_eq!(
            differs,
            delegation_precedes_failure(model),
            "manifest disagreed about when delegation pre-empts a failure:\n{}",
            generated.yaml
        );
        if differs {
            prop_assert!(
                matches!(intended, IntendedOutcome::DelegationUnsupported { .. }),
                "a difference should be a delegation rejection, found {intended:?}"
            );
        }
    }

    /// `L-NO-DEREFERENCE`: `intended` depends on a selected delegating rule only
    /// through its being a delegation, not on which names it lists.
    ///
    /// Each delegating body's list is replaced, in turn, by an empty, a
    /// singleton, and a longer list. The intended outcome must be identical
    /// every time, because the policy reports the selected rule and never
    /// inspects its delegates.
    #[test]
    fn l_no_dereference(generated in generator::manifest_strategy()) {
        let baseline = selection_model::intended_outcome(&generated.model);
        for replacement in [
            Vec::new(),
            vec!["only-one".to_owned()],
            vec!["first".to_owned(), "second".to_owned(), "third".to_owned()],
        ] {
            let variant = with_delegates_replaced(&generated.model, &replacement);
            prop_assert_eq!(
                selection_model::intended_outcome(&variant),
                baseline.clone(),
                "changing a delegate list changed the intended outcome:\n{}",
                generator::render(&variant)
            );
        }
    }
}

/// Whether a selected delegating entry precedes the first failure.
///
/// A delegation that no failure follows does not change the outcome: both
/// statements report it. The two differ only when the delegation comes before
/// a failure, so the predicate is "a failure exists, and a selected delegation
/// is reached first". An entry-level failure is found by the scan below; when
/// none exists the only remaining failure is a cycle, which the model reports
/// after every entry, so any selected delegation precedes it.
fn delegation_precedes_failure(model: &ModelManifest) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for (index, entry) in model.actions.iter().chain(&model.targets).enumerate() {
        if has_duplicate_output(entry, &seen) {
            return first_delegation_index(model).is_some_and(|delegation| delegation < index);
        }
        // A successful selection — delegating or not — is not a failure; only
        // a rejected selector is, and it pre-empts nothing that came before it.
        if let Some(selection) = model.select(&entry.choice)
            && !matches!(selection, selection_model::Selection::Selected { .. })
        {
            return first_delegation_index(model).is_some_and(|delegation| delegation < index);
        }
        seen.extend(entry.outputs.iter().map(String::as_str));
    }
    // No entry failed, so a cycle is the only possible failure, and it is
    // reported after every entry.
    first_delegation_index(model).is_some()
        && matches!(
            model.first_error(),
            Some(selection_model::ModelError::Cycle(_))
        )
}

/// The index of the first entry whose selector reaches a delegating rule.
fn first_delegation_index(model: &ModelManifest) -> Option<usize> {
    model
        .actions
        .iter()
        .chain(&model.targets)
        .position(|entry| {
            matches!(
                model.select(&entry.choice),
                Some(selection_model::Selection::Selected {
                    body: Body::Deleg(_),
                    ..
                })
            )
        })
}

/// Whether one entry repeats an output it already claimed, or an earlier one.
fn has_duplicate_output(entry: &selection_model::ModelEntry, seen: &[&str]) -> bool {
    entry.outputs.iter().enumerate().any(|(index, output)| {
        entry
            .outputs
            .iter()
            .take(index)
            .any(|other| selection_model::same_output(other, output))
            || seen
                .iter()
                .any(|other| selection_model::same_output(other, output))
    })
}

/// The model with every delegating body's list replaced by `replacement`.
fn with_delegates_replaced(model: &ModelManifest, replacement: &[String]) -> ModelManifest {
    let mut variant = model.clone();
    for rule in &mut variant.rules {
        if matches!(rule.body, Body::Deleg(_)) {
            rule.body = Body::Deleg(replacement.to_vec());
        }
    }
    variant
}
