//! Tests for the caching rules.

use std::fmt::Write as _;

use rstest::rstest;

use super::classify::{DirectoryRules, NoScanObserver};
use super::scan_counter::{self, CountingScanObserver, delegation_scans, rule_scans};

/// Build a manifest whose named-rule delegation graph shares every subgraph.
///
/// Levels below `levels` each hold a `left` and a `right` rule, and both
/// delegate to the next level's pair. The graph is acyclic and holds
/// `2 * (levels + 1)` rules, but it has `2^levels` distinct paths from `left0`
/// to the leaves. `leaf` is the command every leaf rule runs, so a directory
/// leaf makes every rule positive and any other leaf makes every rule
/// negative.
fn shared_branch_manifest(levels: usize, leaf: &str) -> String {
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\nrules:\n");
    for level in 0..levels {
        let next = level + 1;
        for side in ["left", "right"] {
            writeln!(
                yaml,
                "  - name: {side}{level}\n    rule: [left{next}, right{next}]"
            )
            .expect("writing to a String cannot fail");
        }
    }
    for side in ["left", "right"] {
        writeln!(yaml, "  - name: {side}{levels}\n    command: \"{leaf}\"")
            .expect("writing to a String cannot fail");
    }
    yaml.push_str(concat!(
        "targets:\n",
        "  - name: build\n",
        "    rule: left0\n",
        "  - name: build/report.txt\n",
        "    deps: build\n",
        "    command: \"report > {{ outs }}\"\n",
    ));
    yaml
}

/// A shared delegation graph is classified once, not once per path.
///
/// Four levels hold ten distinct rules and sixteen delegation entries, which
/// the classifier inspects once each. A resolver that tracks only the rules on
/// the current path inspects thirty-one rules and thirty-one entries to reach
/// the same negative answer, and that difference doubles with every additional
/// level.
#[test]
fn shared_delegation_branches_are_classified_once() {
    let yaml = shared_branch_manifest(4, "echo plain");
    let manifest = crate::manifest::from_str(&yaml).expect("fixture manifest should parse");
    let target = manifest
        .targets
        .first()
        .expect("fixture should declare the selected target");
    scan_counter::reset();
    let classified = DirectoryRules::classify(&manifest.rules, &mut CountingScanObserver)
        .expect("the derived budget should complete");
    assert!(
        !classified.creates_directory(&target.recipe),
        "the echo leaf should not classify as a directory"
    );
    assert_eq!(
        rule_scans(),
        10,
        "each of the ten named rules should be classified once"
    );
    assert_eq!(
        delegation_scans(),
        16,
        "each of the sixteen delegation entries should be inspected once"
    );
}

/// A shared delegation graph that reaches `mkdir` still reports its dependents.
#[test]
fn shared_delegation_branches_still_find_directory_targets() {
    let yaml = shared_branch_manifest(32, "mkdir -p build");
    crate::assert_lint_fires!(&yaml, "directory-dep-not-order-only", 1);
}

/// A delegation cycle terminates, and only a seed reachable from it counts.
#[rstest]
#[case(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: a\n",
        "    rule: b\n",
        "  - name: b\n",
        "    rule: a\n",
        "targets:\n",
        "  - name: build\n",
        "    rule: a\n",
        "  - name: build/report.txt\n",
        "    deps: build\n",
        "    command: \"report > {{ outs }}\"\n",
    ),
    0
)]
#[case(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: a\n",
        "    rule: [b, maker]\n",
        "  - name: b\n",
        "    rule: a\n",
        "  - name: maker\n",
        "    command: \"mkdir -p build\"\n",
        "targets:\n",
        "  - name: first\n",
        "    rule: a\n",
        "  - name: first/report.txt\n",
        "    deps: first\n",
        "    command: \"report > {{ outs }}\"\n",
        "  - name: second\n",
        "    rule: b\n",
        "  - name: second/report.txt\n",
        "    deps: second\n",
        "    command: \"report > {{ outs }}\"\n",
    ),
    2
)]
fn delegation_cycles_terminate_and_classify(#[case] yaml: &str, #[case] findings: usize) {
    crate::assert_lint_fires!(yaml, "directory-dep-not-order-only", findings);
}

/// An exhausted budget classifies conservatively: it may miss a finding, but
/// it never invents a directory.
#[test]
fn an_exhausted_budget_cannot_invent_a_directory() {
    let yaml = shared_branch_manifest(2, "mkdir -p build");
    let manifest = crate::manifest::from_str(&yaml).expect("fixture manifest should parse");
    let target = manifest
        .targets
        .first()
        .expect("fixture should declare the selected target");
    let full = DirectoryRules::classify(&manifest.rules, &mut NoScanObserver)
        .expect("the derived budget should complete");
    assert!(
        full.creates_directory(&target.recipe),
        "the full pass should classify the shared graph as a directory"
    );
    let exhausted = DirectoryRules::classify_with_budget(&manifest.rules, 0, &mut NoScanObserver)
        .expect_err("a zero budget must not complete");
    assert!(
        !exhausted.into_partial().creates_directory(&target.recipe),
        "an exhausted budget must classify conservatively rather than guess"
    );
}

/// A long delegation list still reaches a seed after it, so the derived
/// budget does not truncate a supported manifest.
#[test]
fn a_long_delegation_list_still_reaches_a_later_seed() {
    let mut delegates = vec!["noise"; 1000];
    delegates.push("maker");
    let yaml = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "rules:\n",
            "  - name: noise\n",
            "    command: \"echo plain\"\n",
            "  - name: a\n",
            "    rule: [{}]\n",
            "  - name: maker\n",
            "    command: \"mkdir -p build\"\n",
            "targets:\n",
            "  - name: build\n",
            "    rule: a\n",
            "  - name: build/report.txt\n",
            "    deps: build\n",
            "    command: \"report > {{{{ outs }}}}\"\n",
        ),
        delegates.join(", ")
    );
    crate::assert_lint_fires!(&yaml, "directory-dep-not-order-only", 1);
}

/// Budget exhaustion emits one structured warning with bounded fields.
#[test]
fn budget_exhaustion_emits_a_structured_warning() {
    use tracing_subscriber::filter::LevelFilter;

    let yaml = shared_branch_manifest(2, "mkdir -p build");
    let manifest = crate::manifest::from_str(&yaml).expect("fixture manifest should parse");
    let captured = crate::test_tracing_capture::with_test_subscriber(LevelFilter::WARN, |events| {
        let mut observer = NoScanObserver;
        let result = DirectoryRules::classify_with_budget(&manifest.rules, 0, &mut observer);
        assert!(result.is_err(), "a zero budget must not complete");
        events.snapshot()
    });
    assert!(
        captured
            .iter()
            .any(|event| event.contains("operation=\"directory_rule_classification\"")),
        "expected the classification operation in the captured warning: {captured:?}"
    );
    assert!(
        captured
            .iter()
            .any(|event| event.contains("stage=\"scan\"")),
        "expected the scan stage in the captured warning: {captured:?}"
    );
    assert!(
        captured.iter().any(|event| event.contains("budget=0")),
        "expected the budget in the captured warning: {captured:?}"
    );
    assert!(
        captured.iter().any(|event| event.contains("rules=6")),
        "expected the rule count in the captured warning: {captured:?}"
    );
}

#[rstest]
#[case("    deps: schema\n")]
#[case("    sources: schema\n")]
fn phony_dep_of_file_target_reports_an_always_dirty_dependency(#[case] dependency: &str) {
    let yaml = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "targets:\n",
            "  - name: schema\n",
            "    phony: true\n",
            "    command: \"generate-schema\"\n",
            "  - name: api.json\n",
            "{}",
            "    command: \"render > {{{{ outs }}}}\"\n",
        ),
        dependency
    );
    crate::assert_lint_fires!(&yaml, "phony-dep-of-file-target", 1);
}

/// An order-only edge sequences without tracking, and a phony target may
/// depend on another phony target freely.
#[rstest]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: schema\n",
    "    phony: true\n",
    "    command: \"generate-schema\"\n",
    "  - name: api.json\n",
    "    order_only_deps: schema\n",
    "    command: \"render > {{ outs }}\"\n",
))]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: schema\n",
    "    phony: true\n",
    "    command: \"generate-schema\"\n",
    "  - name: all\n",
    "    phony: true\n",
    "    deps: schema\n",
    "    command: \":\"\n",
))]
fn phony_dep_of_file_target_accepts_correct_shapes(#[case] yaml: &str) {
    crate::assert_lint_silent!(yaml, "phony-dep-of-file-target");
}

/// A plain edge onto a directory target is a content dependency, whether the
/// directory's recipe is inline or comes from a shared `rule:` selector.
#[rstest]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: build\n",
    "    command: \"mkdir -p {{ outs }}\"\n",
    "  - name: build/report.txt\n",
    "    deps: build\n",
    "    command: \"report > {{ outs }}\"\n",
))]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "rules:\n",
    "  - name: make_dir\n",
    "    command: \"mkdir -p {{ outs }}\"\n",
    "targets:\n",
    "  - name: build\n",
    "    rule: make_dir\n",
    "  - name: build/report.txt\n",
    "    deps: build\n",
    "    command: \"report > {{ outs }}\"\n",
))]
fn directory_dep_not_order_only_reports_a_content_dependency(#[case] yaml: &str) {
    crate::assert_lint_fires!(yaml, "directory-dep-not-order-only", 1);
}

/// An order-only edge is the fix, and a recipe that writes a real output is
/// not a directory target even when it starts by creating one.
#[rstest]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: build\n",
    "    command: \"mkdir -p {{ outs }}\"\n",
    "  - name: build/report.txt\n",
    "    order_only_deps: build\n",
    "    command: \"report > {{ outs }}\"\n",
))]
#[case(concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: staged.txt\n",
    "    command: \"mkdir -p build && stage > {{ outs }}\"\n",
    "  - name: out.txt\n",
    "    deps: staged.txt\n",
    "    command: \"cp staged.txt {{ outs }}\"\n",
))]
fn directory_dep_not_order_only_accepts_correct_shapes(#[case] yaml: &str) {
    crate::assert_lint_silent!(yaml, "directory-dep-not-order-only");
}

/// A suppression directive above the dependent target silences each caching
/// rule for that target.
#[rstest]
#[case(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: schema\n",
        "    phony: true\n",
        "    command: \"generate-schema\"\n",
        "  # netsuke-lint: allow phony-dep-of-file-target -- the schema really is an input\n",
        "  - name: api.json\n",
        "    deps: schema\n",
        "    command: \"render > {{ outs }}\"\n",
    ),
    "phony-dep-of-file-target"
)]
#[case(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build\n",
        "    command: \"mkdir -p {{ outs }}\"\n",
        "  # netsuke-lint: allow directory-dep-not-order-only -- the listing really is an input\n",
        "  - name: build/report.txt\n",
        "    deps: build\n",
        "    command: \"report > {{ outs }}\"\n",
    ),
    "directory-dep-not-order-only"
)]
fn a_directive_suppresses_each_caching_rule(#[case] yaml: &str, #[case] rule: &str) {
    crate::assert_lint_silent!(yaml, rule);
}
