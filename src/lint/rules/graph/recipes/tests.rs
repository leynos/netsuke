//! Tests for the recipe-scan budget and cache.

use super::super::tests::lowered;
use super::{Budget, RecipeScans};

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
    let mut scans = RecipeScans::with_limit(&[], 4);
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
    // Two lookups and one scan fit exactly; the second lookup is refused.
    let limit = command.len().saturating_mul(4);
    let mut scans = RecipeScans::with_limit(&outputs, limit);
    let referenced = scans.referenced(&graph, &manifest, first.action_id.as_str());
    assert!(
        referenced.is_empty(),
        "the fixture recipe names no output, got {referenced:?}"
    );
    assert_eq!(scans.scan_count(), 1, "the first action should be scanned");
    assert!(
        !scans.is_incomplete(),
        "the first lookup and scan should fit"
    );
    let refused = scans.referenced(&graph, &manifest, second.action_id.as_str());
    assert!(
        refused.is_empty(),
        "the refused lookup should return nothing, got {refused:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the second lookup should exhaust the budget"
    );
    assert_eq!(scans.scan_count(), 1, "the refused lookup should not scan");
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
    let mut scans = RecipeScans::with_limit(&outputs, usize::MAX);
    for target in &manifest.targets {
        let edge = super::super::primary_edge(&graph, target.name.to_string_vec().first())
            .expect("fixture target should lower to an edge");
        scans.referenced(&graph, &manifest, edge.action_id.as_str());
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
    let mut scans = RecipeScans::with_limit(&outputs, usize::MAX);
    for target in &manifest.targets {
        let edge = super::super::primary_edge(&graph, target.name.to_string_vec().first())
            .expect("fixture target should lower to an edge");
        scans.referenced(&graph, &manifest, edge.action_id.as_str());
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

/// Replay is charged by the bytes of the paths copied into findings.
#[test]
fn undeclared_target_input_charges_replay_by_path_bytes() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/seed.txt\n",
        "    command: \"touch {{ outs }}\"\n",
        "  - name: app\n",
        "    command: \"cat build/seed.txt > {{ outs }}\"\n",
    );
    let (manifest, graph) = lowered(yaml);
    let outputs = super::super::file_outputs(&graph);
    let app = graph
        .target_for_output(camino::Utf8Path::new("app"))
        .map(|(_, edge)| edge)
        .expect("the app target should lower to an edge");
    let action = graph
        .actions
        .get(&app.action_id)
        .expect("the app action should exist");
    let text = match &action.recipe {
        crate::ast::Recipe::Command { command, .. } => command
            .as_single()
            .expect("the fixture action should name one command"),
        _ => panic!("the fixture app action should hold a command"),
    };
    let scan_cost = crate::lint::rules::shellscan::Needles::new(outputs.iter().copied()).cost(text);
    // One byte short of the replay charge, so the scan fits but the replay does
    // not have enough budget to copy the path into a finding.
    let limit = scan_cost.saturating_add("build/seed.txt".len());
    let mut scans = RecipeScans::with_limit(&outputs, limit);
    let referenced = scans.referenced(&graph, &manifest, app.action_id.as_str());
    assert!(
        referenced.is_empty(),
        "an over-budget replay should return nothing, got {referenced:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the replay refusal should be recorded"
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
        .saturating_add("build/main.o".len())
        .saturating_add(1);
    let mut scans = RecipeScans::with_limit(&outputs, limit);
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
}
