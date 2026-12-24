//! Exercise the YAML admission boundaries shared by builds and discovery.
//!
//! Each case names the one limit it reaches and loads the same file through the
//! build loader and the discovery loader.

use super::{
    ManifestBudgetLimits, Result, ensure, from_path_for_manifest_query_with_limits, rstest,
    tempdir, test_fs,
};
use crate::manifest::from_path_with_policy_and_limits;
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

/// The alias ratio applies from 100 aliases; other rows sit either side of
/// their structural limit.
#[rstest]
#[case::below_activation(aliased(1, 99), None)]
#[case::activated(aliased(1, 100), Some("AliasAnchorRatio"))]
#[case::ratio_at_limit(aliased(10, 100), None)]
#[case::ratio_over_limit(aliased(10, 101), Some("AliasAnchorRatio"))]
#[case::depth_at_limit(nested(62), None)]
#[case::depth_over_limit(nested(63), Some("Depth"))]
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
