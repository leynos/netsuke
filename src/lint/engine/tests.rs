//! Engine invariants that are not specific to any one rule.

use proptest::prelude::*;

use crate::lint::finding::Finding;
use crate::lint::policy::Policy;
use crate::lint::severity::Severity;
use crate::lint::{Bounds, FailOn, Report};

/// A manifest that trips several rules at more than one severity.
const NOISY: &str = concat!(
    "netsuke_version: \"1.0.0\"\n",
    "vars:\n",
    "  spare: unused\n",
    "actions:\n",
    "  - name: clean\n",
    "    command: \"rm -rf build\"\n",
    "targets:\n",
    "  - name: out.txt\n",
    "    command: \"cp $$SRC out.txt && [[ -f out.txt ]]\"\n",
);

#[test]
fn findings_are_ordered_by_position_then_rule() {
    let findings = crate::lint_fixture!(NOISY).findings;
    assert!(findings.len() > 1, "the fixture should trip several rules");
    let keys: Vec<_> = findings.iter().map(Finding::sort_key).collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted, "findings should be emitted in sort order");
}

/// Two runs over the same manifest must agree, including across the hash-map
/// iteration orders inside the build graph.
#[test]
fn two_runs_over_one_manifest_agree() {
    let first: Vec<String> = crate::lint_fixture!(NOISY)
        .findings
        .iter()
        .map(Finding::display_message)
        .collect();
    for _ in 0..8 {
        let repeat: Vec<String> = crate::lint_fixture!(NOISY)
            .findings
            .iter()
            .map(Finding::display_message)
            .collect();
        assert_eq!(repeat, first, "linting should be deterministic");
    }
}

/// The engine, not the rule, stamps severity, so every finding must carry the
/// severity policy resolved for its rule.
#[test]
fn every_finding_carries_its_policy_severity() {
    let policy =
        Policy::resolve(&["redundancy=error", "hygiene=advice"]).expect("selectors should resolve");
    for finding in crate::lint_fixture_with!(NOISY, &policy).findings {
        assert_eq!(
            Some(finding.severity),
            policy.severity_of(finding.meta.name),
            "`{}` reported at the wrong severity",
            finding.meta.name
        );
    }
}

#[test]
fn a_disabled_rule_reports_nothing() {
    let reported: Vec<&str> = crate::lint_fixture!(NOISY)
        .findings
        .iter()
        .map(|finding| finding.meta.name)
        .collect();
    assert!(
        reported.contains(&"unused-var"),
        "the fixture should trip it"
    );

    let policy = Policy::resolve(&["unused-var=off"]).expect("selector should resolve");
    let after: Vec<&str> = crate::lint_fixture_with!(NOISY, &policy)
        .findings
        .iter()
        .map(|finding| finding.meta.name)
        .collect();
    assert!(
        !after.contains(&"unused-var"),
        "a disabled rule should report nothing, got {after:?}"
    );
}

/// A suppression counts what it silenced, so a directive that did its job is
/// visible in the summary even though its finding is not.
#[test]
fn suppression_is_counted_rather_than_hidden() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  # netsuke-lint: allow background-job -- deliberate\n",
        "  - name: out\n",
        "    command: \"feh preview &\"\n",
    );
    let outcome = crate::lint_fixture!(yaml);
    assert_eq!(outcome.suppressed, 1);
    assert!(
        !outcome
            .findings
            .iter()
            .any(|finding| finding.meta.name == "background-job"),
        "the suppressed finding should not be reported"
    );
}

#[test]
fn severity_counts_add_up() {
    let outcome = crate::lint_fixture!(NOISY);
    let total: usize = Severity::ALL
        .into_iter()
        .map(|severity| outcome.count_at(severity))
        .sum();
    assert_eq!(total, outcome.findings.len());
}

/// Exhaustion, a first-line node directive, and truncation compose: the
/// manifest-wide notice survives both the directive and a one-finding report.
///
/// The unused variable supplies the second finding the report limit truncates,
/// so the test establishes its own truncation precondition rather than relying
/// on another rule's incidental output.
#[test]
fn an_exhausted_notice_survives_a_first_line_directive_and_truncation() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\" # netsuke-lint: allow undeclared-target-input\n",
        "vars:\n",
        "  spare: unused\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    command: \"cc build/main.o -o {{ outs }}\"\n",
    );
    let outcome = crate::lint::rules::graph::with_scan_limit(0, || crate::lint_fixture!(yaml));
    assert!(
        outcome.findings.iter().any(Finding::is_global),
        "the exhausted notice should survive the node directive, got {:?}",
        outcome
            .findings
            .iter()
            .map(Finding::display_message)
            .collect::<Vec<_>>()
    );
    let report = Report::new(
        outcome,
        Bounds {
            limit: 1,
            threshold: FailOn::Error,
        },
    );
    assert!(
        report.truncated() > 0,
        "the one-finding limit should exclude at least one finding, got {}",
        report.truncated()
    );
    assert!(
        report.findings().first().is_some_and(Finding::is_global),
        "the report limit should keep the global notice, got {:?}",
        report
            .findings()
            .iter()
            .map(Finding::display_message)
            .collect::<Vec<_>>()
    );
}

/// The engine drives the rule's reporting hook into the telemetry adapter.
///
/// The rule itself contains no tracing or metrics calls; this asserts the
/// engine boundary passes the incomplete outcome to the adapter.
#[test]
fn an_exhausted_budget_reaches_the_telemetry_adapter() {
    use tracing_subscriber::filter::LevelFilter;

    use crate::test_tracing_capture::with_test_subscriber;

    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    command: \"cc build/main.o -o {{ outs }}\"\n",
    );
    let events = with_test_subscriber(LevelFilter::WARN, |captured| {
        crate::lint::rules::graph::with_scan_limit(0, || crate::lint_fixture!(yaml));
        captured.snapshot()
    });
    assert!(
        events.iter().any(|event| {
            event.contains("recipe analysis stopped at the lint scan budget")
                && event.contains("targets_visited=1")
        }),
        "expected the adapter warning from the engine path, got {events:?}"
    );
}

/// A manifest-wide finding is exempt from node-scoped directives, while the
/// file-scoped form still silences it.
#[test]
fn a_node_directive_does_not_suppress_a_global_finding() {
    use crate::lint::document::Span;
    use crate::lint::rule::FindingSink;
    use crate::lint::suppress::{Directive, Scope};

    let meta = crate::lint::meta_by_name("undeclared-target-input")
        .expect("the rule should be registered");
    let mut findings = Vec::new();
    let mut sink = FindingSink::new(meta, Severity::Warning, &mut findings);
    sink.at_global(Span::new(0, 0), "analysis stopped");
    let global = findings.first().expect("the sink should store the notice");
    let node = Directive {
        span: Span::new(0, 4),
        line: 1,
        rules: vec![meta.name.to_owned()],
        reason: Some("under test".to_owned()),
        scope: Scope::Node(Span::new(0, 40)),
    };
    assert!(
        !super::is_suppressed(global, std::slice::from_ref(&node)),
        "a node-scoped directive must not hide a global finding"
    );
    let file = Directive {
        scope: Scope::File,
        ..node
    };
    assert!(
        super::is_suppressed(global, &[file]),
        "the file-scoped directive should still silence it"
    );
}

/// A directive whose scope could not be resolved never suppresses.
#[test]
fn an_unresolved_directive_does_not_suppress_a_finding() {
    use crate::lint::document::Span;
    use crate::lint::rule::FindingSink;
    use crate::lint::suppress::{Directive, Scope};

    let meta = crate::lint::meta_by_name("unused-var").expect("the rule should be registered");
    let mut findings = Vec::new();
    let mut sink = FindingSink::new(meta, Severity::Warning, &mut findings);
    sink.at(Span::new(1, 4), "an ordinary finding");
    let finding = findings.first().expect("the sink should store the finding");
    let unresolved = Directive {
        span: Span::new(0, 4),
        line: 1,
        rules: vec![meta.name.to_owned()],
        reason: Some("under test".to_owned()),
        scope: Scope::Unresolved,
    };
    assert!(
        !super::is_suppressed(finding, std::slice::from_ref(&unresolved)),
        "a directive with no resolved scope must not silence a finding"
    );
}

proptest! {
    /// Raising a rule's severity must not change which rules report, only how
    /// loudly. A rule whose detection depended on its severity would make the
    /// policy layer part of the analysis.
    #[test]
    fn severity_does_not_change_which_rules_report(
        severity in prop::sample::select(vec!["advice", "warning", "error"])
    ) {
        let policy = Policy::resolve(&[format!("redundancy={severity}")])
            .expect("selector should resolve");
        let mut reported: Vec<&str> = crate::lint_fixture_with!(NOISY, &policy)
            .findings
            .iter()
            .map(|finding| finding.meta.name)
            .collect();
        reported.sort_unstable();
        let mut baseline: Vec<&str> = crate::lint_fixture!(NOISY)
            .findings
            .iter()
            .map(|finding| finding.meta.name)
            .collect();
        baseline.sort_unstable();
        prop_assert_eq!(reported, baseline);
    }

    /// A suppression must silence only the rules it names.
    #[test]
    fn a_directive_silences_only_the_rules_it_names(
        rule in prop::sample::select(vec!["manual-ninja-escape", "literal-recipe-path", "bashism"])
    ) {
        let yaml = format!(
            concat!(
                "netsuke_version: \"1.0.0\"\n",
                "targets:\n",
                "  # netsuke-lint: allow {} -- under test\n",
                "  - name: out.txt\n",
                "    command: \"cp $$SRC out.txt; [[ -f x ]]\"\n",
            ),
            rule
        );
        let reported: Vec<&str> = crate::lint_fixture!(&yaml)
            .findings
            .iter()
            .map(|finding| finding.meta.name)
            .collect();
        prop_assert!(!reported.contains(&rule), "the named rule should be silenced");
        for other in ["manual-ninja-escape", "literal-recipe-path", "bashism"] {
            if other != rule {
                prop_assert!(
                    reported.contains(&other),
                    "`{}` should still report; got {:?}",
                    other,
                    reported
                );
            }
        }
    }
}
