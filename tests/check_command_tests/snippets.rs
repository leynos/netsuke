//! Check the JSON snippet allowance on repeated graph findings.

use std::fmt::Write as _;

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_json::Value;

use super::support::{Workspace, diagnostic, document};

/// Give one large flow mapping 130 undeclared inputs built by other targets.
fn graph_manifest() -> Result<(String, String)> {
    let inputs = (0..130)
        .map(|index| format!("build/input-{index}.txt"))
        .collect::<Vec<_>>();
    let mut manifest = String::from("netsuke_version: \"1.0.0\"\ntargets:\n");
    for path in &inputs {
        writeln!(
            manifest,
            "  - name: {path}\n    command: \"touch {{{{ outs }}}}\""
        )?;
    }
    let mapping = format!(
        "{{ name: result, command: \"cat {} > {{{{ outs }}}}\" }}",
        inputs.join(" ")
    );
    writeln!(manifest, "  - {mapping}")?;
    Ok((manifest, mapping))
}

#[rstest]
fn one_large_graph_mapping_shares_the_allowance_in_both_envelopes() -> Result<()> {
    let (manifest, mapping) = graph_manifest()?;
    let offset = manifest.find(&mapping).context("missing mapping")?;
    let workspace = Workspace::new(&manifest)?;
    let passing = workspace.run(&["--json", "check", "--limit", "0"])?;
    let failing = workspace.run(&["--json", "check", "--limit", "0", "--fail-on", "warning"])?;
    ensure!(
        passing.success && !failing.success,
        "the warning threshold should change the verdict"
    );
    let success = document(&passing)?;
    let failure = diagnostic(&failing)?;
    let findings = success
        .pointer("/result/findings")
        .context("missing findings")?;
    ensure!(
        failure.pointer("/diagnostics/0/related") == Some(findings),
        "both envelopes must retain identical finding shapes and snippet allowances"
    );
    let entries = findings.as_array().context("findings must be a list")?;
    ensure!(
        entries.len() == 130,
        "expected 130 undeclared inputs, got {}",
        entries.len()
    );
    for (index, entry) in entries.iter().enumerate() {
        check_mapping(entry, index, &mapping, offset)?;
    }
    Ok(())
}

/// Check each occurrence, including the two labels beyond the document cap.
fn check_mapping(entry: &Value, index: usize, mapping: &str, offset: usize) -> Result<()> {
    ensure!(
        entry.get("code").and_then(Value::as_str) == Some("netsuke::lint::undeclared_target_input")
            && entry.pointer("/source/name").and_then(Value::as_str) == Some("Netsukefile"),
        "expected a source-backed graph finding at index {index}"
    );
    let span = entry.get("primary_span").context("missing primary span")?;
    ensure!(
        entry.pointer("/labels/0") == Some(span)
            && span.get("offset") == Some(&Value::from(offset))
            && span.get("length") == Some(&Value::from(mapping.len()))
            && span.get("line") == Some(&Value::from(263))
            && span.get("column") == Some(&Value::from(5)),
        "every graph label should cover the whole mapping at index {index}"
    );
    let expected = if index < 128 {
        Value::from(
            mapping
                .get(..1024)
                .context("mapping must exceed the snippet cap")?,
        )
    } else {
        Value::Null
    };
    ensure!(
        span.get("snippet") == Some(&expected),
        "unexpected snippet at index {index}"
    );
    Ok(())
}
