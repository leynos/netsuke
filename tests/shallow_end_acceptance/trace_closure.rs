//! Assert a traced run wrote only where its declared closure permits.
//!
//! The tree snapshot sees a write only if its result is still on disk. The
//! kernel trace sees the write as it happened, including a file created and
//! deleted again, so the trace tier's closure is checked from the resolved
//! write-intent paths. A path that could not be resolved fails closed: an
//! ambiguous write is treated as a violation rather than excused.
//!
//! Scope and reuse policy: local to the shallow-end acceptance crate. The
//! permitted roots are the workspace, the private `TMPDIR`, and the coverage
//! profile directory when the test process carries one.

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use mockable::{DefaultEnv, Env};
use std::path::Path;
use test_support::shallow_end::ShallowEndObservation;
use test_support::syscall_trace::path_io::Intent;

/// Return the roots a traced write may resolve under.
///
/// The workspace and its private `TMPDIR` are always permitted. When Cargo's
/// coverage lane supplied a concrete `LLVM_PROFILE_FILE`, its directory is
/// added because the child forwards the variable so its coverage is collected.
#[must_use]
pub fn allowed_write_roots(workspace: &Utf8Path, tmp: &Utf8Path) -> Vec<Utf8PathBuf> {
    let mut roots = vec![workspace.to_owned(), tmp.to_owned()];
    if let Some(parent) = coverage_profile_directory() {
        roots.push(parent);
    }
    roots
}

/// Return the coverage profile directory when Cargo's lane supplied one.
fn coverage_profile_directory() -> Option<Utf8PathBuf> {
    let profile = DefaultEnv.os_string("LLVM_PROFILE_FILE")?;
    let parent = Path::new(&profile).parent()?;
    if parent.as_os_str().is_empty() {
        return None;
    }
    Utf8PathBuf::from_path_buf(parent.to_path_buf()).ok()
}

/// Assert every write-intent path in the trace resolved under `allowed_roots`.
///
/// Reads, `/proc` and `/dev/*` are ignored: they are not filesystem writes the
/// closure is about, and Netsuke itself issues a failing `renameat` against
/// `/proc`. An unresolved relative path is a violation, so the check fails
/// closed rather than guessing a working directory.
///
/// # Errors
///
/// Returns an error naming the first write outside the permitted roots, or an
/// unresolved write-intent path.
pub fn assert_trace_write_closure(
    observation: &ShallowEndObservation,
    allowed_roots: &[Utf8PathBuf],
) -> Result<()> {
    let Some(trace) = &observation.trace else {
        return Ok(());
    };
    for attempt in &trace.paths {
        if attempt.intent != Intent::Write {
            continue;
        }
        let resolved = attempt.resolved.as_deref().with_context(|| {
            format!(
                "the write-intent {} of {:?} could not be resolved; ambiguous paths fail closed",
                attempt.syscall, attempt.path
            )
        })?;
        if is_platform_pseudo_path(resolved) {
            continue;
        }
        ensure!(
            allowed_roots
                .iter()
                .any(|root| resolved.starts_with(root.as_std_path())),
            "the write-intent {} resolved to {}, outside the permitted roots {allowed_roots:?}",
            attempt.syscall,
            resolved.display()
        );
    }
    Ok(())
}

/// Report whether `path` lies on a platform pseudo-filesystem the closure
/// ignores.
fn is_platform_pseudo_path(path: &Path) -> bool {
    path.starts_with(Path::new("/proc")) || path.starts_with(Path::new("/dev"))
}
