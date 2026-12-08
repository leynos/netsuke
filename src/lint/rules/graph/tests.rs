//! Tests for the graph rules.

use rstest::rstest;

#[test]
fn undeclared_target_input_reports_an_undeclared_producer() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    command: \"cc build/main.o -o {{ outs }}\"\n",
    );
    crate::assert_lint_fires!(yaml, "undeclared-target-input", 1);
}

/// A declared edge, a transitively reachable one, and a path that only appears
/// as a substring are all correct.
#[rstest]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: build/main.o\n",
    "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
    "  - name: app\n",
    "    sources: build/main.o\n",
    "    command: \"cc {{ ins }} -o {{ outs }}\"\n",
))]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: build\n",
    "    command: \"mkdir -p {{ outs }}\"\n",
    "  - name: build/main.o\n",
    "    order_only_deps: build\n",
    "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
    "  - name: app\n",
    "    sources: build/main.o\n",
    "    command: \"cc {{ ins }} -o build/app && mv build/app {{ outs }}\"\n",
))]
fn undeclared_target_input_accepts_declared_and_reachable_paths(#[case] yaml: &str) {
    crate::assert_lint_silent!(yaml, "undeclared-target-input");
}

/// A phony target names no file, so a recipe cannot consume it as an input.
///
/// Without this the rule matched every graph output, and an action called
/// `install` or `test` made any recipe running `install -m` or `test -f` look
/// like it had consumed one.
#[test]
fn undeclared_target_input_ignores_phony_outputs() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "actions:\n",
        "  - name: install\n",
        "    description: Install the built artefact\n",
        "    command: \"cp app /usr/bin\"\n",
        "targets:\n",
        "  - name: staged\n",
        "    command: \"install -m 0755 app {{ outs }}\"\n",
    );
    crate::assert_lint_silent!(yaml, "undeclared-target-input");
}

/// A name too short to be a distinctive path is not searched for either.
#[test]
fn undeclared_target_input_ignores_very_short_output_names() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: ab\n",
        "    command: \"touch {{ outs }}\"\n",
        "  - name: report.txt\n",
        "    command: \"summarize --mode ab > {{ outs }}\"\n",
    );
    crate::assert_lint_silent!(yaml, "undeclared-target-input");
}

#[test]
fn undeclared_target_input_is_suppressed_by_a_directive() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  # netsuke-lint: allow undeclared-target-input -- the linker resolves it lazily\n",
        "  - name: app\n",
        "    command: \"cc build/main.o -o {{ outs }}\"\n",
    );
    crate::assert_lint_silent!(yaml, "undeclared-target-input");
}

/// A manifest with one target reachable from the defaults and one not.
const UNREACHABLE: &str = concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: app\n",
    "    command: \"build > {{ outs }}\"\n",
    "  - name: scratch.txt\n",
    "    command: \"echo scratch > {{ outs }}\"\n",
    "defaults:\n",
    "  - app\n",
);

/// Building a target by name without declaring it a default is supported, so
/// the rule must stay silent until a project selects it.
#[test]
fn unreachable_target_is_off_by_default() {
    let reported: Vec<&str> = crate::lint_fixture!(UNREACHABLE)
        .findings
        .iter()
        .map(|finding| finding.meta.name)
        .collect();
    assert!(
        !reported.contains(&"unreachable-target"),
        "an opt-in rule should not run by default, got {reported:?}"
    );
}

#[test]
fn unreachable_target_reports_when_selected() {
    assert_eq!(crate::lint_count!(UNREACHABLE, "unreachable-target"), 1);
}

/// A manifest without defaults has no entry point to measure against, so every
/// target is an entry point and nothing is unreachable.
#[test]
fn unreachable_target_accepts_a_manifest_without_defaults() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: app\n",
        "    command: \"build > {{ outs }}\"\n",
        "  - name: scratch.txt\n",
        "    command: \"echo scratch > {{ outs }}\"\n",
    );
    crate::assert_lint_silent!(yaml, "unreachable-target");
}

#[test]
fn unreachable_target_is_suppressed_by_a_directive() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: app\n",
        "    command: \"build > {{ outs }}\"\n",
        "  # netsuke-lint: allow unreachable-target -- built by hand during releases\n",
        "  - name: scratch.txt\n",
        "    command: \"echo scratch > {{ outs }}\"\n",
        "defaults:\n",
        "  - app\n",
    );
    crate::assert_lint_silent!(yaml, "unreachable-target");
}

/// A rule that delegates to another rule reaches the graph as a rule name, so
/// the recipe text the rule scans is the delegated rule's command.
#[test]
fn undeclared_target_input_follows_delegated_rules() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: link-objects\n",
        "    command: \"cc build/main.o -o $out\"\n",
        "  - name: link\n",
        "    rule: link-objects\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    rule: link\n",
    );
    crate::assert_lint_fires!(yaml, "undeclared-target-input", 1);
}

/// A delegation cycle yields no command text; the walk must still terminate.
#[test]
fn undeclared_target_input_survives_a_delegation_cycle() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: first\n",
        "    rule: second\n",
        "  - name: second\n",
        "    rule: first\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    rule: first\n",
    );
    crate::assert_lint_silent!(yaml, "undeclared-target-input");
}

/// Many targets sharing one long recipe are the reported amplification
/// trigger: every target must still report the path its recipe names.
#[test]
fn undeclared_target_input_reports_every_target_sharing_a_recipe() {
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
        "  - name: dist/four.tar\n",
        "    rule: package\n",
        "  - name: dist/five.tar\n",
        "    rule: package\n",
        "  - name: dist/six.tar\n",
        "    rule: package\n",
        "  - name: dist/seven.tar\n",
        "    rule: package\n",
        "  - name: dist/eight.tar\n",
        "    rule: package\n",
    );
    crate::assert_lint_fires!(yaml, "undeclared-target-input", 8);
}

/// Reusing one mask must not start matching text inside a shell quote.
#[test]
fn undeclared_target_input_ignores_a_path_inside_a_shell_quote() -> anyhow::Result<()> {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    command: \"echo 'build/main.o' > {{ outs }}\"\n",
    );
    let findings = crate::lint::test_support::Fixture::for_shell(
        yaml,
        crate::recipe_shell::RecipeShell::Posix,
    )
    .only("undeclared-target-input")?;
    anyhow::ensure!(
        findings.is_empty(),
        "quoted text is not a read, got {findings:?}"
    );
    Ok(())
}

/// An exhausted budget must be reported rather than silently under-reporting.
#[test]
fn undeclared_target_input_reports_an_exhausted_scan_budget() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    command: \"cc build/main.o -o {{ outs }}\"\n",
    );
    let findings = findings_with_limit(yaml, 0);
    let messages: Vec<String> = findings
        .iter()
        .map(crate::lint::Finding::display_message)
        .collect();
    assert_eq!(
        messages.len(),
        1,
        "an exhausted budget should report exactly once, got {messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|message| message.contains("scan budget")),
        "the report should name the budget, got {messages:?}"
    );
    let span = findings.first().and_then(crate::lint::Finding::span);
    assert_eq!(
        span.map(|found| found.start),
        Some(0),
        "the incomplete notice should be anchored at the document start"
    );
    assert!(
        findings
            .first()
            .is_some_and(crate::lint::Finding::is_global),
        "the incomplete notice should be manifest-wide"
    );
}

/// Lower `yaml` into the artefacts the graph rule reads.
pub(super) fn lowered(yaml: &str) -> (crate::ast::NetsukeManifest, crate::ir::BuildGraph) {
    let manifest = crate::manifest::from_str(yaml).expect("fixture manifest should parse");
    let graph = crate::ir::BuildGraph::from_manifest_for_shell(
        &manifest,
        crate::recipe_shell::RecipeShell::Posix,
    )
    .expect("fixture manifest should lower");
    (manifest, graph)
}

/// Run the rule over `yaml` with an explicit cumulative scanning budget.
fn findings_with_limit(yaml: &str, limit: usize) -> Vec<crate::lint::Finding> {
    use crate::lint::document::Document;
    use crate::lint::rule::{FindingSink, GraphContext, GraphRule};
    use crate::lint::severity::Severity;

    let (manifest, graph) = lowered(yaml);
    let document = Document::parse(yaml.to_owned()).expect("fixture source should index");
    let rule = super::UndeclaredTargetInput;
    let mut findings = Vec::new();
    let mut sink = FindingSink::new(GraphRule::meta(&rule), Severity::Warning, &mut findings);
    let context = GraphContext {
        graph: &graph,
        manifest: &manifest,
        document: &document,
    };
    super::check_with_limit(limit, &context, &mut sink);
    findings
}
/// A long delegation chain is charged per visited rule.
#[test]
fn delegated_rule_visits_are_charged() {
    use std::fmt::Write as _;

    let depth: usize = 8;
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\nrules:\n");
    for index in 0..depth {
        writeln!(yaml, "  - name: base-{index}").expect("writing to a String should succeed");
        if index == 0 {
            yaml.push_str("    command: \"true\"\n");
        } else {
            writeln!(yaml, "    rule: base-{}", index - 1)
                .expect("writing to a String should succeed");
        }
    }
    yaml.push_str(concat!(
        "  - name: first\n",
        "    description: First\n",
        "    rule: base-7\n",
        "  - name: second\n",
        "    description: Second\n",
        "    rule: base-7\n",
        "targets:\n",
        "  - name: one.txt\n",
        "    rule: first\n",
        "  - name: two.txt\n",
        "    rule: second\n",
    ));
    let (manifest, graph) = lowered(&yaml);
    let outputs = super::file_outputs(&graph);
    let first = super::primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the first target should lower to an edge");
    let second = super::primary_edge(&graph, Some(&"two.txt".to_owned()))
        .expect("the second target should lower to an edge");
    // Eight delegated-rule visits plus one command entry; the retained command
    // is four bytes, so the first lookup and scan fit exactly.
    let entries = depth.saturating_add(1);
    let limit = 4usize.saturating_mul(4).saturating_add(entries);
    let mut scans = super::recipes::RecipeScans::with_limit(&outputs, limit);
    let referenced = scans.referenced(&graph, &manifest, first.action_id.as_str());
    assert!(
        referenced.is_empty(),
        "the chain names no output, got {referenced:?}"
    );
    assert_eq!(scans.scan_count(), 1, "the first chain should be scanned");
    assert!(!scans.is_incomplete(), "the first chain should fit");
    let refused = scans.referenced(&graph, &manifest, second.action_id.as_str());
    assert!(
        refused.is_empty(),
        "the refused lookup should return nothing, got {refused:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the second chain lookup should exhaust the budget"
    );
}
