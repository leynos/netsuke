//! Characterization tests for duplicate-output diagnostics.
//!
//! Each case drives the full manifest-to-IR path and pins the exact
//! [`IrGenError::DuplicateOutput`] `outputs` vector: every colliding
//! occurrence, sorted by the production path ordering. The cases guard the
//! diagnostic contract while the validator's membership and sorting
//! algorithms change, and the generated 4,096-output case exercises the work
//! bound reported in issue #977.

use std::fmt::Write as _;

use anyhow::{Context, Result, ensure};
use netsuke::{
    ir::{BuildGraph, IrGenError},
    manifest,
};
use rstest::rstest;

/// Lower `yaml` and return the duplicate output paths it reports.
fn duplicate_outputs_for(yaml: &str) -> Result<Vec<String>> {
    let manifest = manifest::from_str(yaml).context("the manifest should parse")?;
    let error = BuildGraph::from_manifest(&manifest)
        .err()
        .context("the manifest should be rejected for duplicate outputs")?;
    let IrGenError::DuplicateOutput { outputs, .. } = error else {
        anyhow::bail!("expected DuplicateOutput, got {error:?}");
    };
    Ok(outputs)
}

/// Report every collision once, in ascending path order.
#[rstest]
// The incorporated plan requires a same-spelling triple to retain every
// colliding occurrence: the first is accepted, the next two are reported.
#[case::sibling_repetition(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name:\n",
        "      - build/one.o\n",
        "      - build/one.o\n",
        "      - build/one.o\n",
        "    command: echo one\n",
    ),
    &["build/one.o", "build/one.o"]
)]
#[case::earlier_target_repetition(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/shared.o\n",
        "    command: echo first\n",
        "  - name: build/shared.o\n",
        "    command: echo second\n",
    ),
    &["build/shared.o"]
)]
// A graph-owned output repeated three times must yield one diagnostic per
// occurrence; the graph-index branch must not collapse multiplicity.
#[case::repeated_graph_owned_collisions(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/owned.o\n",
        "    command: echo first\n",
        "  - name:\n",
        "      - build/owned.o\n",
        "      - build/owned.o\n",
        "      - build/owned.o\n",
        "    command: echo repeated\n",
    ),
    &["build/owned.o", "build/owned.o", "build/owned.o"]
)]
#[case::unsorted_sibling_collisions(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name:\n",
        "      - build/c.o\n",
        "      - build/a.o\n",
        "      - build/b.o\n",
        "      - build/c.o\n",
        "      - build/b.o\n",
        "      - build/a.o\n",
        "    command: echo all\n",
    ),
    &["build/a.o", "build/b.o", "build/c.o"]
)]
#[case::mixed_graph_and_sibling_collisions(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name: build/z.o\n",
        "    command: echo first\n",
        "  - name:\n",
        "      - build/z.o\n",
        "      - build/b.o\n",
        "      - build/b.o\n",
        "    command: echo second\n",
    ),
    &["build/b.o", "build/z.o"]
)]
// Camino compares path components, so a repeated separator is lexically
// equal. The second and third occurrences collide, and the stable sort keeps
// their encounter order because the two spellings also compare equal.
#[case::repeated_separator_variants(
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "targets:\n",
        "  - name:\n",
        "      - build//variant.o\n",
        "      - build/variant.o\n",
        "      - build//variant.o\n",
        "    command: echo variant\n",
    ),
    &["build/variant.o", "build//variant.o"]
)]
fn duplicate_outputs_are_reported_sorted(
    #[case] yaml: &str,
    #[case] expected: &[&str],
) -> Result<()> {
    let outputs = duplicate_outputs_for(yaml)?;
    let actual: Vec<&str> = outputs.iter().map(String::as_str).collect();
    ensure!(
        actual.as_slice() == expected,
        "expected the exact collision vector {expected:?}, got {actual:?}"
    );
    Ok(())
}

/// Accept thousands of distinct sibling outputs and report only the repeat.
///
/// The reported issue is quadratic membership work in the number of distinct
/// names, so this case must remain a single linear scan of the target's output
/// list rather than a pairwise comparison sweep.
#[test]
fn thousands_of_distinct_sibling_outputs_are_accepted_until_one_repeats() -> Result<()> {
    const DISTINCT_OUTPUTS: usize = 4096;
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\ntargets:\n  - name:\n");
    for index in 0..DISTINCT_OUTPUTS {
        writeln!(yaml, "      - out/{index:04}.o")?;
    }
    yaml.push_str("      - out/0000.o\n    command: echo many\n");

    let outputs = duplicate_outputs_for(&yaml)?;
    ensure!(
        outputs.len() == 1 && outputs.first().map(String::as_str) == Some("out/0000.o"),
        "the repeated first output must be the only diagnostic, got {outputs:?}"
    );
    Ok(())
}
