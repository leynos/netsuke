//! Tests for the recipe-scan budget and cache.

use super::super::tests::lowered;
use super::{Budget, RecipeScans};

/// Resolve, replay, and borrow one action's referenced paths.
///
/// `None` means the budget refused the scan or replay, which is distinct from
/// `Some(&[])`, an analysis that matched no graph output.
pub(super) fn look_up<'scans, 'graph>(
    scans: &'scans mut RecipeScans<'graph>,
    action_id: &'graph str,
) -> Option<&'scans [&'graph str]> {
    let index = scans.scan_action(action_id)?;
    if !scans.replay(index) {
        return None;
    }
    scans.referenced(index)
}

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

/// Diagnostic bytes consume the same budget as scans and replay.
#[test]
fn output_charges_consume_the_budget() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: out\n",
        "    command: \"true\"\n",
    );
    let (manifest, graph) = lowered(yaml);
    let mut scans = RecipeScans::new(&graph, &manifest, &[], 4);
    assert!(
        scans.charge_output(4),
        "an output charge equal to the limit should fit"
    );
    assert!(
        !scans.charge_output(1),
        "an output charge over the remaining budget should be refused"
    );
    assert!(
        scans.is_incomplete(),
        "the output refusal should be recorded"
    );
}

/// Repeated lookups of one long recipe are charged before they run.
#[test]
fn repeated_recipe_lookups_consume_the_budget() {
    let command = format!("true {}", "x".repeat(64));
    let yaml = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "rules:\n",
            "  - name: base\n",
            "    command: \"{}\"\n",
            "  - name: first\n",
            "    description: First\n",
            "    rule: base\n",
            "  - name: second\n",
            "    description: Second\n",
            "    rule: base\n",
            "targets:\n",
            "  - name: one.txt\n",
            "    rule: first\n",
            "  - name: two.txt\n",
            "    rule: second\n",
        ),
        command
    );
    let (manifest, graph) = lowered(&yaml);
    let outputs = super::super::file_outputs(&graph);
    let first = super::super::primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the first target should lower to an edge");
    let second = super::super::primary_edge(&graph, Some(&"two.txt".to_owned()))
        .expect("the second target should lower to an edge");
    // The base visit, the command entry, the text fingerprint and the scan fit
    // exactly; the second action's base visit is refused.
    let base_visit = "base".len().saturating_add(1);
    let limit = base_visit
        .saturating_add(1)
        .saturating_add(command.len().saturating_mul(4));
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, limit);
    let referenced = look_up(&mut scans, first.action_id.as_str());
    assert_eq!(
        referenced.map(<[&str]>::len),
        Some(0),
        "the fixture recipe names no output, got {referenced:?}"
    );
    assert_eq!(scans.scan_count(), 1, "the first action should be scanned");
    assert!(
        !scans.is_incomplete(),
        "the first lookup and scan should fit"
    );
    let refused = look_up(&mut scans, second.action_id.as_str());
    assert!(
        refused.is_none(),
        "the refused lookup should return nothing, got {refused:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the second lookup should exhaust the budget"
    );
    assert_eq!(scans.scan_count(), 1, "the refused lookup should not scan");
}

/// Empty command-list entries are charged even though they scan nothing.
///
/// A control fixture without the empty entries is admitted at the exact limit
/// its visit, command entry, fingerprint, and scan need. Reusing that limit for
/// the fixture with 64 empty entries makes the refusal isolate their cost
/// rather than the cost of the retained command.
#[test]
fn empty_command_entries_are_charged() {
    let control_yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: base\n",
        "    command: \"true\"\n",
        "  - name: first\n",
        "    description: First\n",
        "    rule: base\n",
        "targets:\n",
        "  - name: one.txt\n",
        "    rule: first\n",
    );
    let mut yaml =
        String::from("netsuke_version: \"1.0.0\"\nrules:\n  - name: base\n    command:\n");
    for _ in 0..64 {
        yaml.push_str("      - \"\"\n");
    }
    yaml.push_str(concat!(
        "      - \"true\"\n",
        "  - name: first\n",
        "    description: First\n",
        "    rule: base\n",
        "targets:\n",
        "  - name: one.txt\n",
        "    rule: first\n",
    ));
    let (control_manifest, control_graph) = lowered(control_yaml);
    let control_outputs = super::super::file_outputs(&control_graph);
    let control = super::super::primary_edge(&control_graph, Some(&"one.txt".to_owned()))
        .expect("the control target should lower to an edge");
    let scan_cost =
        crate::lint::rules::shellscan::Needles::new(control_outputs.iter().copied()).cost("true");
    // The visit of `base`, the retained command entry, the text fingerprint,
    // and the scan, exactly.
    let limit = "base"
        .len()
        .saturating_add(1)
        .saturating_add(1)
        .saturating_add("true".len().saturating_mul(2))
        .saturating_add(scan_cost);
    let mut admitted = RecipeScans::new(&control_graph, &control_manifest, &control_outputs, limit);
    let referenced = look_up(&mut admitted, control.action_id.as_str());
    assert_eq!(
        referenced.map(<[&str]>::len),
        Some(0),
        "the control should be admitted at its exact limit, got {referenced:?}"
    );
    assert!(!admitted.is_incomplete(), "the control should fit exactly");
    let (manifest, graph) = lowered(&yaml);
    let outputs = super::super::file_outputs(&graph);
    let first = super::super::primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the fixture target should lower to an edge");
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, limit);
    let refused = look_up(&mut scans, first.action_id.as_str());
    assert!(
        refused.is_none(),
        "the refused lookup should return nothing, got {refused:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the empty-entry charges should exhaust the budget"
    );
    assert_eq!(scans.scan_count(), 0, "the refused lookup should not scan");
}

/// The reported amplification trigger: three targets share one action, so the
/// recipe must be scanned once rather than once per target-and-output pair.
#[test]
fn undeclared_target_input_analyses_a_shared_action_once() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: package\n",
        "    command: \"python tools/package.py --input build/seed.txt --format tar --verbose\"\n",
        "targets:\n",
        "  - name: build/seed.txt\n",
        "    command: \"touch {{ outs }}\"\n",
        "  - name: dist/one.tar\n",
        "    rule: package\n",
        "  - name: dist/two.tar\n",
        "    rule: package\n",
        "  - name: dist/three.tar\n",
        "    rule: package\n",
    );
    let (manifest, graph) = lowered(yaml);
    let outputs = super::super::file_outputs(&graph);
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, usize::MAX);
    for target in &manifest.targets {
        let edge = super::super::primary_edge(&graph, target.name.to_string_vec().first())
            .expect("fixture target should lower to an edge");
        look_up(&mut scans, edge.action_id.as_str());
    }
    assert_eq!(
        scans.scan_count(),
        2,
        "the producer and the one shared action should each be scanned once"
    );
    assert_eq!(
        scans.analysed_actions(),
        2,
        "three targets sharing an action should add one cache entry"
    );
    assert!(!scans.is_incomplete(), "the budget should not be exhausted");
}

/// Two actions with the same resolved recipe text are scanned once.
#[test]
fn undeclared_target_input_reuses_identical_recipe_text_across_actions() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: first\n",
        "    description: First package recipe\n",
        "    command: \"python tools/package.py --input build/seed.txt\"\n",
        "  - name: second\n",
        "    description: Second package recipe\n",
        "    command: \"python tools/package.py --input build/seed.txt\"\n",
        "targets:\n",
        "  - name: build/seed.txt\n",
        "    command: \"touch {{ outs }}\"\n",
        "  - name: dist/one.tar\n",
        "    rule: first\n",
        "  - name: dist/two.tar\n",
        "    rule: second\n",
    );
    let (manifest, graph) = lowered(yaml);
    let outputs = super::super::file_outputs(&graph);
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, usize::MAX);
    for target in &manifest.targets {
        let edge = super::super::primary_edge(&graph, target.name.to_string_vec().first())
            .expect("fixture target should lower to an edge");
        look_up(&mut scans, edge.action_id.as_str());
    }
    assert_eq!(
        scans.scan_count(),
        2,
        "the producer and the shared recipe text should each be scanned once"
    );
    assert_eq!(
        scans.analysed_actions(),
        3,
        "all three distinct actions should resolve to a cached analysis"
    );
}

/// A rule name declared twice resolves through its first declaration.
///
/// The linear `find` this rule used before the index was introduced returned
/// the first match, and `tests/recipe_characterization_tests/lint_consumers.rs`
/// pins that observable behaviour. Building the index with `collect()` would
/// silently switch the rule to the last declaration, so this test guards the
/// precedence the index must preserve.
#[test]
fn duplicated_rule_names_keep_their_first_declaration() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: link-objects\n",
        "    command: \"cc build/main.o -o app\"\n",
        "  - name: link-objects\n",
        "    command: \"echo plain\"\n",
        "  - name: link\n",
        "    rule: link-objects\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    rule: link\n",
    );
    let (manifest, graph) = lowered(yaml);
    let outputs = super::super::file_outputs(&graph);
    let app = super::super::primary_edge(&graph, Some(&"app".to_owned()))
        .expect("the app target should lower to an edge");
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, usize::MAX);
    let referenced = look_up(&mut scans, app.action_id.as_str());
    assert_eq!(
        referenced,
        Some(["app", "build/main.o"].as_slice()),
        "the first declaration's text names both graph outputs"
    );
}

/// Once the budget refuses a recipe, later targets are not visited.
#[test]
fn undeclared_target_input_stops_after_a_budget_refusal() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    command: \"cc build/main.o -o {{ outs }}\"\n",
        "  - name: report.txt\n",
        "    command: \"cat build/main.o > {{ outs }}\"\n",
    );
    let (manifest, graph) = lowered(yaml);
    let document = crate::lint::document::Document::parse(yaml.to_owned())
        .expect("fixture source should index");
    let outputs = super::super::file_outputs(&graph);
    let first = super::super::primary_edge(&graph, Some(&"build/main.o".to_owned()))
        .expect("the first target should lower to an edge");
    let action = graph
        .actions
        .get(&first.action_id)
        .expect("the first action should exist");
    let text = match &action.recipe {
        crate::ast::Recipe::Command { command, .. } => command
            .as_single()
            .expect("the fixture action should name one command"),
        _ => panic!("the fixture action should hold a command"),
    };
    // Admit the first action's lookup, scan, and replay only; the next lookup
    // is refused.
    let limit = text
        .len()
        .saturating_mul(4)
        .saturating_add(1)
        .saturating_add("build/main.o".len())
        .saturating_add(1);
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, limit);
    let rule = super::super::UndeclaredTargetInput;
    let mut findings = Vec::new();
    let mut sink = crate::lint::rule::FindingSink::new(
        crate::lint::rule::GraphRule::meta(&rule),
        crate::lint::severity::Severity::Warning,
        &mut findings,
    );
    let context = crate::lint::rule::GraphContext {
        graph: &graph,
        manifest: &manifest,
        document: &document,
    };
    super::super::check_targets(&mut scans, &context, &mut sink);
    assert_eq!(
        scans.scan_count(),
        1,
        "only the first recipe should be scanned before the loop stops"
    );
    assert!(scans.is_incomplete(), "the refusal should be recorded");
    // A third entry means the loop kept visiting targets after the refusal.
    assert_eq!(
        scans.analysed_actions(),
        2,
        "target visits should stop once the budget is exhausted"
    );
}
