//! Hold `.github/workflows/proofs.yml` to the committed Verus kernels.
//!
//! CI runs one proof per step. A kernel that no step names is a comment, and a
//! step that names a missing file fails only when the workflow next runs, so
//! both directions are checked here: every `verus/*/main.rs` is named by a
//! `--proof-file` flag, and every named proof file exists.

use anyhow::{Context, Result, ensure};
use cap_std::ambient_authority;
use cap_std::fs::Dir;

/// The workflow that runs the Verus kernels.
const WORKFLOW: &str = ".github/workflows/proofs.yml";

/// The directory holding one subdirectory per kernel.
const KERNELS: &str = "verus";

/// Open the repository root as the capability these checks read through.
///
/// # Errors
///
/// Returns an error when the repository root cannot be opened.
fn repository() -> Result<Dir> {
    Dir::open_ambient_dir(".", ambient_authority())
        .context("the repository root should open as a directory capability")
}

/// Report whether one kernel directory holds a `main.rs` file.
///
/// # Errors
///
/// Returns an error when the directory or one of its entries cannot be
/// inspected.
fn holds_kernel_main(repository: &Dir, directory: &str) -> Result<bool> {
    let entries = repository
        .read_dir(directory)
        .with_context(|| format!("{directory} should be readable"))?;
    for entry in entries {
        let inspected =
            entry.with_context(|| format!("an entry of {directory} should be readable"))?;
        let name = inspected.file_name();
        if name.to_string_lossy() != "main.rs" {
            continue;
        }
        let file_type = inspected
            .file_type()
            .context("a kernel entry should report its file type")?;
        return Ok(file_type.is_file());
    }
    Ok(false)
}

/// Collect every committed kernel as a repository-relative proof path.
///
/// # Errors
///
/// Returns an error when the kernel directory or one of its entries cannot be
/// inspected.
fn committed_kernels(repository: &Dir) -> Result<Vec<String>> {
    let entries = repository
        .read_dir(KERNELS)
        .with_context(|| format!("the kernel directory {KERNELS} should be readable"))?;
    let mut kernels = Vec::new();
    for entry in entries {
        let inspected =
            entry.with_context(|| format!("an entry of {KERNELS} should be readable"))?;
        let file_type = inspected
            .file_type()
            .context("a kernel entry should report its file type")?;
        if !file_type.is_dir() {
            continue;
        }
        let name = inspected.file_name();
        let directory = format!("{KERNELS}/{}", name.to_string_lossy());
        if holds_kernel_main(repository, &directory)? {
            kernels.push(format!("{directory}/main.rs"));
        }
    }
    kernels.sort();
    Ok(kernels)
}

/// Collect every proof file the workflow names after a `--proof-file` flag.
///
/// The flag may be attached to a `VERUS_FLAGS='...'` word, and its value may
/// be a separate word; both spellings are accepted.
///
/// # Errors
///
/// Returns an error when the workflow cannot be read.
fn named_proof_files(repository: &Dir) -> Result<Vec<String>> {
    let workflow = repository
        .read_to_string(WORKFLOW)
        .with_context(|| format!("the workflow {WORKFLOW} should be readable"))?;
    let mut named = Vec::new();
    let mut tokens = workflow.split_whitespace().peekable();
    while let Some(token) = tokens.next() {
        let Some((_, rest)) = token.split_once("--proof-file") else {
            continue;
        };
        let value = rest.strip_prefix('=').unwrap_or(rest);
        if !value.is_empty() {
            let path = value.trim_matches(['\'', '"', ',']);
            named.push(path.to_owned());
            continue;
        }
        if let Some(next) = tokens.next() {
            let path = next.trim_matches(['\'', '"', ',']);
            named.push(path.to_owned());
        }
    }
    named.sort();
    named.dedup();
    Ok(named)
}

/// Every committed kernel is run by the workflow.
#[test]
fn every_committed_kernel_is_named_in_the_workflow() -> Result<()> {
    let repository = repository()?;
    let named = named_proof_files(&repository)?;
    for kernel in committed_kernels(&repository)? {
        ensure!(
            named.contains(&kernel),
            "{kernel} is committed but no step in {WORKFLOW} runs it"
        );
    }
    Ok(())
}

/// Every proof file the workflow names exists.
#[test]
fn every_named_proof_file_exists() -> Result<()> {
    let repository = repository()?;
    for path in named_proof_files(&repository)? {
        let metadata = repository
            .metadata(&path)
            .with_context(|| format!("{WORKFLOW} names {path}, which does not exist"))?;
        ensure!(
            metadata.is_file(),
            "{WORKFLOW} names {path}, which is not a regular file"
        );
    }
    Ok(())
}
