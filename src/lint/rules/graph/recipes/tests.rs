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
    // The base visit, the command entry, the text fingerprint and the scan fit
    // exactly; the second action's base visit is refused.
    let base_visit = "base".len().saturating_add(1);
    let limit = base_visit
        .saturating_add(1)
        .saturating_add(command.len().saturating_mul(4));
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

/// Empty command-list entries are charged even though they scan nothing.
#[test]
fn empty_command_entries_are_charged() {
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
    let (manifest, graph) = lowered(&yaml);
    let outputs = super::super::file_outputs(&graph);
    let first = super::super::primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the fixture target should lower to an edge");
    // Four bytes of retained command cover the lookup and scan; the 65 visited
    // entries do not fit, so the lookup is refused before any scan.
    let limit = "true".len().saturating_mul(4);
    let mut scans = RecipeScans::with_limit(&outputs, limit);
    let referenced = scans.referenced(&graph, &manifest, first.action_id.as_str());
    assert!(
        referenced.is_empty(),
        "the refused lookup should return nothing, got {referenced:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the entry charge should exhaust the budget"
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
    // One command entry plus the two text passes.
    let lookup_cost = text.len().saturating_mul(2).saturating_add(1);
    // The command names both the app output and the seed path.
    let replay_cost = ["app", "build/seed.txt"]
        .iter()
        .fold(0usize, |total, path| {
            total.saturating_add(path.len()).saturating_add(1)
        });
    // One byte short of the replay charge: the lookup and scan fit, but the
    // replay does not have enough budget to copy both paths into findings.
    let limit = lookup_cost
        .saturating_add(scan_cost)
        .saturating_add(replay_cost)
        .saturating_sub(1);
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
    let mut control = RecipeScans::with_limit(&outputs, limit.saturating_add(1));
    let admitted = control.referenced(&graph, &manifest, app.action_id.as_str());
    assert_eq!(
        admitted,
        ["app", "build/seed.txt"].as_slice(),
        "one more byte should admit the scan and replay"
    );
    assert!(
        !control.is_incomplete(),
        "the control should not exhaust the budget"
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
    let mut scans = RecipeScans::with_limit(&outputs, usize::MAX);
    let referenced = scans.referenced(&graph, &manifest, app.action_id.as_str());
    assert_eq!(
        referenced,
        ["app", "build/main.o"].as_slice(),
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
