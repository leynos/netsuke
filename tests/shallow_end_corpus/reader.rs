//! Parse the corpus provenance sources after checkout normalization.
//!
//! Git may check text files out with CRLF line endings on Windows while the
//! committed fixtures and Markdown sources are stored with LF. These readers
//! normalize CRLF to LF before locating a marked fence or the RFC contract
//! block, so provenance compares manifest content rather than checkout
//! line-ending conversion. The convention matches
//! `tests/lint_rule_reference_tests.rs` and
//! `tests/documentation_installation_tests.rs`.

use anyhow::{Context, Result, ensure};

/// The marker prefix a user-facing document uses to identify one fence.
const MARKER_PREFIX: &str = "<!-- tested-example: ";

/// RFC 0025, whose section 2 publishes the shallow-end contract block.
pub(super) const RFC_PATH: &str =
    "docs/rfcs/rfc-0025-progressive-enhancement-and-maturity-policies.md";

/// Normalize CRLF line endings to LF so Windows checkouts compare equally.
pub(super) fn normalize_lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Return the body of the fence carrying `id` from `contents`.
///
/// CRLF line endings are normalized to LF before extraction so a Windows
/// checkout yields the same fence bytes as an LF checkout.
pub(super) fn marked_fence_from(contents: &str, relative: &str, id: &str) -> Result<String> {
    let normalized = normalize_lf(contents);
    let marker = format!("{MARKER_PREFIX}{id} -->");
    let after_marker = normalized
        .split_once(&marker)
        .with_context(|| format!("{relative} should carry the marker {id}"))?
        .1;
    let fence_start = after_marker
        .find("```yaml")
        .with_context(|| format!("the marker {id} in {relative} should precede a yaml fence"))?;
    let body = after_marker
        .get(fence_start + "```yaml".len()..)
        .with_context(|| format!("the yaml fence after {id} in {relative} should have a body"))?;
    let trimmed = body.strip_prefix('\n').unwrap_or(body);
    let (fence, _) = trimmed
        .split_once("```")
        .with_context(|| format!("the fence after {id} in {relative} should close"))?;
    Ok(fence.to_owned())
}

/// Return the YAML fence bodies inside `text`, in document order.
///
/// The extractor is deliberately literal: it recognizes only a ```yaml opening
/// at column 0 closed by ``` at column 0, which is how every publishing source
/// writes its manifest block.
fn yaml_fences(text: &str) -> Vec<String> {
    let mut fences = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if current.is_none() {
            current = (line == "```yaml").then(String::new);
            continue;
        }
        if line == "```" {
            fences.extend(current.take());
            continue;
        }
        if let Some(body) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    fences
}

/// Return the shallow-end contract block from RFC 0025 `contents`.
///
/// CRLF line endings are normalized to LF before section lookup and fence
/// extraction so a Windows checkout yields the same block as an LF checkout.
pub(super) fn rfc_shallow_end_manifest_from(contents: &str) -> Result<String> {
    let normalized = normalize_lf(contents);
    let section = normalized
        .split_once("## 2. The shallow-end contract")
        .with_context(|| format!("{RFC_PATH} should have a section 2 heading"))?
        .1;
    let (body, _) = section
        .split_once("\n## 3. ")
        .with_context(|| format!("{RFC_PATH} should end section 2 at section 3"))?;
    let fences = yaml_fences(body);
    ensure!(
        fences.len() == 1,
        "RFC 0025 section 2 should publish exactly one YAML fence, found {}",
        fences.len()
    );
    fences
        .into_iter()
        .next()
        .with_context(|| format!("{RFC_PATH} section 2 should publish a manifest"))
}
