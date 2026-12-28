//! Exercise the YAML admission boundaries shared by builds and discovery.
//!
//! Each case names the one limit it reaches and loads the same file through the
//! build loader and the discovery loader.

use super::{
    ManifestBudgetLimits, Result, ensure, from_path_for_manifest_query_with_limits, rstest,
    tempdir, test_fs,
};
use crate::manifest::{ManifestName, from_path_with_policy_and_limits, parse_admitted_document};
use crate::stdlib::NetworkPolicy;

/// Require build and discovery to admit `yaml`, or to name `breach`.
fn check_both(yaml: &str, limits: ManifestBudgetLimits, breach: Option<&str>) -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("Netsukefile");
    test_fs::write(&path, yaml)?;
    for (entry_point, result) in [
        (
            "build",
            from_path_with_policy_and_limits(&path, NetworkPolicy::default(), limits, None),
        ),
        (
            "discovery",
            from_path_for_manifest_query_with_limits(&path, limits, None),
        ),
    ] {
        match (result, breach) {
            (Ok(_), None) => {}
            (Err(error), Some(marker)) => {
                let message = format!("{error:#}");
                ensure!(
                    message.contains(marker),
                    "{entry_point}: expected {marker} in {message}"
                );
            }
            (Ok(_), Some(marker)) => {
                anyhow::bail!("{entry_point}: admitted a manifest beyond {marker}")
            }
            (Err(error), None) => {
                anyhow::bail!("{entry_point}: refused an admissible manifest: {error:#}")
            }
        }
    }
    Ok(())
}

/// The loader admits a document under the parser options it is handed.
///
/// The production values equal the library defaults, so only a tighter policy
/// shows that the options reach the parser.
#[test]
fn admission_parses_with_the_supplied_options() -> Result<()> {
    let options = serde_saphyr::options! {
        budget: serde_saphyr::budget! { max_nodes: 1 },
    };
    let Err(error) = parse_admitted_document(
        "netsuke_version: 1.0.0\ntargets: []\n",
        &ManifestName::new("Netsukefile"),
        false,
        options,
    ) else {
        anyhow::bail!("a one-node policy admitted a whole manifest");
    };
    let message = format!("{error:#}");
    ensure!(
        message.contains("breached: Nodes"),
        "expected a node breach in {message}"
    );
    Ok(())
}

/// Join `count` copies of `item` into the body of a flow sequence.
fn repeated(item: &str, count: usize) -> String {
    vec![item; count].join(", ")
}

/// Define `anchors` scalar anchors and then use `aliases` aliases of them.
fn aliased(anchors: usize, aliases: usize) -> String {
    let definitions: Vec<String> = (0..anchors).map(|i| format!("&a{i} x")).collect();
    let uses: Vec<String> = (0..anchors)
        .cycle()
        .take(aliases)
        .map(|i| format!("*a{i}"))
        .collect();
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  defined: [{}]\n  used: [{}]\n",
        definitions.join(", "),
        uses.join(", ")
    )
}

/// Nest `depth` sequences below the root and `vars` mappings.
fn nested(depth: usize) -> String {
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  nested: {}0{}\n",
        "[".repeat(depth),
        "]".repeat(depth)
    )
}

/// Expand ten-way alias fans four deep, then copy the widest `copies` times.
///
/// Four levels replay about 123,000 nodes; each further copy adds 111,111.
fn expanding(copies: usize) -> String {
    let fans: Vec<String> = [("b", "*a"), ("c", "*b"), ("d", "*c"), ("e", "*d")]
        .iter()
        .map(|(name, previous)| format!("  {name}: &{name} [{}]\n", repeated(previous, 10)))
        .collect();
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  a: &a [{}]\n{}  f: [{}]\n",
        repeated("0", 10),
        fans.concat(),
        repeated("*e", copies)
    )
}

/// Wrap `items` in `anchors` anchored sequences, each retaining every event.
fn retained(anchors: usize, items: &str) -> String {
    let open: Vec<String> = (0..anchors).map(|i| format!("&r{i} [")).collect();
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  kept: {}{items}{}\n",
        open.concat(),
        "]".repeat(anchors)
    )
}

/// Precede a minimal manifest with `comments` empty comment lines.
///
/// Comments are the only events that are not bounded by the node limit; the
/// manifest itself contributes eleven events.
fn commented(comments: usize) -> String {
    format!(
        "{}netsuke_version: 1.0.0\ntargets: []\n",
        "#\n".repeat(comments)
    )
}

/// Parse 63 copies of a 1 MiB scalar, then one final scalar of `tail` bytes.
///
/// The plain scalars are borrowed, so no retained-byte limit is involved. The
/// keys and version account for another 34 bytes.
fn scalar_bytes(tail: usize) -> String {
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  s: &s {}\n  c: [{}]\n  t: {}\n",
        "a".repeat(1024 * 1024),
        repeated("*s", 62),
        "a".repeat(tail)
    )
}

/// Put `comments` comment lines between a key and its value.
fn commented_value(comments: usize) -> String {
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n{}  a: 1\n",
        "# note\n".repeat(comments)
    )
}

/// Name one variable with `length` characters, using two bytes for each.
fn long_key(length: usize) -> String {
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  a: 1\n  {}: 2\n",
        "é".repeat(length)
    )
}

/// Use `merges` merge keys, each in a mapping of its own.
fn merging(merges: usize) -> String {
    format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  merged: [{}]\n",
        repeated("{<<: {}}", merges)
    )
}

/// Each count limit admits its exact value and refuses one more.
#[rstest]
#[case::events_at_limit(commented(999_989), None)]
#[case::events_over_limit(commented(999_990), Some("breached: Events"))]
// Ten aliases per anchor or fewer keeps the ratio limit out of the way.
#[case::aliases_at_limit(aliased(5_001, 50_000), None)]
#[case::aliases_over_limit(aliased(5_001, 50_001), Some("breached: Aliases"))]
#[case::anchors_at_limit(aliased(50_000, 0), None)]
#[case::anchors_over_limit(aliased(50_001, 0), Some("breached: Anchors"))]
#[case::scalar_bytes_at_limit(scalar_bytes(1024 * 1024 - 34), None)]
#[case::scalar_bytes_over_limit(
    scalar_bytes(1024 * 1024 - 33),
    Some("breached: ScalarBytes")
)]
#[case::merge_keys_at_limit(merging(10_000), None)]
#[case::merge_keys_over_limit(merging(10_001), Some("breached: MergeKeys"))]
fn count_limits_apply_to_both_entry_points(
    #[case] yaml: String,
    #[case] breach: Option<&str>,
) -> Result<()> {
    check_both(&yaml, ManifestBudgetLimits::default(), breach)
}

/// The alias ratio applies from 100 aliases; other rows sit either side of
/// their structural limit.
#[rstest]
#[case::below_activation(aliased(1, 99), None)]
#[case::activated(aliased(1, 100), Some("AliasAnchorRatio"))]
#[case::ratio_at_limit(aliased(10, 100), None)]
#[case::ratio_over_limit(aliased(10, 101), Some("AliasAnchorRatio"))]
#[case::depth_at_limit(nested(62), None)]
#[case::depth_over_limit(nested(63), Some("Depth"))]
// The depth limit refuses 255 nested flow collections too, but only after the
// scanner has accepted them.
#[case::flow_nesting_at_limit(nested(255), Some("Depth"))]
#[case::flow_nesting_over_limit(nested(256), Some("recursion limit"))]
#[case::buffered_comments_at_limit(commented_value(32), None)]
#[case::buffered_comments_over_limit(commented_value(33), Some("too many consecutive comments"))]
#[case::key_lookahead_at_limit(long_key(1_024), None)]
#[case::key_lookahead_over_limit(long_key(1_025), Some("simple key expected"))]
#[case::expansion_within_nodes(expanding(1), None)]
#[case::expansion_over_nodes(expanding(2), Some("Nodes"))]
// Fifty anchors around n scalars retain 50 * n + 2,550 event copies.
#[case::retained_events_at_limit(retained(50, &repeated("0", 19_949)), None)]
#[case::retained_events_over_limit(
    retained(50, &repeated("0", 19_950)),
    Some("RecordedAnchorEvents")
)]
fn structural_limits_apply_to_both_entry_points(
    #[case] yaml: String,
    #[case] breach: Option<&str>,
) -> Result<()> {
    check_both(&yaml, ManifestBudgetLimits::default(), breach)
}

/// An escape forces the parser to own the scalar; a plain scalar is borrowed.
///
/// Thirty-two anchors retain an owned 2 MiB scalar as exactly 64 MiB.
#[rstest]
#[case::owned_at_limit(format!("\"\\t{}\"", "a".repeat(2_097_151)), None)]
#[case::owned_over_limit(
    format!("\"\\t{}\"", "a".repeat(2_097_152)),
    Some("RecordedAnchorBytes")
)]
#[case::borrowed_is_not_counted("a".repeat(2_097_153), None)]
fn retained_owned_bytes_are_limited(
    #[case] scalar: String,
    #[case] breach: Option<&str>,
) -> Result<()> {
    check_both(
        &retained(32, &scalar),
        ManifestBudgetLimits::default(),
        breach,
    )
}

/// The YAML document alone fills the source allowance: no template follows.
#[rstest]
#[case::exactly_at_limit(0, None)]
#[case::one_byte_over(1, Some("source"))]
fn source_bytes_admit_the_document_exactly(
    #[case] shortfall: usize,
    #[case] breach: Option<&str>,
) -> Result<()> {
    let yaml = "netsuke_version: 1.0.0\ntargets: []\n";
    let limits = ManifestBudgetLimits {
        source_bytes: yaml.len() - shortfall,
        ..ManifestBudgetLimits::default()
    };
    check_both(yaml, limits, breach)
}

#[rstest]
#[case::limits(false)]
#[case::constructed(true)]
fn oversized_manifest_is_refused_before_decoding_the_tail(#[case] constructed: bool) -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("Netsukefile");
    test_fs::write(&path, b"abcd\xff")?;
    let limits = ManifestBudgetLimits {
        source_bytes: 4,
        ..ManifestBudgetLimits::default()
    };
    let error = if constructed {
        let budget = crate::manifest::budget::ManifestBudget::new(limits)?;
        crate::manifest::from_path_for_manifest_query_with_budget(&path, budget, None)
    } else {
        from_path_for_manifest_query_with_limits(&path, limits, None)
    }
    .expect_err("the probe byte must exceed the source allowance");
    ensure!(
        crate::manifest::budget::adapter::budget_exhaustion_message(&error).is_some(),
        "an oversized file must fail source admission before UTF-8 decoding: {error:#}"
    );
    Ok(())
}
