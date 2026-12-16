//! Shared helpers for workflow validation tests.
//!
//! Integration tests under `tests/` compile as independent crates. This module
//! is included via `mod common;` in workflow test files to share helpers while
//! keeping those modules small and avoiding duplication.

use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

/// Load a file addressed by path components below the repository root.
pub fn repo_file_contents(relative: &[&str]) -> Result<String> {
    let path = relative
        .iter()
        .fold(PathBuf::from(env!("CARGO_MANIFEST_DIR")), |root, part| {
            root.join(part)
        });
    fs::read_to_string(&path).with_context(|| format!("read file contents from {}", path.display()))
}

/// Load a workflow file from `.github/workflows`.
pub fn workflow_contents(name: &str) -> Result<String> {
    repo_file_contents(&[".github", "workflows", name])
}

#[cfg(test)]
mod tests {
    //! Unit tests for the shared workflow-reading helper.
    use super::workflow_contents;

    #[test]
    fn workflow_contents_reads_release_workflow() {
        let _contents =
            workflow_contents("release.yml").expect("release workflow should be readable");
    }
}
