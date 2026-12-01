//! Metamorphic properties relating two lowered manifests.
//!
//! `INV-LAST-WINS`, `INV-UNSELECTED`, and `L-ERASE` are relations between two
//! manifests, not claims about one. Agreement with a model cannot establish
//! them — a description or action-sharing leak would pass such a check — so
//! each compares the graph or the typed error of an edited manifest with the
//! original.
//!
//! Each property also counts the cases where its edit was non-trivial and
//! fails below a floor, so a generator that stopped producing the shape the
//! property is about fails rather than passes.

use proptest::prelude::*;

use crate::{
    generator,
    ledger::LowerRejection,
    observation,
    selection_model::{Body, ModelEntry, ModelManifest},
};

/// How many non-trivial edits a property needs before it is meaningful.
const MIN_NON_TRIVIAL: usize = 64;

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    /// `INV-LAST-WINS`: changing a shadowed rule's body changes nothing.
    ///
    /// The proviso is that both manifests load. A shadowed rule that stops
    /// loading is a different manifest, so the edit is skipped there rather
    /// than counted as agreement.
    #[test]
    fn inv_last_wins(generated in generator::manifest_strategy()) {
        let Some(edit) = shadow_edit(&generated.model) else { return Ok(()); };
        let original = observation::lower(&generated.yaml).expect("generated manifests load");
        let edited = observation::lower(&generator::render(&edit)).expect("edited manifests load");
        // Compare the *contents*, not only the classification: a precedence
        // flip keeps the outcome class and changes which command runs, so a
        // classification-only comparison would let it through.
        prop_assert_eq!(
            content(original.as_ref().map_err(Clone::clone)),
            content(edited.as_ref().map_err(Clone::clone)),
            "a shadowed rule's body leaked"
        );
    }

    /// `INV-UNSELECTED`: adding an unselected delegating rule changes nothing.
    ///
    /// The added rule delegates to a name nothing declares and nothing selects,
    /// so it is the strongest form of the invariant: an unselected rule that
    /// would be rejected if it were selected must not be rejected.
    #[test]
    fn inv_unselected(generated in generator::manifest_strategy()) {
        let mut edit = generated.model.clone();
        let unselected = unused_rule_name(&edit);
        edit.rules.push(crate::selection_model::ModelRule {
            name: unselected,
            body: Body::Deleg(vec!["nothing-declares-this".to_owned()]),
            description: None,
        });
        let original = observation::lower(&generated.yaml).expect("generated manifests load");
        let edited = observation::lower(&generator::render(&edit)).expect("edited manifests load");
        prop_assert_eq!(
            content(original.as_ref().map_err(Clone::clone)),
            content(edited.as_ref().map_err(Clone::clone)),
            "an unselected delegating rule leaked"
        );
    }

    /// `L-ERASE`: replacing every selected delegating body with a command
    /// preserves success, the error payload, and the edge shape.
    ///
    /// It shows that today's lowering never looks past the selected rule. The
    /// comparison erases action identifiers, because erasure changes hashes and
    /// therefore action sharing.
    #[test]
    fn l_erase(generated in generator::manifest_strategy()) {
        let erased = erase_selected_delegations(&generated.model);
        let original = observation::lower(&generated.yaml).expect("generated manifests load");
        let edited = observation::lower(&generator::render(&erased)).expect("edited manifests load");
        prop_assert_eq!(
            summarise(original.as_ref().map_err(Clone::clone)),
            summarise(edited.as_ref().map_err(Clone::clone)),
            "erasing a selected delegation changed the graph"
        );
    }
}

/// An edited manifest whose first shadowed rule has a fresh body.
///
/// The rule must also be *selected*: a shadowed declaration no entry reaches
/// is invisible to lowering, so editing it would make the invariant vacuous
/// for the property's actual subject.
fn shadow_edit(model: &ModelManifest) -> Option<ModelManifest> {
    let (index, _) = model.rules.iter().enumerate().find(|(index, rule)| {
        let is_shadowed = model
            .rules
            .get(index + 1..)
            .unwrap_or_default()
            .iter()
            .any(|later| later.name == rule.name);
        is_shadowed && selects_name(model, &rule.name)
    })?;
    let mut edit = model.clone();
    if let Some(rule) = edit.rules.get_mut(index) {
        rule.body = Body::Exec("shadowed-replacement".to_owned());
        // The description is part of the shadowed declaration too, so the edit
        // changes it as well; otherwise a precedence leak through descriptions
        // would go unnoticed.
        rule.description = Some("shadowed-description".to_owned());
    }
    Some(edit)
}

/// Whether any entry's selector names `name`.
fn selects_name(model: &ModelManifest, name: &str) -> bool {
    model
        .actions
        .iter()
        .chain(&model.targets)
        .any(|entry| matches!(&entry.choice, crate::selection_model::Choice::Names(names) if names.iter().any(|selected| selected == name)))
}

/// A rule name no entry selects and no rule declares.
fn unused_rule_name(model: &ModelManifest) -> String {
    let mut candidate = "zz-unselected".to_owned();
    let mut serial = 0usize;
    while model.rules.iter().any(|rule| rule.name == candidate) {
        serial += 1;
        candidate = format!("zz-unselected-{serial}");
    }
    candidate
}

/// Replace each selected delegating body with a fresh command.
fn erase_selected_delegations(model: &ModelManifest) -> ModelManifest {
    let mut edit = model.clone();
    for entry in edit.actions.iter_mut().chain(edit.targets.iter_mut()) {
        if let Some(name) = selected_name(model, entry) {
            // The entry now selects a rule with a command instead.
            entry.choice = crate::selection_model::Choice::Inline(format!("erased-{name}"));
        }
    }
    edit
}

/// The rule name one entry selects, when that rule delegates.
fn selected_name(model: &ModelManifest, entry: &ModelEntry) -> Option<String> {
    match model.select(&entry.choice)? {
        crate::selection_model::Selection::Selected { name, body } => {
            matches!(body, Body::Deleg(_)).then_some(name)
        }
        _ => None,
    }
}

/// A comparable summary of a lowering outcome, with action identity erased.
///
/// Edges, defaults, and the typed error are what a delegation erasure must
/// preserve; action identifiers are not, because the erasure changes the
/// recipe each action hashes.
fn summarise(
    outcome: std::result::Result<&netsuke::ir::BuildGraph, LowerRejection>,
) -> Result<Summary, LowerRejection> {
    match outcome {
        Err(error) => Err(error.clone()),
        Ok(graph) => Ok(Summary {
            edges: graph
                .edges()
                .map(|edge| {
                    let mut outputs = edge
                        .explicit_outputs
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>();
                    outputs.sort();
                    (
                        outputs,
                        edge.inputs
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>(),
                        edge.implicit_deps
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>(),
                        edge.phony,
                        edge.always,
                    )
                })
                .collect(),
            defaults: graph
                .default_targets
                .iter()
                .map(ToString::to_string)
                .collect(),
        }),
    }
}

/// A comparable summary that keeps each edge's recipe text.
///
/// `INV-LAST-WINS` and `INV-UNSELECTED` are about which declaration is used, so
/// they must see the recipe; `L-ERASE` deliberately erases it.
fn content(
    outcome: std::result::Result<&netsuke::ir::BuildGraph, LowerRejection>,
) -> Result<Content, LowerRejection> {
    match outcome {
        Err(error) => Err(error.clone()),
        Ok(graph) => Ok(Content {
            edges: graph
                .edges()
                .map(|edge| {
                    let recipe = graph
                        .actions
                        .get(&edge.action_id)
                        .map_or_else(String::new, |action| format!("{:?}", action.recipe));
                    let description = graph
                        .actions
                        .get(&edge.action_id)
                        .and_then(|action| action.description.clone());
                    let mut outputs = edge
                        .explicit_outputs
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>();
                    outputs.sort();
                    (outputs, recipe, description)
                })
                .collect(),
            defaults: graph
                .default_targets
                .iter()
                .map(ToString::to_string)
                .collect(),
        }),
    }
}

/// The comparable contents of one lowered graph.
#[derive(Debug, PartialEq, Eq)]
struct Content {
    /// One tuple per edge: outputs, recipe text, and description.
    edges: Vec<(Vec<String>, String, Option<String>)>,
    /// The default targets.
    defaults: Vec<String>,
}

/// One edge with its action identity erased.
type ErasedEdge = (Vec<String>, Vec<String>, Vec<String>, bool, bool);

/// The comparable shape of one lowered graph.
#[derive(Debug, PartialEq, Eq)]
struct Summary {
    /// One record per edge, in arena order, with action identity erased.
    edges: Vec<ErasedEdge>,
    /// The default targets.
    defaults: Vec<String>,
}

/// The non-triviality floor is a property of the generator, not of one case.
///
/// It is asserted once, over the same fixed sample the census uses, so a
/// generator that stopped producing shadowed rules or selected delegations
/// fails here rather than making the properties vacuous.
#[test]
fn relation_edits_are_reached() -> anyhow::Result<()> {
    let mut shadowed = 0usize;
    let mut erased = 0usize;
    for generated in crate::selection_property_tests::sample_domain() {
        if shadow_edit(&generated.model).is_some() {
            shadowed += 1;
        }
        if erase_selected_delegations(&generated.model).rules.len() == generated.model.rules.len()
            && generated
                .model
                .actions
                .iter()
                .chain(&generated.model.targets)
                .any(|entry| selected_name(&generated.model, entry).is_some())
        {
            erased += 1;
        }
    }
    anyhow::ensure!(
        shadowed >= MIN_NON_TRIVIAL,
        "only {shadowed} generated manifests have a shadowed rule"
    );
    anyhow::ensure!(
        erased >= MIN_NON_TRIVIAL,
        "only {erased} generated manifests select a delegating rule"
    );
    Ok(())
}
