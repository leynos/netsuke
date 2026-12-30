//! Snapshot tests for Netsuke's JSON diagnostics schema.
//!
//! The diagnostic snapshot filter is one anchored regular expression with no
//! data-dependent branching. A fixed example that places unrelated `version`
//! fields on both sides of the matching generator block therefore covers every
//! filter path; property generation would not exercise a distinct behaviour.
//!
//! Assertions that parse a rendered document and inspect its fields live in the
//! `shape_tests` submodule. They are split out because insta derives a stored
//! snapshot's file name from the declaring module path, so the tests below must
//! declare their snapshots here.

use super::{render_diagnostic_json, render_error_json};
use crate::ir::IrGenError;
use crate::localization::{self, keys};
use crate::manifest;
use anyhow::{Context, Result};
use camino::Utf8PathBuf;
use insta::assert_snapshot;
use rstest::rstest;
use serde_json::Value;
use test_support::{EnLocalizer, en_localizer};

use crate::snapshot_test_support::{
    diagnostic_json_snapshot_settings as snapshot_settings,
    schema_admission_diagnostic_snapshot_settings,
};

mod shape_tests;
mod source_reads;

/// Parses a JSON string into a [`serde_json::Value`].
fn parse_json_value(document: &str) -> Result<Value> {
    serde_json::from_str(document).context("parse diagnostics JSON")
}

/// Constructs an [`IrGenError::CircularDependency`] for the given cycle path.
///
/// `cycle_nodes` must contain at least two elements, and the first and last
/// elements must be identical (i.e. it must form a valid closed cycle).
fn circular_dependency_error_for(cycle_nodes: Vec<&str>) -> IrGenError {
    let cycle: Vec<Utf8PathBuf> = cycle_nodes.into_iter().map(Utf8PathBuf::from).collect();
    let message =
        localization::message(keys::IR_CIRCULAR_DEPENDENCY).with_arg("cycle", format!("{cycle:?}"));
    IrGenError::CircularDependency {
        cycle,
        missing_dependencies: Vec::new(),
        message,
    }
}

/// Constructs the canonical three-node circular-dependency fixture used by
/// snapshot tests.
fn circular_dependency_error() -> IrGenError {
    circular_dependency_error_for(vec!["a", "b", "a"])
}

/// The redaction filter must touch only the generator's version: a `version`
/// field elsewhere in a rendered document has to stay visible in snapshot
/// diffs, so drift in other versioned content remains detectable.
#[rstest]
fn snapshot_filter_preserves_versions_outside_the_generator_block() {
    let rendered = concat!(
        "{\n",
        "  \"schema\": {\n",
        "    \"version\": \"3.4.5\"\n",
        "  },\n",
        "  \"generator\": {\n",
        "    \"name\": \"netsuke\",\n",
        "    \"version\": \"9.9.9\"\n",
        "  },\n",
        "  \"tool\": {\n",
        "    \"name\": \"netsuke\",\n",
        "    \"version\": \"1.2.3\"\n",
        "  }\n",
        "}"
    );

    snapshot_settings().bind(|| {
        assert_snapshot!(rendered, @r#"
        {
          "schema": {
            "version": "3.4.5"
          },
          "generator": {
            "name": "netsuke",
            "version": "[version]"
          },
          "tool": {
            "name": "netsuke",
            "version": "1.2.3"
          }
        }
        "#);
    });
}

/// Asserts that the `Display` output of `IrGenError::CircularDependency`
/// matches the stored insta snapshot, preserving the user-facing format.
#[rstest]
fn render_circular_dependency_display_matches_snapshot(en_localizer: EnLocalizer) {
    let _en_localizer = en_localizer;
    let rendered = circular_dependency_error().to_string();

    snapshot_settings().bind(|| {
        assert_snapshot!("circular_dependency_display", rendered);
    });
}

/// Asserts that the JSON diagnostic output for `IrGenError::CircularDependency`
/// wrapped in a build-graph context matches the stored insta snapshot.
#[rstest]
fn render_circular_dependency_json_matches_snapshot(en_localizer: EnLocalizer) -> Result<()> {
    let _en_localizer = en_localizer;
    let error = anyhow::Error::new(circular_dependency_error())
        .context(localization::message(keys::RUNNER_CONTEXT_BUILD_GRAPH));
    let document = render_error_json(error.as_ref())?;
    let value = parse_json_value(&document)?;
    let rendered =
        serde_json::to_string_pretty(&value).context("render diagnostic JSON snapshot value")?;

    snapshot_settings().bind(|| {
        assert_snapshot!("circular_dependency_json", rendered);
    });
    Ok(())
}

/// Asserts that the JSON diagnostic output for a YAML parse error in the
/// manifest matches the stored insta snapshot.
#[rstest]
fn render_manifest_parse_diagnostic_matches_snapshot(en_localizer: EnLocalizer) -> Result<()> {
    let _en_localizer = en_localizer;
    let err = manifest::from_str("targets:\n\t- name: test\n")
        .expect_err("invalid YAML should fail to parse");
    let manifest_err = err
        .downcast_ref::<manifest::ManifestError>()
        .context("expected ManifestError")?;
    let document = render_diagnostic_json(manifest_err)?;
    let value = parse_json_value(&document)?;
    let rendered =
        serde_json::to_string_pretty(&value).context("render diagnostic JSON snapshot value")?;

    snapshot_settings().bind(|| {
        assert_snapshot!("manifest_parse_error", rendered);
    });
    Ok(())
}

/// Snapshots the coded diagnostic emitted for an unsupported schema version.
#[rstest]
fn render_schema_version_diagnostic_matches_snapshot(en_localizer: EnLocalizer) -> Result<()> {
    let _en_localizer = en_localizer;
    let err = manifest::from_str(concat!(
        "netsuke_version: '1.1.0'\n",
        "targets:\n",
        "  - name: hello\n",
        "    command: echo hello\n",
    ))
    .expect_err("unsupported schema version should fail to parse");
    let manifest_err = err
        .downcast_ref::<manifest::ManifestError>()
        .context("expected ManifestError")?;
    let document = render_diagnostic_json(manifest_err)?;
    let value = parse_json_value(&document)?;
    let diagnostic = value
        .pointer("/diagnostics/0")
        .context("JSON should include the schema diagnostic")?;
    let code = diagnostic
        .get("code")
        .and_then(Value::as_str)
        .context("top-level parse diagnostic should include its code")?;
    let causes = diagnostic
        .get("causes")
        .and_then(Value::as_array)
        .context("JSON should include diagnostic causes")?;
    anyhow::ensure!(
        code == "netsuke::manifest::parse",
        "unexpected top-level diagnostic code: {code}"
    );
    anyhow::ensure!(
        causes.iter().any(|cause| cause
            .as_str()
            .is_some_and(|text| text.contains("netsuke::manifest::schema_version"))),
        "schema diagnostic code should be present in the cause chain: {causes:?}"
    );
    let rendered =
        serde_json::to_string_pretty(&value).context("render schema diagnostic snapshot")?;

    // The two schema releases and the manifest name are fixture values, not
    // properties of the diagnostic shape. Redacting them keeps the row from
    // failing when `SupportedSchema::max_minor` advances, or because a
    // different fixture supplied another version pair.
    schema_admission_diagnostic_snapshot_settings().bind(|| {
        assert_snapshot!("schema_version_error", rendered);
    });
    Ok(())
}

#[rstest]
fn bound_repeated_primary_snippets() -> Result<()> {
    use miette::{LabeledSpan, MietteDiagnostic};
    let source = "λ".repeat(4096);
    let labels = (0..300).map(|_| LabeledSpan::new_primary_with_span(None, (0, source.len())));
    let report = miette::Report::new(MietteDiagnostic::new("long source").with_labels(labels))
        .with_source_code(source);
    let value: Value = serde_json::from_str(&render_diagnostic_json(report.as_ref())?)?;
    let diagnostic = value.pointer("/diagnostics/0").context("missing entry")?;
    let spans = diagnostic
        .get("labels")
        .and_then(Value::as_array)
        .context("missing spans")?;
    anyhow::ensure!(spans.len() == 300, "keep all source coordinates");
    let snippets = spans
        .iter()
        .chain(diagnostic.get("primary_span"))
        .filter_map(|span| span.get("snippet")?.as_str())
        .collect::<Vec<_>>();
    anyhow::ensure!(
        snippets.first().copied() == Some("λ".repeat(512).as_str()),
        "retain a UTF-8 prefix"
    );
    anyhow::ensure!(
        snippets.iter().map(|text| text.len()).sum::<usize>() <= 262_144,
        "count primary copies in the document budget"
    );
    Ok(())
}

#[rstest]
fn replacing_a_primary_charges_only_the_surviving_duplicate() -> Result<()> {
    use miette::{LabeledSpan, MietteDiagnostic};
    let source = "x".repeat(1024);
    let labels = (0..129).map(|_| LabeledSpan::new_primary_with_span(None, (0, source.len())));
    let report = miette::Report::new(MietteDiagnostic::new("many primaries").with_labels(labels))
        .with_source_code(source.clone());
    let document = parse_json_value(&render_diagnostic_json(report.as_ref())?)?;
    let entry = document
        .pointer("/diagnostics/0")
        .context("missing entry")?;
    let spans = entry
        .get("labels")
        .and_then(Value::as_array)
        .context("missing spans")?;
    anyhow::ensure!(spans.len() == 129, "keep every readable label");
    for span in spans.iter().chain(entry.get("primary_span")) {
        anyhow::ensure!(
            span.get("snippet").and_then(Value::as_str) == Some(source.as_str()),
            "130 occurrences fit within the document allowance"
        );
    }
    anyhow::ensure!(
        entry.get("primary_span") == spans.last(),
        "duplicate only the final primary"
    );
    Ok(())
}

#[rstest]
fn unreadable_primary_keeps_the_previous_duplicate_charged() -> Result<()> {
    use miette::{LabeledSpan, MietteDiagnostic};
    let source = "x".repeat(1024);
    let labels = (0..255)
        .map(|_| LabeledSpan::new_primary_with_span(None, (0, source.len())))
        .chain([
            LabeledSpan::new_primary_with_span(None, (2048, 1)),
            LabeledSpan::new(None, 0, 1),
        ]);
    let report = miette::Report::new(MietteDiagnostic::new("missing primary").with_labels(labels))
        .with_source_code(source.clone());
    let document = parse_json_value(&render_diagnostic_json(report.as_ref())?)?;
    let entry = document
        .pointer("/diagnostics/0")
        .context("missing entry")?;
    anyhow::ensure!(
        entry
            .pointer("/primary_span/snippet")
            .and_then(Value::as_str)
            == Some(source.as_str()),
        "an unreadable label must not replace the last primary"
    );
    anyhow::ensure!(
        entry.pointer("/labels/255/snippet") == Some(&Value::Null),
        "255 labels plus the retained duplicate exhaust the allowance"
    );
    Ok(())
}

#[rstest]
fn snippet_truncation_stops_before_a_split_character() -> Result<()> {
    use miette::{LabeledSpan, MietteDiagnostic};
    let prefix = "x".repeat(1023);
    let source = format!("{prefix}λ");
    let label = LabeledSpan::new_primary_with_span(None, (0, source.len()));
    let report = miette::Report::new(MietteDiagnostic::new("split scalar").with_labels([label]))
        .with_source_code(source);
    let document = parse_json_value(&render_diagnostic_json(report.as_ref())?)?;
    let span = document
        .pointer("/diagnostics/0/primary_span")
        .context("missing primary")?;
    anyhow::ensure!(
        span.get("snippet").and_then(Value::as_str) == Some(prefix.as_str())
            && span.get("length") == Some(&Value::from(1025)),
        "stop before the crossing scalar and preserve the full byte length"
    );
    Ok(())
}
