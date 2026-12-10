//! Property tests for the delegation walk, rule index, and analysis cache.
//!
//! Random manifests are generated over a small rule-name space, so cycles,
//! duplicate declarations, multi-hop delegations, dangling-free references,
//! and actions sharing recipe text occur naturally. A recursive reference walk
//! over the same recipes is the oracle: the production walk must collect the
//! same texts and the cache must return what a fresh analysis of the same
//! action returns. The oracle resolves duplicated names with `find`, the
//! first-declaration semantics the rule has always had, rather than reusing
//! the hash index under test.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use proptest::prelude::*;

use crate::ast::{Recipe, StringOrList};
use crate::lint::rules::shellscan::Needles;

use super::super::tests::lowered;
use super::super::{file_outputs, primary_edge};
use super::RecipeScans;
use super::tests::look_up;

/// One generated rule body.
#[derive(Debug, Clone)]
enum Body {
    /// A plain command, possibly naming a generated output.
    Command(String),
    /// Delegation to the given rule-name indices.
    Delegate(Vec<usize>),
}

/// One generated target.
#[derive(Debug, Clone)]
struct Target {
    /// The target's output name, unique within the manifest.
    output: String,
    /// The rule-name index the target delegates to, or `None` for a command.
    rule: Option<usize>,
    /// The command text used when `rule` is `None`.
    command: String,
}

/// A generated manifest: rule declarations, name count, and targets.
#[derive(Debug, Clone)]
struct Spec {
    /// How many distinct rule names the declarations cycle through.
    names: usize,
    /// The rule declarations, in document order.
    rules: Vec<Body>,
    /// The targets, whose outputs are `out{index}.txt`.
    targets: Vec<Target>,
}

/// Generate a random rule body over `names` rule names.
///
/// Most commands name generated outputs, so delegation-driven differences in
/// the collected texts show up as differences in the referenced set instead of
/// being masked by commands that match nothing.
fn body_strategy(names: usize) -> impl Strategy<Value = Body> {
    prop_oneof![
        3 => (0usize..5, 0usize..5)
            .prop_map(|(from, to)| Body::Command(format!("cp out{from}.txt out{to}.txt"))),
        1 => "[a-z0-9 .]{0,16}".prop_map(|tail| Body::Command(format!("echo {tail}"))),
        2 => prop::collection::vec(0usize..names, 1..=3).prop_map(Body::Delegate),
    ]
}

/// Build one target whose output name is `out{index}.txt`.
///
/// A `selector` equal to `names` gives the target a direct command; any
/// smaller value delegates to that rule-name index.
fn target(names: usize, index: usize, selector: usize) -> Target {
    let output = format!("out{index}.txt");
    let command = format!("cp {output} copy{index}");
    Target {
        output,
        rule: (selector != names).then_some(selector),
        command,
    }
}

/// Generate a whole manifest specification.
fn spec_strategy() -> impl Strategy<Value = Spec> {
    (1usize..=4).prop_flat_map(|names| {
        (
            prop::collection::vec(body_strategy(names), names..=(names + 3)),
            prop::collection::vec(0usize..=names, 1..=5).prop_map(move |selectors| {
                selectors
                    .into_iter()
                    .enumerate()
                    .map(|(index, selector)| target(names, index, selector))
                    .collect::<Vec<_>>()
            }),
        )
            .prop_map(move |(rules, targets)| Spec {
                names,
                rules,
                targets,
            })
    })
}

/// Render a specification as a Netsukefile.
fn manifest_yaml(spec: &Spec) -> String {
    let mut yaml = rules_yaml(spec);
    yaml.push_str(&targets_yaml(spec));
    yaml
}

/// Render the `rules:` block of a specification.
fn rules_yaml(spec: &Spec) -> String {
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\nrules:\n");
    for (index, body) in spec.rules.iter().enumerate() {
        // Names cycle through the declared range, so every name exists and
        // declarations beyond the first repeat one. `checked_rem` states the
        // divisor is non-zero; the project bans the bare `%` operator.
        let name_index = index.checked_rem(spec.names).unwrap_or_default();
        let name = format!("r{name_index}");
        writeln!(yaml, "  - name: {name}").expect("writing to a String should succeed");
        push_rule_body(&mut yaml, body);
    }
    yaml
}

/// Append one rule body to the `rules:` block.
fn push_rule_body(yaml: &mut String, body: &Body) {
    match body {
        Body::Command(text) => {
            writeln!(yaml, "    command: \"{text}\"").expect("writing to a String should succeed");
        }
        Body::Delegate(indices) => {
            let names: Vec<String> = indices.iter().map(|target| format!("r{target}")).collect();
            writeln!(yaml, "    rule: [{}]", names.join(", "))
                .expect("writing to a String should succeed");
        }
    }
}

/// Render the `targets:` block of a specification.
fn targets_yaml(spec: &Spec) -> String {
    let mut yaml = String::from("targets:\n");
    for target in &spec.targets {
        writeln!(yaml, "  - name: {}", target.output).expect("writing to a String should succeed");
        push_target_body(&mut yaml, target);
    }
    yaml
}

/// Append one target body to the `targets:` block.
fn push_target_body(yaml: &mut String, target: &Target) {
    match target.rule {
        Some(rule) => {
            writeln!(yaml, "    rule: r{rule}").expect("writing to a String should succeed");
        }
        None => writeln!(yaml, "    command: \"{}\"", target.command)
            .expect("writing to a String should succeed"),
    }
}

/// Append the entries of a scalar-or-list value to `texts`.
fn push_entries<'manifest>(value: &'manifest StringOrList, texts: &mut Vec<&'manifest str>) {
    match value {
        StringOrList::Empty => {}
        StringOrList::String(text) => texts.push(text.as_str()),
        StringOrList::List(items) => texts.extend(items.iter().map(String::as_str)),
    }
}

/// Borrow the names a delegating value lists.
fn delegation_names(value: &StringOrList) -> Vec<&str> {
    match value {
        StringOrList::Empty => Vec::new(),
        StringOrList::String(name) => vec![name.as_str()],
        StringOrList::List(items) => items.iter().map(String::as_str).collect(),
    }
}

/// Collect one recipe's shell texts with first-declaration name resolution.
///
/// This is deliberately the simple recursive form: the production walk is
/// iterative and hash-indexed, so agreement between the two is evidence that
/// neither the index nor the explicit stack changed the answer.
fn reference_texts<'manifest>(
    manifest: &'manifest crate::ast::NetsukeManifest,
    recipe: &'manifest Recipe,
    visited: &mut BTreeSet<&'manifest str>,
    texts: &mut Vec<&'manifest str>,
) {
    match recipe {
        Recipe::Command { command, .. } => push_entries(command, texts),
        Recipe::Script { script } => texts.push(script.as_str()),
        Recipe::Rule { rule } => {
            for name in delegation_names(rule) {
                let Some(referenced) = manifest
                    .rules
                    .iter()
                    .find(|candidate| candidate.name == name)
                else {
                    continue;
                };
                if visited.insert(referenced.name.as_str()) {
                    reference_texts(manifest, &referenced.recipe, visited, texts);
                }
            }
        }
    }
}

/// Predict the outputs an action's recipe names, using a reference walk.
fn expected_references<'graph>(
    manifest: &'graph crate::ast::NetsukeManifest,
    outputs: &[&'graph str],
    recipe: &'graph Recipe,
) -> Vec<&'graph str> {
    let mut texts = Vec::new();
    reference_texts(manifest, recipe, &mut BTreeSet::new(), &mut texts);
    let needles = Needles::new(outputs.iter().copied());
    let mut found = BTreeSet::new();
    for text in texts {
        needles.find(text, &mut found);
    }
    found.into_iter().collect()
}

proptest::proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The walk, its cache, and a fresh analysis all agree with the reference.
    ///
    /// Each generated action is analysed through one shared cache and through
    /// a cache of its own, and is replayed twice through the shared one. The
    /// three answers must equal the recursive reference and each other, so a
    /// cache key collision or an order-dependent replay would fail.
    #[test]
    fn recipe_scans_agree_with_a_reference_walk(spec in spec_strategy()) {
        let yaml = manifest_yaml(&spec);
        let (manifest, graph) = lowered(&yaml);
        let outputs = file_outputs(&graph);
        let mut shared = RecipeScans::new(&graph, &manifest, &outputs, usize::MAX);
        for target in &spec.targets {
            let edge = primary_edge(&graph, Some(&target.output))
                .expect("every generated target should lower to an edge");
            let action = graph
                .actions
                .get(&edge.action_id)
                .expect("every generated target should own an action");
            let expected = expected_references(&manifest, &outputs, &action.recipe);
            let first = look_up(&mut shared, edge.action_id.as_str())
                .expect("the unlimited budget should admit the scan and replay")
                .to_vec();
            prop_assert_eq!(
                &first,
                &expected,
                "shared analysis of {:?} disagreed with the reference",
                target.output
            );
            let replay = look_up(&mut shared, edge.action_id.as_str())
                .expect("the replay should be admitted")
                .to_vec();
            prop_assert_eq!(
                &replay,
                &expected,
                "replaying {:?} through the shared cache disagreed",
                target.output
            );
            let mut solo = RecipeScans::new(&graph, &manifest, &outputs, usize::MAX);
            let fresh = look_up(&mut solo, edge.action_id.as_str())
                .expect("a fresh analysis should be admitted")
                .to_vec();
            prop_assert_eq!(
                &fresh,
                &expected,
                "a fresh analysis of {:?} disagreed",
                target.output
            );
        }
        prop_assert!(
            !shared.is_incomplete(),
            "the unlimited budget should admit every generated walk"
        );
    }
}
