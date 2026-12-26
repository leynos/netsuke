//! Schema-registry registration tests for the non-contagion catalogue.
//!
//! These tests keep the live registry and the catalogue in step: every
//! `admitted` or `released` feature needs a catalogue case or an explicit
//! exemption, and a synthetic uncovered feature must be reported by name.
//!
//! Scope and reuse policy: local to the non-contagion integration test crate.

use crate::catalogue::CORE_CASES;
use crate::registry;
use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use std::collections::BTreeSet;

/// Repository-relative path to the schema registry's source document.
const DESIGN_DOCUMENT: &str = "docs/netsuke-design.md";

/// Return the repository root from the test crate's manifest directory.
fn repository_root() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Return the admitted schema-registry features lacking a catalogue case or
/// exemption.
fn uncovered_admitted_features(registry_document: &str) -> Result<Vec<String>> {
    let admitted = registry::admitted_features(registry_document)?;
    let covered: BTreeSet<&str> = crate::catalogue::covered_features().into_iter().collect();
    Ok(admitted
        .into_iter()
        .filter(|feature| !covered.contains(feature.as_str()))
        .collect())
}

/// Require every admitted feature to have a catalogue case or explicit
/// exemption.
fn ensure_admitted_features_covered(registry_document: &str) -> Result<()> {
    let uncovered = uncovered_admitted_features(registry_document)?;
    ensure!(
        uncovered.is_empty(),
        "admitted feature(s) should have a catalogue case or exemption: {}",
        uncovered.join(", ")
    );
    Ok(())
}

#[test]
fn catalogue_covers_admitted_features() -> Result<()> {
    let document = test_support::fs::read_to_string(repository_root().join(DESIGN_DOCUMENT))
        .with_context(|| format!("read {DESIGN_DOCUMENT}"))?;
    ensure_admitted_features_covered(&document)?;
    let admitted = registry::admitted_features(&document)?;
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
    for exemption in crate::catalogue::EXEMPTIONS {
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
    let uncovered = uncovered_admitted_features(synthetic)?;
    ensure!(
        uncovered == vec!["inputs".to_owned()],
        "the helper should report only inputs as uncovered, got {uncovered:?}"
    );
    let error = ensure_admitted_features_covered(synthetic)
        .expect_err("an admitted feature without a catalogue case should be rejected");
    ensure!(
        error.to_string().contains("inputs"),
        "the rejection should name the uncovered feature, got {error:#}"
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

#[test]
fn a_registry_row_with_an_empty_status_is_rejected() -> Result<()> {
    let empty_status = concat!(
        "<!-- schema-registry:start -->\n",
        "| Feature identifier | Owning RFC | Status | First tag |\n",
        "| ------------------ | ---------- | ------ | --------- |\n",
        "| `inputs` | RFC 0022 |  | — |\n",
        "<!-- schema-registry:end -->\n",
    );
    let error =
        registry::parse_registry(empty_status).expect_err("an empty status should be rejected");
    ensure!(
        error.to_string().contains("status"),
        "the error should name the missing status, got {error:#}"
    );

    let reserved = concat!(
        "<!-- schema-registry:start -->\n",
        "| Feature identifier | Owning RFC | Status | First tag |\n",
        "| ------------------ | ---------- | ------ | --------- |\n",
        "| `inputs` | RFC 0022 | reserved | — |\n",
        "<!-- schema-registry:end -->\n",
    );
    let rows = registry::parse_registry(reserved)?;
    ensure!(
        rows.get("inputs")
            .is_some_and(|row| row.status == "reserved"),
        "a reserved row should keep its status, got {rows:?}"
    );
    Ok(())
}
