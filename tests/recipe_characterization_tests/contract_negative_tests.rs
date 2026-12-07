//! Negatives for every contract, each rejected for its own stated reason.
//!
//! A contract that cannot fail is not a contract. Each test here hands its
//! validator an input that violates exactly one rule and asserts the failure
//! message names that rule, so a validator that silently accepts everything
//! fails these tests rather than the suite passing vacuously.

use anyhow::Result;

use crate::{
    contracts,
    ledger::{Family, Intent, LoadRejection, Lowered, Observed, Policy, Row},
};

/// A valid row, which each negative perturbs in one respect.
fn base_row() -> Row {
    Row {
        id: "sel/direct_command",
        family: Family::Selection,
        observed: Observed::Emitted(Lowered {
            edges: Vec::new(),
            defaults: Vec::new(),
        }),
        intent: Intent::Preserve(Policy::Selection),
    }
}

/// A corpus file with no ledger row is reported by name.
#[test]
fn corpus_files_match_ledger_rows_rejects_a_missing_row() {
    let rows = vec![base_row()];
    let error = contracts::corpus_files_match_ledger_rows(
        &[
            "tests/data/recipe_characterization/sel/direct_command.yml".to_owned(),
            "tests/data/recipe_characterization/sel/unrecorded.yml".to_owned(),
        ],
        &rows,
    );
    let message = format!("{}", error.expect_err("an unmatched file must fail"));
    assert!(
        message.contains("no ledger row") && message.contains("unrecorded"),
        "the failure should name the unrecorded manifest: {message}"
    );
}

/// A row without a file is reported by name.
#[test]
fn corpus_files_match_ledger_rows_rejects_a_missing_file() {
    let rows = vec![base_row()];
    let error = contracts::corpus_files_match_ledger_rows(&[], &rows);
    let message = format!("{}", error.expect_err("an unmatched row must fail"));
    assert!(
        message.contains("no corpus manifest"),
        "the failure should name the missing manifest: {message}"
    );
}

/// A family with no rows is rejected.
#[test]
fn every_family_is_covered_rejects_an_empty_family() {
    let rows = vec![base_row()];
    let error = contracts::every_family_is_covered(&rows);
    let message = format!("{}", error.expect_err("an empty family must fail"));
    assert!(
        message.contains("has no rows"),
        "the failure should name the empty family: {message}"
    );
}

/// A policy the enumeration lacks is rejected.
#[test]
fn policy_headings_match_cited_policies_rejects_an_uncited_policy() {
    let rows = vec![base_row()];
    let headings: Vec<String> = Policy::ALL
        .iter()
        .map(|policy| policy.id().to_owned())
        .collect();
    let error = contracts::policy_headings_match_cited_policies(&headings, &rows);
    let message = format!("{}", error.expect_err("uncited policies must fail"));
    assert!(
        message.contains("is not cited by any row"),
        "the failure should name the uncited policy: {message}"
    );
}

/// A policy heading the enumeration lacks is rejected.
#[test]
fn policy_headings_match_cited_policies_rejects_an_unknown_heading() {
    let rows: Vec<Row> = Policy::ALL
        .iter()
        .map(|policy| Row {
            intent: Intent::Preserve(*policy),
            ..base_row()
        })
        .collect();
    let mut headings: Vec<String> = Policy::ALL
        .iter()
        .map(|policy| policy.id().to_owned())
        .collect();
    headings.push("POL-INVENTED".to_owned());
    let error = contracts::policy_headings_match_cited_policies(&headings, &rows);
    let message = format!("{}", error.expect_err("an unknown heading must fail"));
    assert!(
        message.contains("POL-INVENTED"),
        "the failure should name the unknown heading: {message}"
    );
}

/// A `Replace` row equal to its observation is rejected.
///
/// The check is model-independent, so it must fire whether or not the row's
/// manifest loads: a loading failure must not silently skip the row.
#[rstest::rstest]
#[case::loaded(true, "a loaded row is rejected too")]
#[case::unloaded(false, "an unloaded row is rejected too")]
fn replacement_rows_reject_an_equal_replacement(#[case] loads: bool, #[case] note: &str) {
    let observed = if loads {
        Observed::Emitted(Lowered {
            edges: Vec::new(),
            defaults: Vec::new(),
        })
    } else {
        Observed::LoadRejected(LoadRejection::MissingRecipe)
    };
    let row = Row {
        id: "sel/direct_command",
        family: Family::Selection,
        observed: observed.clone(),
        intent: Intent::Replace {
            policy: Policy::Delegation,
            by: observed,
            owner: crate::ledger::RoadmapTask {
                id: "26.2.2",
                roadmap: crate::ledger::HARDENING_ROADMAP,
            },
        },
    };
    let error = contracts::replacement_rows_state_the_policy_outcome(&[row], |_| {
        if loads {
            load("netsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: echo a\n")
        } else {
            anyhow::bail!("this manifest does not load")
        }
    });
    let message = format!("{}", error.expect_err("an equal replacement must fail"));
    assert!(
        message.contains("equals its observation"),
        "the failure should name the equal replacement, {note}: {message}"
    );
}

/// Two ledger rows naming one manifest are rejected.
#[test]
fn corpus_files_match_ledger_rows_rejects_a_duplicate_row() {
    let rows = vec![base_row(), base_row()];
    let corpus = vec!["tests/data/recipe_characterization/sel/direct_command.yml".to_owned()];
    let error = contracts::corpus_files_match_ledger_rows(&corpus, &rows);
    let message = format!("{}", error.expect_err("a duplicate row must fail"));
    assert!(
        message.contains("names one manifest twice"),
        "the failure should name the duplicate: {message}"
    );
}

/// Corpus text containing a forbidden construct is rejected, naming it.
///
/// One table rather than one test per construct: the cases differ only in the
/// command text and the phrase the diagnostic should carry, and a new
/// construct belongs beside the others it is checked with.
#[rstest::rstest]
#[case::placeholder_marker("echo {{ins}}", "ins")]
#[case::shell_variable("echo $HOME", "dollar sign")]
fn corpus_excludes_forbidden_text(#[case] command: &str, #[case] expected: &str) {
    let source =
        format!("netsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: {command}\n");
    let sources = vec![(
        "tests/data/recipe_characterization/var/scalar.yml".to_owned(),
        source,
    )];
    let error = contracts::corpus_excludes_placeholder_and_shell_text(&sources);
    let message = format!("{}", error.expect_err("a forbidden construct must fail"));
    assert!(
        message.contains(expected),
        "the failure should name {expected:?}: {message}"
    );
}

/// The model's bounded sample agrees with production's reported sample.
///
/// The corpus's plural selectors name two rules, so no corpus row would catch
/// the bound drifting. A nine-name selector crosses it: production reports
/// eight names plus an omitted count, and the model must report the same
/// eight.
#[test]
fn selector_names_are_bounded() {
    let names: Vec<String> = (0..9).map(|index| format!("r{index}")).collect();
    let rendered = names
        .iter()
        .map(|name| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "targets:\n",
            "  - name: out\n",
            "    rule: [{rendered}]\n",
        ),
        rendered = rendered,
    );
    let loaded =
        crate::observation::load_manifest(&source).expect("the nine-name manifest should load");
    let model = crate::selection_model::ModelManifest::from_manifest(&loaded);
    let production = crate::observation::production_outcome(&source)
        .expect("the nine-name manifest should observe");
    let expected = match &production {
        crate::observation::ProductionOutcome::Error(
            crate::ledger::LowerRejection::MultipleRules { rules, .. },
        ) => rules.clone(),
        other => panic!("expected MultipleRules, found {other:?}"),
    };
    assert_eq!(
        expected.len(),
        crate::selection_model::MAX_REPORTED_SELECTOR_NAMES,
        "production should report the bounded sample: {expected:?}"
    );
    let modelled = match model.first_error() {
        Some(crate::selection_model::ModelError::Selection(failure)) => {
            match failure.to_lower_rejection() {
                crate::ledger::LowerRejection::MultipleRules { rules, .. } => rules,
                other => panic!("expected MultipleRules, found {other:?}"),
            }
        }
        other => panic!("expected a selection failure, found {other:?}"),
    };
    assert_eq!(
        modelled, expected,
        "the model should report the same bounded sample as production"
    );
}

/// An absolute output path is not the same output as a relative one.
///
/// The model compares outputs by path components, and `camino` gives an
/// absolute path a root component. Dropping the empty split segment would make
/// `/a/b` and `a/b` collide, which production does not do.
#[test]
fn absolute_and_relative_outputs_differ() {
    use crate::selection_model::same_output;
    assert!(
        !same_output("/a/b", "a/b"),
        "an absolute path should not equal its relative form"
    );
    assert!(
        !same_output("/out", "out"),
        "an absolute single-segment path should not equal its relative form"
    );
    assert!(
        same_output("/a/./b", "/a/b"),
        "interior dots should still be ignored on absolute paths"
    );
}

/// Corpus identifiers resolve from Windows and Unix path forms alike.
///
/// A Windows runner reports the manifest with backslashes and a `\\?\`
/// verbatim prefix, which the identifier must survive; a Unix runner reports
/// forward slashes. Both name the same row.
#[test]
fn corpus_identifiers_accept_both_separators() {
    let unix = "tests/data/recipe_characterization/cyc/two_targets.yml";
    let windows =
        "\\\\?\\D:\\a\\netsuke\\tests\\data\\recipe_characterization\\cyc\\two_targets.yml";
    let from_unix = crate::rows::identifier_of_path(unix).expect("a Unix path resolves");
    let from_windows = crate::rows::identifier_of_path(windows).expect("a Windows path resolves");
    assert_eq!(
        from_unix, from_windows,
        "both separators should name the same identifier"
    );
    assert_eq!(from_unix, "cyc/two_targets");
}

/// A comment may mention a marker, because comments explain its absence.
#[test]
fn corpus_allows_a_marker_in_a_comment() {
    let sources = vec![(
        "tests/data/recipe_characterization/var/scalar.yml".to_owned(),
        "# no {{ ins }} marker here\nnetsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: echo a\n"
            .to_owned(),
    )];
    assert!(
        contracts::corpus_excludes_placeholder_and_shell_text(&sources).is_ok(),
        "a marker in a comment is allowed"
    );
}

/// Load one manifest with the corpus's empty environment.
fn load(source: &str) -> Result<netsuke::ast::NetsukeManifest> {
    netsuke::manifest::from_str_with_env(source, &crate::observation::empty_env())
}
