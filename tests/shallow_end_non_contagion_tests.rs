//! Non-contagion contracts for per-node opt-ins (roadmap item 20.1.2, RM-c).
//!
//! Opting one node into a feature must not change any other node. This crate
//! checks that three ways: an exhaustive enumeration over every assignment of
//! at most one applicable feature per node, a `proptest` over multi-feature
//! subsets with recorded bucket coverage, and a registration contract requiring
//! every admitted schema-registry feature to have a catalogue case. Each runs in
//! process, on every platform, and never snapshots host-dependent recipe text.

#![cfg(unix)]

#[path = "shallow_end_non_contagion/annotate.rs"]
mod annotate;
#[path = "shallow_end_non_contagion/bases.rs"]
mod bases;
#[path = "shallow_end_non_contagion/catalogue.rs"]
mod catalogue;
#[path = "shallow_end_non_contagion/comparator.rs"]
mod comparator;
#[path = "shallow_end_non_contagion/enumeration.rs"]
mod enumeration;
#[path = "shallow_end_non_contagion/ninja_text.rs"]
mod ninja_text;
#[path = "shallow_end_non_contagion/projection.rs"]
mod projection;
#[path = "shallow_end_non_contagion/registry.rs"]
mod registry;
#[path = "shallow_end_non_contagion/seeded_faults.rs"]
mod seeded_faults;

use annotate::{NodeKind, OptIn};
use anyhow::{Context, Result, ensure};
use bases::Base;
use camino::Utf8PathBuf;
use catalogue::{CORE_CASES, FeatureCase};
use comparator::{
    AppliedCase, Baseline, ContagionError, check, check_assignment, check_neighbours, check_witness,
};
use enumeration::{Enumerator, Pair, pairs_for};
use netsuke::ir::BuildGraph;
use netsuke::manifest;
use projection::Projection;
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestError, TestRng, TestRunner};
use rstest::rstest;
use std::cell::RefCell;
use std::collections::BTreeSet;

/// Repository-relative path to the schema registry's source document.
const DESIGN_DOCUMENT: &str = "docs/netsuke-design.md";

/// Return the repository root from the test crate's manifest directory.
fn repository_root() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lower a manifest string to a graph.
fn lower(yaml: &str) -> Result<BuildGraph> {
    let manifest = manifest::from_str(yaml).context("load the manifest")?;
    BuildGraph::from_manifest(&manifest).context("lower the manifest")
}

#[rstest]
#[case::three_command(&bases::THREE_COMMAND)]
#[case::shared_rule(&bases::SHARED_RULE)]
fn every_assignment_of_at_most_one_opt_in_per_node_is_local(#[case] base: &Base) -> Result<()> {
    let baseline = Baseline::load(base).map_err(|error| anyhow::anyhow!("{error}"))?;
    let nodes = base.nodes();
    let options: Vec<Vec<Option<&'static FeatureCase>>> = nodes
        .iter()
        .map(
            |&(kind, node)| -> Result<Vec<Option<&'static FeatureCase>>> {
                let mut choices = vec![None];
                for case in catalogue::cases_for(kind) {
                    if annotate::applies_to(base.yaml, kind, node, case.opt_in)? {
                        choices.push(Some(case));
                    }
                }
                Ok(choices)
            },
        )
        .collect::<Result<_>>()?;
    let expected: usize = options.iter().map(Vec::len).product();
    let checked = Enumerator::new(base, &baseline).run(&nodes, &options)?;
    ensure!(
        checked == expected,
        "the enumeration should visit all {expected} assignments, visited {checked}"
    );
    Ok(())
}

#[test]
fn a_seeded_fault_is_rejected_and_names_the_neighbour() -> Result<()> {
    let base = &bases::SHARED_RULE;
    let neighbour = Utf8PathBuf::from("beta.txt");
    let annotated_node = Utf8PathBuf::from("alpha.txt");
    let before = Projection::of(&lower(base.yaml)?);
    let config = Config {
        cases: 1,
        failure_persistence: None,
        ..Config::default()
    };
    let mut runner =
        TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha));
    let error = runner
        .run(&Just(neighbour.clone()), |candidate| {
            let mut graph =
                lower(base.yaml).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fault = seeded_faults::seed_restat_on_neighbour(&mut graph, &candidate)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            if fault.neighbour != candidate || fault.description.is_empty() {
                return Err(TestCaseError::fail(
                    "the seeded fault should describe the neighbour it changed",
                ));
            }
            let after = Projection::of(&graph);
            check_neighbours("alpha.txt", &annotated_node, &before, &after)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            Ok(())
        })
        .expect_err("a contaminated neighbour must be rejected");
    match error {
        TestError::Fail(reason, value) => {
            ensure!(
                value == neighbour,
                "the failing value should name the neighbour, got {value:?}"
            );
            ensure!(
                reason.message().contains("beta.txt"),
                "the failure reason should name the neighbour, got {:?}",
                reason.message()
            );
        }
        TestError::Abort(reason) => {
            anyhow::bail!(
                "the seeded fault should fail, not abort: {:?}",
                reason.message()
            );
        }
    }
    Ok(())
}

#[test]
fn a_witness_that_did_not_change_is_rejected() {
    // The witness branch: an "annotation" that leaves the graph as it was must be
    // rejected, so a case that changed nothing cannot pass.
    let base = &bases::SHARED_RULE;
    let graph = lower(base.yaml).expect("the shared-rule base should load");
    let projection = Projection::of(&graph);
    let annotated_node = Utf8PathBuf::from("alpha.txt");
    let error = check_witness("alpha.txt", &annotated_node, &projection, &projection)
        .expect_err("an unchanged witness must be rejected");
    assert!(
        matches!(error, ContagionError::WitnessUnchanged { .. }),
        "an unchanged witness should be reported as WitnessUnchanged, got {error:?}"
    );
}

#[test]
fn a_real_console_opt_in_passes_the_property() {
    // The positive counterpart to the seeded fault: a real annotated case must
    // pass every branch, so the comparator is not rejecting everything.
    let base = &bases::THREE_COMMAND;
    let case = CORE_CASES
        .iter()
        .find(|case| case.opt_in == OptIn::Console && case.applies_to == NodeKind::Target)
        .expect("the catalogue should hold a console target case");
    let result = check(base, NodeKind::Target, "shout.txt", case);
    assert!(
        result.is_ok(),
        "a real console opt-in should pass the property: {result:?}"
    );
}

#[test]
fn a_serial_case_declaring_no_global_effects_is_rejected() {
    let case = FeatureCase {
        feature_id: "core",
        case_id: "serial-without-effects",
        opt_in: OptIn::DependencyOrderSerial,
        applies_to: NodeKind::Action,
        declared_header_lines: &[],
        declared_state_paths: &[],
    };
    let error = check(&bases::THREE_COMMAND, NodeKind::Action, "all", &case)
        .expect_err("a serial declaration without its global effects must fail");
    assert!(
        matches!(error, ContagionError::TextChanged { .. }),
        "the missing declaration should surface as a text difference, got {error:?}"
    );
}

/// The buckets a property run must reach.
#[derive(Default)]
struct Coverage {
    /// Reached `(base index, subset size)` pairs.
    sizes: BTreeSet<(usize, usize)>,
    /// Reached catalogue feature identifiers.
    features: BTreeSet<&'static str>,
    /// Reached catalogue case identifiers.
    cases: BTreeSet<&'static str>,
    /// Reached node kinds.
    kinds: BTreeSet<NodeKind>,
}

impl Coverage {
    /// Record one generated subset and every pair it contains.
    fn record(&mut self, base_index: usize, subset: &[Pair]) {
        self.sizes.insert((base_index, subset.len()));
        for pair in subset {
            self.features.insert(pair.case.feature_id);
            self.cases.insert(pair.case.case_id);
            self.kinds.insert(pair.kind);
        }
    }
}

/// Build the strategy generating a base index and a subset of its pairs.
fn subset_strategy(pair_sets: &[Vec<Pair>]) -> impl Strategy<Value = (usize, Vec<Pair>)> {
    let outer_pairs = pair_sets.to_vec();
    (0usize..outer_pairs.len()).prop_flat_map(move |base_index| {
        let base_pairs = outer_pairs.get(base_index).cloned().unwrap_or_default();
        let len = base_pairs.len();
        (0usize..=len).prop_flat_map(move |size| {
            let chosen = base_pairs.clone();
            prop::sample::subsequence(chosen, size..=size)
                .prop_map(move |subset| (base_index, subset))
        })
    })
}

/// Assert the property reached every expected subset size, case, and kind.
fn assert_coverage(pair_sets: &[Vec<Pair>], coverage: &Coverage) -> Result<()> {
    for (base_index, pair_set) in pair_sets.iter().enumerate() {
        for size in 0..=pair_set.len() {
            ensure!(
                coverage.sizes.contains(&(base_index, size)),
                "the property should reach base {base_index} subset size {size}, saw {:?}",
                coverage.sizes
            );
        }
    }
    for case in CORE_CASES {
        ensure!(
            coverage.features.contains(case.feature_id) && coverage.cases.contains(case.case_id),
            "the property should reach catalogue case {}, saw {:?}",
            case.case_id,
            coverage.cases
        );
    }
    ensure!(
        coverage.kinds == BTreeSet::from([NodeKind::Target, NodeKind::Action]),
        "the property should reach both node kinds, saw {:?}",
        coverage.kinds
    );
    Ok(())
}

/// Run the multi-feature subset property and assert its bucket coverage.
fn run_subset_property() -> Result<()> {
    let all_bases = bases::all();
    let pair_sets: Vec<Vec<Pair>> = all_bases
        .iter()
        .map(|base| pairs_for(base))
        .collect::<Result<_>>()?;
    let baselines: Vec<Baseline> = all_bases
        .iter()
        .map(|base| Baseline::load(base).map_err(|error| anyhow::anyhow!("{error}")))
        .collect::<Result<_>>()?;
    let strategy = subset_strategy(&pair_sets);
    let config = Config {
        cases: 512,
        failure_persistence: None,
        ..Config::default()
    };
    let mut runner =
        TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha));
    let coverage = RefCell::new(Coverage::default());
    runner
        .run(&strategy, |(base_index, subset)| {
            coverage.borrow_mut().record(base_index, &subset);
            let base = *all_bases
                .get(base_index)
                .ok_or_else(|| TestCaseError::fail("base index should be in range"))?;
            let baseline = baselines
                .get(base_index)
                .ok_or_else(|| TestCaseError::fail("baseline index should be in range"))?;
            let assignment: Vec<AppliedCase<'_>> = subset
                .iter()
                .map(|pair| AppliedCase::new(pair.kind, pair.node, pair.case))
                .collect();
            check_assignment(base, baseline, &assignment)
                .map_err(|error| TestCaseError::fail(error.to_string()))
        })
        .map_err(|error| {
            anyhow::anyhow!("every multi-feature subset should stay local: {error}")
        })?;
    assert_coverage(&pair_sets, &coverage.into_inner())
}

#[test]
fn any_opt_in_subset_is_local_and_reaches_every_bucket() -> Result<()> {
    run_subset_property()
}

#[test]
fn catalogue_covers_admitted_features() -> Result<()> {
    let document = test_support::fs::read_to_string(repository_root().join(DESIGN_DOCUMENT))
        .with_context(|| format!("read {DESIGN_DOCUMENT}"))?;
    let admitted = registry::admitted_features(&document)?;
    let covered: BTreeSet<&str> = catalogue::covered_features().into_iter().collect();

    for feature in &admitted {
        ensure!(
            covered.contains(feature.as_str()),
            "the admitted feature {feature} should have a catalogue case or an exemption"
        );
    }
    ensure!(
        admitted.iter().any(|feature| feature == "core"),
        "the schema registry should mark core as released, got {admitted:?}"
    );
    for case in CORE_CASES {
        ensure!(
            admitted.iter().any(|feature| feature == case.feature_id),
            "the catalogue case for {} should name an admitted feature",
            case.feature_id
        );
    }
    for exemption in catalogue::EXEMPTIONS {
        ensure!(
            !exemption.reason.trim().is_empty(),
            "the exemption for {} should give a reason",
            exemption.feature_id
        );
    }
    Ok(())
}

#[test]
fn a_registry_with_an_uncovered_admitted_feature_is_rejected() -> Result<()> {
    let synthetic = concat!(
        "<!-- schema-registry:start -->\n",
        "| Feature identifier | Owning RFC | Status | First tag |\n",
        "| ------------------ | ---------- | ------ | --------- |\n",
        "| `core` | Existing | released | `vTEST` |\n",
        "| `inputs` | RFC 0022 | admitted | — |\n",
        "<!-- schema-registry:end -->\n",
    );
    let admitted = registry::admitted_features(synthetic)?;
    let covered: BTreeSet<&str> = catalogue::covered_features().into_iter().collect();

    let uncovered: Vec<&String> = admitted
        .iter()
        .filter(|feature| !covered.contains(feature.as_str()))
        .collect();
    ensure!(
        !uncovered.is_empty(),
        "the synthetic registry should expose the uncovered admitted feature inputs"
    );
    ensure!(
        uncovered.iter().any(|feature| feature.as_str() == "inputs"),
        "the uncovered feature should be inputs, got {uncovered:?}"
    );
    Ok(())
}

#[test]
fn a_malformed_registry_is_an_error() {
    let without_markers = "| Feature identifier | Status |\n";
    let error = registry::parse_registry(without_markers).expect_err("markers are required");
    assert!(
        error.to_string().contains("start marker"),
        "the error should name the missing marker, got {error}"
    );
}
