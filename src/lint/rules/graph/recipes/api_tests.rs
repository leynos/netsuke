//! Tests for the recipe-scan command and query contract.
//!
//! `RecipeScans` separates mutation from reading: `scan_action` and `replay`
//! charge the budget and report refusal, while `referenced` only reads. These
//! tests pin that a refused charge is not confused with an empty match set and
//! that repeated reads cost nothing.

use crate::ast::Recipe;
use crate::ir::{BuildEdge, BuildGraph};
use crate::lint::rules::shellscan::Needles;

use super::super::tests::lowered;
use super::RecipeScans;
use super::tests::look_up;

/// The two-target fixture whose `app` action reads `build/seed.txt`.
const FIXTURE: &str = concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  - name: build/seed.txt\n",
    "    command: \"touch {{ outs }}\"\n",
    "  - name: app\n",
    "    command: \"cat build/seed.txt > {{ outs }}\"\n",
);

/// Borrow the single command text of the action behind `edge`.
fn command_text<'graph>(graph: &'graph BuildGraph, edge: &BuildEdge) -> &'graph str {
    let action = graph
        .actions
        .get(&edge.action_id)
        .expect("the fixture action should exist");
    match &action.recipe {
        Recipe::Command { command, .. } => command
            .as_single()
            .expect("the fixture action should name one command"),
        _ => panic!("the fixture action should hold a command"),
    }
}

/// The exact bytes one entry charge, fingerprint, scan, and replay cost.
fn exact_limit(outputs: &[&str], text: &str) -> usize {
    let scan_cost = Needles::new(outputs.iter().copied()).cost(text);
    // One command entry plus the two text passes.
    let lookup_cost = text.len().saturating_mul(2).saturating_add(1);
    let replay_cost = ["app", "build/seed.txt"]
        .iter()
        .fold(0usize, |total, path| {
            total.saturating_add(path.len()).saturating_add(1)
        });
    lookup_cost
        .saturating_add(scan_cost)
        .saturating_add(replay_cost)
}

/// Replay is charged by the bytes of the paths copied into findings.
#[test]
fn undeclared_target_input_charges_replay_by_path_bytes() {
    let (manifest, graph) = lowered(FIXTURE);
    let outputs = super::super::file_outputs(&graph);
    let app = super::super::primary_edge(&graph, Some(&"app".to_owned()))
        .expect("the app target should lower to an edge");
    let text = command_text(&graph, app);
    let exact = exact_limit(&outputs, text);
    // One byte short of the replay charge: the lookup and scan fit, but the
    // replay does not have enough budget to copy both paths into findings.
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, exact.saturating_sub(1));
    let analysis = scans
        .scan_action(app.action_id.as_str())
        .expect("the lookup and scan should fit");
    assert!(
        !scans.replay(analysis),
        "one byte short should refuse the replay"
    );
    assert!(
        scans.is_incomplete(),
        "the replay refusal should be recorded"
    );
    // A refused replay is not an empty match set: the analysis still reports
    // the paths, and only the replay charge was refused.
    assert_eq!(
        scans.referenced(analysis),
        Some(["app", "build/seed.txt"].as_slice()),
        "the refused replay must not hide the analysed paths"
    );
    let mut control = RecipeScans::new(&graph, &manifest, &outputs, exact);
    let admitted = look_up(&mut control, app.action_id.as_str());
    assert_eq!(
        admitted,
        Some(["app", "build/seed.txt"].as_slice()),
        "one more byte should admit the scan and replay"
    );
    assert!(
        !control.is_incomplete(),
        "the control should not exhaust the budget"
    );
}

/// The query path charges nothing and the command cache serves repeats.
///
/// The budget admits exactly the scan and one replay, so any hidden charge in
/// the query would show up as a refused output charge. A repeated command must
/// reuse the recorded analysis without rescanning or re-looking-up rules.
#[test]
fn a_repeated_query_charges_nothing() {
    let (manifest, graph) = lowered(FIXTURE);
    let outputs = super::super::file_outputs(&graph);
    let app = super::super::primary_edge(&graph, Some(&"app".to_owned()))
        .expect("the app target should lower to an edge");
    let text = command_text(&graph, app);
    let limit = exact_limit(&outputs, text);
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, limit);
    let index = scans
        .scan_action(app.action_id.as_str())
        .expect("the scan should fit exactly");
    assert!(scans.replay(index), "the replay should fit exactly");
    let first = scans
        .referenced(index)
        .expect("the analysis should exist")
        .to_vec();
    assert_eq!(
        first.as_slice(),
        ["app", "build/seed.txt"].as_slice(),
        "the fixture action names both outputs"
    );
    let scans_before = scans.scan_count();
    let lookups_before = scans.lookup_count();
    assert_eq!(
        scans.scan_action(app.action_id.as_str()),
        Some(index),
        "a repeated command should reuse the recorded analysis"
    );
    let second = scans
        .referenced(index)
        .expect("the analysis should exist")
        .to_vec();
    assert_eq!(first, second, "repeated queries should answer identically");
    assert_eq!(
        scans.scan_count(),
        scans_before,
        "the repeated query must not rescan"
    );
    assert_eq!(
        scans.lookup_count(),
        lookups_before,
        "the repeated query must not look up rules"
    );
    assert!(
        !scans.is_incomplete(),
        "the queries should have charged nothing"
    );
    assert!(
        !scans.charge_output(1),
        "no budget should remain for an extra byte"
    );
}

/// A refused scan reports refusal rather than an empty analysis.
///
/// The entry charge and the text fingerprint fit; the scan charge does not.
/// `scan_action` must return `None` and must not cache an empty match set that
/// a caller could mistake for a clean result.
#[test]
fn a_refused_scan_is_not_an_empty_analysis() {
    let (manifest, graph) = lowered(FIXTURE);
    let outputs = super::super::file_outputs(&graph);
    let app = super::super::primary_edge(&graph, Some(&"app".to_owned()))
        .expect("the app target should lower to an edge");
    let text = command_text(&graph, app);
    let limit = text.len().saturating_mul(2).saturating_add(1);
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, limit);
    assert_eq!(
        scans.scan_action(app.action_id.as_str()),
        None,
        "a refused scan must not return an analysis"
    );
    assert!(scans.is_incomplete(), "the refusal should be recorded");
    assert_eq!(scans.scan_count(), 0, "the refused scan must not run");
    assert_eq!(
        scans.scan_action(app.action_id.as_str()),
        None,
        "a repeated call must stay refused"
    );
}

/// A cached text still pays the lookup charge before the cache is consulted.
///
/// The second action's delegated visit and command entry fit, but its text
/// fingerprint is one byte over the limit, so it is refused even though the
/// text is already cached. One more byte admits it and reuses the analysis.
#[test]
fn a_cache_hit_still_pays_the_text_lookup_charge() {
    let yaml = concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: base\n",
        "    command: \"true\"\n",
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
    );
    let (manifest, graph) = lowered(yaml);
    let outputs = super::super::file_outputs(&graph);
    let first = super::super::primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the first target should lower to an edge");
    let second = super::super::primary_edge(&graph, Some(&"two.txt".to_owned()))
        .expect("the second target should lower to an edge");
    let scan = Needles::new(outputs.iter().copied()).cost("true");
    let visit = "base".len().saturating_add(1);
    let fingerprint = "true".len().saturating_mul(2);
    let first_cost = visit
        .saturating_add(1)
        .saturating_add(fingerprint)
        .saturating_add(scan);
    let second_cost = visit.saturating_add(1).saturating_add(fingerprint);
    let refused_limit = first_cost.saturating_add(second_cost).saturating_sub(1);
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, refused_limit);
    assert_eq!(
        look_up(&mut scans, first.action_id.as_str()).map(<[&str]>::len),
        Some(0),
        "the first action should be admitted"
    );
    let refused = look_up(&mut scans, second.action_id.as_str());
    assert!(
        refused.is_none(),
        "the cache hit should still pay its lookup charge, got {refused:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the refused lookup should be recorded"
    );
    assert_eq!(scans.scan_count(), 1, "the cached text should not rescan");
    let mut control =
        RecipeScans::new(&graph, &manifest, &outputs, refused_limit.saturating_add(1));
    look_up(&mut control, first.action_id.as_str())
        .expect("the control's first action should be admitted");
    let cached = look_up(&mut control, second.action_id.as_str());
    assert_eq!(
        cached.map(<[&str]>::len),
        Some(0),
        "one more byte should let the second action reuse the cached analysis"
    );
    assert_eq!(
        control.scan_count(),
        1,
        "the second action should reuse the cache"
    );
    assert!(
        !control.is_incomplete(),
        "the control should not exhaust the budget"
    );
}
