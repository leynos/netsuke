//! Exercise unlimited source-backed check reporting through both JSON envelopes.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_json::Value;

use super::support::{Workspace, diagnostic, document};

#[rstest]
#[case("error", "/result/findings")]
#[case("warning", "/diagnostics/0/related")]
fn increasing_offsets_keep_their_original_positions(
    #[case] threshold: &str,
    #[case] pointer: &str,
) -> Result<()> {
    let prefix = "    command: \"echo λ ";
    let manifest = format!(
        "netsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n{prefix}{}\"\n",
        "$$SRC ".repeat(512)
    );
    let json = render_unlimited(&manifest, threshold)?;
    let findings = json
        .pointer(pointer)
        .and_then(Value::as_array)
        .context("missing findings")?;
    ensure!(
        findings.len() == 512,
        "expected every escape, got {}",
        findings.len()
    );
    for (finding, (offset, _)) in findings.iter().zip(manifest.match_indices("$$")) {
        let span = finding
            .pointer("/primary_span")
            .context("missing primary span")?;
        let column = manifest
            .get(..offset)
            .context("invalid offset")?
            .rsplit('\n')
            .next()
            .context("missing line")?
            .len()
            + 1;
        ensure!(
            span.get("offset") == Some(&Value::from(offset))
                && span.get("line") == Some(&Value::from(4))
                && span.get("column") == Some(&Value::from(column))
                && span.get("snippet") == Some(&Value::from("$$")),
            "incorrect position at byte {offset}: {span}"
        );
    }
    Ok(())
}

#[rstest]
#[case("error", "/result/findings")]
#[case("warning", "/diagnostics/0/related")]
fn repeated_directive_spans_charge_each_published_snippet(
    #[case] threshold: &str,
    #[case] pointer: &str,
) -> Result<()> {
    let names = (0..260)
        .map(|i| format!("unknown-rule-{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let directive = format!("# netsuke-lint: allow {names} -- intentional");
    let manifest = format!(
        "netsuke_version: \"1.0.0\"\ntargets:\n  {directive}\n  - name: out\n    command: \"touch {{{{ outs }}}}\"\n"
    );
    let json = render_unlimited(&manifest, threshold)?;
    let findings = json
        .pointer(pointer)
        .and_then(Value::as_array)
        .context("missing findings")?;
    ensure!(
        findings.len() == 260,
        "each unknown name should produce a finding"
    );
    let offset = manifest.find('#').context("missing directive")?;
    for (index, finding) in findings.iter().enumerate() {
        let span = finding
            .pointer("/primary_span")
            .context("missing primary span")?;
        ensure!(
            span.get("offset") == Some(&Value::from(offset))
                && span.get("length") == Some(&Value::from(directive.len()))
                && finding.pointer("/labels/0") == Some(span),
            "expected the same full directive at index {index}"
        );
        let expected = if index < 128 {
            directive.get(..1024)
        } else {
            None
        };
        ensure!(
            span.get("snippet").and_then(Value::as_str) == expected,
            "unexpected snippet allocation at index {index}"
        );
    }
    Ok(())
}

/// Render every finding from the selected threshold branch.
fn render_unlimited(manifest: &str, threshold: &str) -> Result<Value> {
    let run = Workspace::new(manifest)?.run(&[
        "--json",
        "check",
        "--limit",
        "0",
        "--fail-on",
        threshold,
    ])?;
    ensure!(
        run.success == (threshold == "error"),
        "unexpected verdict: {}",
        run.stderr
    );
    if run.success {
        document(&run)
    } else {
        diagnostic(&run)
    }
}
