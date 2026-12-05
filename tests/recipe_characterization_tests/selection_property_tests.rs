//! `INV-ORDER` and agreement between lowering and the selection model.
//!
//! The obligations are the `ExecPlan`'s: `lowering_agrees_with_the_selection_model`
//! checks production against an independently written model over a generated
//! domain, and `generator_reaches_every_class` shows that domain reaches every
//! outcome class rather than only the uninteresting ones.
//!
//! The model is [`crate::selection_model`], which shares no import with
//! `netsuke::ir`. Agreement is therefore corroboration, not a tautology.

use proptest::prelude::*;
use proptest::strategy::ValueTree;

use crate::{
    generator,
    observation::{self, ProductionOutcome},
    selection_model::{self, IntendedOutcome, ModelError, ObservedOutcomeClass},
};

/// The fixed sample size both the census and the non-triviality floor use.
const SAMPLE_SIZE: usize = 1024;

proptest! {
    #![proptest_config(ProptestConfig { cases: 1024, ..ProptestConfig::default() })]

    /// Lowering produces the outcome the model says it does.
    ///
    /// A delegating selection is the one place the two intentionally differ in
    /// *classification*: lowering succeeds and leaves an unresolved reference,
    /// which the model reports as `DelegationUnsupported`. The property states
    /// that correspondence explicitly rather than hiding it.
    #[test]
    fn lowering_agrees_with_the_selection_model(generated in generator::manifest_strategy()) {
        let production = observation::production_outcome(&generated.yaml)
            .expect("generated manifests load");
        let model = selection_model::observed_outcome(&generated.model);
        let expected = match model {
            IntendedOutcome::Lowered | IntendedOutcome::DelegationUnsupported { .. } => {
                ProductionOutcome::Lowered
            }
            IntendedOutcome::Error(error) => ProductionOutcome::Error(error.to_lower_rejection()),
        };
        prop_assert_eq!(
            &production,
            &expected,
            "manifest disagreed with the model:\n{}",
            generated.yaml
        );
    }
}

/// Count the outcome classes a fixed-seed sample of the domain produces.
///
/// # Errors
///
/// Returns an error when any class is reached fewer than ten times, which would
/// make the agreement property vacuous for that class.
#[test]
fn generator_reaches_every_class() -> anyhow::Result<()> {
    let mut counts = std::collections::BTreeMap::<ObservedOutcomeClass, usize>::new();
    let mut failures = 0usize;
    let mut examples = Vec::new();
    for generated in sample_domain() {
        let class = observed_class(&generated.model);
        *counts.entry(class).or_default() += 1;
        if let Err(error) = observation::production_outcome(&generated.yaml) {
            failures += 1;
            if examples.len() < 3 {
                examples.push(format!("{error:?}\n---\n{}", generated.yaml));
            }
        }
    }
    anyhow::ensure!(
        failures == 0,
        "{failures} generated manifests did not load; first failures:\n{}",
        examples.join("\n=====\n")
    );
    for class in ObservedOutcomeClass::ALL {
        let seen = counts.get(&class).copied().unwrap_or(0);
        anyhow::ensure!(
            seen >= 10,
            "class {class:?} was reached {seen} times; counts were {counts:?}"
        );
    }
    Ok(())
}

/// A fixed-seed sample of the generated domain.
pub fn sample_domain() -> Vec<generator::Generated> {
    use proptest::test_runner::{Config, TestRng, TestRunner};
    let mut runner = TestRunner::new_with_rng(
        Config {
            cases: u32::try_from(SAMPLE_SIZE).unwrap_or(u32::MAX),
            ..Config::default()
        },
        TestRng::deterministic_rng(proptest::test_runner::RngAlgorithm::ChaCha),
    );
    let strategy = generator::manifest_strategy();
    let mut samples = Vec::new();
    for _ in 0..SAMPLE_SIZE {
        let tree = strategy
            .new_tree(&mut runner)
            .expect("the generator should not reject its own output");
        samples.push(tree.current());
    }
    samples
}

/// Classify one model's observed outcome for the coverage census.
fn observed_class(model: &selection_model::ModelManifest) -> ObservedOutcomeClass {
    match selection_model::observed_outcome(model) {
        IntendedOutcome::Lowered => ObservedOutcomeClass::Lowered,
        IntendedOutcome::DelegationUnsupported { .. } => ObservedOutcomeClass::Delegation,
        IntendedOutcome::Error(ModelError::DuplicateOutput(_)) => {
            ObservedOutcomeClass::DuplicateOutput
        }
        IntendedOutcome::Error(ModelError::Cycle(_)) => ObservedOutcomeClass::Cycle,
        IntendedOutcome::Error(ModelError::Selection(failure)) => {
            match failure.to_lower_rejection() {
                crate::ledger::LowerRejection::EmptyRule { .. } => ObservedOutcomeClass::EmptyRule,
                crate::ledger::LowerRejection::MultipleRules { .. } => {
                    ObservedOutcomeClass::MultipleRules
                }
                crate::ledger::LowerRejection::RuleNotFound { .. } => {
                    ObservedOutcomeClass::RuleNotFound
                }
                _ => ObservedOutcomeClass::Lowered,
            }
        }
    }
}
