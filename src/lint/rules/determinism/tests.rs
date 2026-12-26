//! Tests for the determinism rules.

use std::cell::Cell;

use rstest::rstest;

use super::{RECURSIVE_BUILD_INVOCATION, invocations, report_invocations};
use crate::lint::collection::Budget;
use crate::lint::document::Document;
use crate::lint::rule::FindingSink;
use crate::lint::rules::recipes;
use crate::lint::severity::Severity;

/// Build a one-target manifest whose command is `command`.
fn manifest(command: &str) -> String {
    format!("netsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: {command}\n")
}

#[rstest]
#[case("\"feh preview &\"")]
#[case("\"server --port 8080 & \"")]
fn background_job_reports_a_detached_process(#[case] command: &str) {
    crate::assert_lint_fires!(&manifest(command), "background-job", 1);
}

/// A `&` that joins commands or redirects a stream is not backgrounding.
#[rstest]
#[case("\"build && test\"")]
#[case("\"cmd > log 2>&1\"")]
#[case("\"echo 'a & b'\"")]
#[case("\"cmd 2>&1 | tee log\"")]
fn background_job_leaves_joining_and_redirecting_alone(#[case] command: &str) {
    crate::assert_lint_silent!(&manifest(command), "background-job");
}

proptest::proptest! {
    /// A trailing unquoted `&` is reported; anything else is not.
    ///
    /// The examples above pin the cases a reader would think of. This covers
    /// the boundary between them, where quoting and redirection meet the
    /// trailing-ampersand test that decides whether a command detaches.
    #[test]
    fn only_a_trailing_unquoted_ampersand_detaches(
        body in proptest::sample::select(vec![
            "run", "run x", "a && b", "cmd > log 2>&1", "cmd 2>&1 | tee log",
            "echo 'a & b'", "echo \"a & b\"",
        ]),
        detached in proptest::bool::ANY,
    ) {
        // A block scalar carries the body verbatim, so a generated command
        // containing quotes stays valid YAML.
        let suffix = if detached { " &" } else { "" };
        let yaml = format!(
            concat!(
                "netsuke_version: \"1.0.0\"\n",
                "targets:\n",
                "  - name: out\n",
                "    command: |-\n",
                "      {}{}\n",
            ),
            body, suffix
        );
        let fired = crate::lint_rules_fired!(&yaml);
        proptest::prop_assert_eq!(
            fired.contains(&"background-job"),
            detached,
            "command {:?} should{} report", yaml, if detached { "" } else { " not" }
        );
    }
}

#[test]
fn background_job_points_at_the_ampersand() {
    assert_eq!(
        crate::lint_spans!(&manifest("\"feh preview &\""), "background-job"),
        vec!["&"]
    );
}

#[test]
fn background_job_is_suppressed_by_a_directive() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  # netsuke-lint: allow background-job -- the viewer must outlive the build\n",
        "  - name: out\n",
        "    command: \"feh preview &\"\n",
    );
    crate::assert_lint_silent!(yaml, "background-job");
}

#[rstest]
#[case("\"make -C vendor all\"")]
#[case("\"ninja -C build\"")]
#[case("\"netsuke build\"")]
#[case("\"cd vendor && make all\"")]
#[case("\"/usr/bin/make all\"")]
#[case("\"make.exe -C vendor all\"")]
fn recursive_build_invocation_reports_a_nested_build(#[case] command: &str) {
    crate::assert_lint_fires!(&manifest(command), "recursive-build-invocation", 1);
}

/// A longer program name only starts with a build tool's name, and a tool
/// named as an argument is not being invoked.
#[rstest]
#[case("\"makeinfo manual.texi\"")]
#[case("\"cmake --build build\"")]
#[case("\"echo 'run make first'\"")]
#[case("\"cc -c src/main.c\"")]
fn recursive_build_invocation_leaves_other_programs_alone(#[case] command: &str) {
    crate::assert_lint_silent!(&manifest(command), "recursive-build-invocation");
}

#[test]
fn recursive_build_invocation_is_suppressed_by_a_directive() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: out\n",
        "    command: \"make -C vendor all\"  # netsuke-lint: allow recursive-build-invocation -- vendored third-party build\n",
    );
    crate::assert_lint_silent!(yaml, "recursive-build-invocation");
}

/// Once the allowance is refused, no further invocation is read.
#[rstest]
#[case::never_exhausted(5, 5)]
#[case::exhausted_midway(2, 4)]
fn an_exhausted_sink_stops_the_invocation_scan(
    #[case] allowance: usize,
    #[case] expected_reads: usize,
) {
    let yaml = manifest("\"make a; make b; ninja c; make d; netsuke e\"");
    let document = Document::parse(yaml).expect("fixture should index");
    let all_parts = recipes::parts(&document);
    let part = all_parts.first().expect("fixture should hold a recipe");
    let reads = Cell::new(0);
    let mut budget = Budget::with_limits(allowance, 1024);
    let mut findings = Vec::new();

    report_invocations(
        part,
        invocations(part).inspect(|_| reads.set(reads.get() + 1)),
        &mut FindingSink::new(
            &RECURSIVE_BUILD_INVOCATION,
            Severity::Warning,
            &mut findings,
        )
        .with_budget(Some(&mut budget)),
    );

    // The refused invocation and the one that observes the refusal are read.
    assert_eq!(reads.get(), expected_reads, "invocations read");
    assert_eq!(findings.len(), allowance, "retained findings");
}
