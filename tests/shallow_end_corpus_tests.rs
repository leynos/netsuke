//! Provenance contracts for the frozen shallow-end corpus.
//!
//! The corpus under `tests/data/shallow_end/` is the release acceptance fixture
//! set RFC 0025 section 2, roadmap item 20.1.2, and ADR-0076 assign to the
//! shallow end. Deriving those manifests from the documentation at test time
//! would let a documentation rewrite silently become the new baseline, so each
//! fixture is a committed file and these cases pin it to every source that
//! publishes it. Any drift fails here and forces an explicit compatibility
//! decision rather than an unnoticed edit.

#[path = "shallow_end_corpus/reader.rs"]
mod reader;

use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use reader::{RFC_PATH, marked_fence_from, normalize_lf, rfc_shallow_end_manifest_from};
use rstest::rstest;
use test_support::fs as test_fs;

/// Repository-relative directory holding one directory per corpus fixture.
const CORPUS_ROOT: &str = "tests/data/shallow_end";

/// Return the body of the fence carrying the `tested-example` marker `id`.
///
/// The corpus test reads the marked examples directly rather than through the
/// documentation-example loader: it needs only the fence bodies, and pulling in
/// the whole loader module for two functions would make this crate the one that
/// leaves the loader's other public items unused. The documentation-example
/// crate separately validates that every marker is unique and every fence is
/// well-formed, so this reader can stay deliberately small.
fn marked_fence(relative: &str, id: &str) -> Result<String> {
    let path = repository_root().join(relative);
    let contents = test_fs::read_to_string(&path).with_context(|| format!("read {path}"))?;
    marked_fence_from(&contents, relative, id)
}

/// Return the repository root the test crate was built from.
fn repository_root() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Read the committed manifest for the fixture named `fixture`.
fn corpus_manifest(fixture: &str) -> Result<String> {
    let path = repository_root()
        .join(CORPUS_ROOT)
        .join(fixture)
        .join("Netsukefile");
    let contents =
        test_fs::read_to_string(&path).with_context(|| format!("read corpus fixture {path}"))?;
    Ok(normalize_lf(&contents))
}

/// Return the shallow-end contract block published in RFC 0025 section 2.
///
/// The section is bounded by its own heading and the next second-level
/// heading, so the later policy-shape example in section 4 cannot satisfy the
/// lookup, and the section must contain exactly one YAML fence.
fn rfc_shallow_end_manifest() -> Result<String> {
    let path = repository_root().join(RFC_PATH);
    let contents = test_fs::read_to_string(&path).with_context(|| format!("read {path}"))?;
    rfc_shallow_end_manifest_from(&contents)
}

/// Assert that the frozen fixture equals `source`, labelled by `label`.
fn assert_fixture_equals(fixture: &str, label: &str, source: &str) -> Result<()> {
    let manifest = corpus_manifest(fixture)?;
    ensure!(
        manifest == source,
        "corpus fixture {fixture} should stay byte-identical to {label}"
    );
    Ok(())
}

#[rstest]
#[case::quickstart_doc("docs/quickstart.md", "quickstart-first-manifest")]
#[case::readme("README.md", "readme-first-build-manifest")]
#[case::users_guide("docs/users-guide.md", "guide-first-build-manifest")]
fn quickstart_hello_matches_every_published_source(
    #[case] document: &str,
    #[case] example_id: &str,
) -> Result<()> {
    let body = marked_fence(document, example_id)?;
    assert_fixture_equals("quickstart-hello", example_id, &body)
}

#[test]
fn quickstart_hello_matches_the_rfc_contract_block() -> Result<()> {
    let rfc = rfc_shallow_end_manifest()?;
    assert_fixture_equals("quickstart-hello", "RFC 0025 section 2", &rfc)
}

#[test]
fn crlf_checkouts_normalize_before_the_byte_comparison() -> Result<()> {
    let manifest = corpus_manifest("quickstart-hello")?;
    let crlf = manifest.replace('\n', "\r\n");
    ensure!(
        crlf != manifest,
        "the fixture should contain a line ending for CRLF conversion to change"
    );
    ensure!(
        normalize_lf(&crlf) == manifest,
        "normalizing a CRLF checkout should restore the frozen fixture bytes"
    );
    let document = format!("<!-- tested-example: crlf-sample -->\r\n```yaml\r\n{crlf}```\r\n");
    let fence = marked_fence_from(&document, "sample.md", "crlf-sample")?;
    ensure!(
        fence == manifest,
        "a CRLF Markdown source should yield the frozen fixture bytes"
    );
    let rfc =
        format!("## 2. The shallow-end contract\r\n\r\n```yaml\r\n{crlf}```\r\n\r\n## 3. Next\r\n");
    let block = rfc_shallow_end_manifest_from(&rfc)?;
    ensure!(
        block == manifest,
        "a CRLF RFC source should yield the frozen fixture bytes"
    );
    Ok(())
}

#[test]
fn quickstart_vars_matches_the_published_step_four_fence() -> Result<()> {
    let body = marked_fence("docs/quickstart.md", "quickstart-vars-manifest")?;
    assert_fixture_equals("quickstart-vars", "quickstart-vars-manifest", &body)
}

#[test]
fn mixed_aggregate_adds_exactly_the_console_opt_in() -> Result<()> {
    let plain = corpus_manifest("three-command")?;
    let mixed = corpus_manifest("mixed-aggregate")?;
    let plain_lines: Vec<&str> = plain.lines().collect();
    let mixed_lines: Vec<&str> = mixed.lines().collect();
    ensure!(
        mixed_lines.len() == plain_lines.len() + 1,
        "mixed-aggregate should add exactly one line: {} versus {}",
        mixed_lines.len(),
        plain_lines.len()
    );
    // The added line is the console opt-in on `shout.txt`; every other line is
    // byte-identical, so the mixed fixture is the plain one plus one opt-in.
    let added: Vec<&str> = mixed_lines
        .iter()
        .copied()
        .filter(|line| !plain_lines.contains(line))
        .collect();
    ensure!(
        added == vec!["    console: true"],
        "mixed-aggregate should add only the console opt-in, got {added:?}"
    );
    let missing: Vec<&str> = plain_lines
        .iter()
        .copied()
        .filter(|line| !mixed_lines.contains(line))
        .collect();
    ensure!(
        missing.is_empty(),
        "mixed-aggregate should remove nothing from three-command, but lacks {missing:?}"
    );
    Ok(())
}

#[rstest]
#[case("quickstart-hello")]
#[case("quickstart-vars")]
#[case("three-command")]
#[case("mixed-aggregate")]
fn every_corpus_manifest_declares_schema_one_zero_zero(#[case] fixture: &str) -> Result<()> {
    let manifest = corpus_manifest(fixture)?;
    let first_line = manifest
        .lines()
        .next()
        .with_context(|| format!("corpus fixture {fixture} should not be empty"))?;
    ensure!(
        first_line == "netsuke_version: \"1.0.0\"",
        "corpus fixture {fixture} should declare the admitted schema, got {first_line:?}"
    );
    let parsed = netsuke::manifest::from_str(&manifest)
        .with_context(|| format!("corpus fixture {fixture} should load"))?;
    ensure!(
        parsed.netsuke_version.to_string() == "1.0.0",
        "corpus fixture {fixture} should admit schema 1.0.0"
    );
    Ok(())
}
