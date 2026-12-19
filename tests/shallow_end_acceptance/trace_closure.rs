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
//! profile directory when the test process carries one. Cargo's coverage runtime
//! may create missing parent directories on the way to that profile directory,
//! so a `mkdir` whose resolved target is one of those ancestors is also
//! permitted; every other write outside the roots still fails the closure.

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use mockable::{DefaultEnv, Env};
use std::path::Path;
use test_support::shallow_end::ShallowEndObservation;
use test_support::syscall_trace::path_io::{Intent, PathAttempt};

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
/// `/proc`. A `mkdir` that creates an ancestor of the coverage profile directory
/// is also permitted because the coverage runtime does that before writing the
/// profile. An unresolved relative path is a violation, so the check fails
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
    let profile_directory = coverage_profile_directory();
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
        if is_coverage_profile_scaffolding(attempt, resolved, profile_directory.as_deref()) {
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

/// Report whether `attempt` is the coverage runtime creating a parent directory
/// on the way to its profile directory.
fn is_coverage_profile_scaffolding(
    attempt: &PathAttempt,
    resolved: &Path,
    profile_directory: Option<&Utf8Path>,
) -> bool {
    if attempt.syscall != "mkdir" {
        return false;
    }
    let Some(directory) = profile_directory else {
        return false;
    };
    directory
        .as_std_path()
        .ancestors()
        .skip(1)
        .any(|ancestor| ancestor == resolved)
}

/// Report whether `path` lies on a platform pseudo-filesystem the closure
/// ignores.
fn is_platform_pseudo_path(path: &Path) -> bool {
    path.starts_with(Path::new("/proc")) || path.starts_with(Path::new("/dev"))
}

#[cfg(test)]
mod tests {
    //! Unit cases for the coverage-profile `mkdir` allowance.

    use super::is_coverage_profile_scaffolding;
    use camino::Utf8Path;
    use rstest::rstest;
    use std::path::{Path, PathBuf};
    use test_support::syscall_trace::path_io::{Intent, PathAttempt};

    /// Build a write-intent attempt with the supplied syscall.
    fn attempt(syscall: &str) -> PathAttempt {
        PathAttempt {
            pid: 1,
            syscall: syscall.to_owned(),
            path: PathBuf::from("/home"),
            resolved: Some(PathBuf::from("/home")),
            intent: Intent::Write,
        }
    }

    #[rstest]
    #[case::home("/home")]
    #[case::home_runner("/home/runner")]
    fn coverage_runtime_may_create_an_ancestor_of_its_profile_directory(#[case] target: &str) {
        let profile = Utf8Path::new("/home/runner/work/netsuke/netsuke/target/llvm-cov-target");
        let call = attempt("mkdir");
        assert!(
            is_coverage_profile_scaffolding(&call, Path::new(target), Some(profile)),
            "mkdir on {target} should be permitted as coverage scaffolding"
        );
    }

    #[rstest]
    #[case::other_syscall("mkdirat", "/home")]
    #[case::unrelated_directory("mkdir", "/tmp/unrelated")]
    #[case::profile_directory_itself(
        "mkdir",
        "/home/runner/work/netsuke/netsuke/target/llvm-cov-target"
    )]
    fn other_writes_are_not_coverage_scaffolding(#[case] syscall: &str, #[case] target: &str) {
        let profile = Utf8Path::new("/home/runner/work/netsuke/netsuke/target/llvm-cov-target");
        let call = attempt(syscall);
        assert!(
            !is_coverage_profile_scaffolding(&call, Path::new(target), Some(profile)),
            "{syscall} on {target} should not be permitted as coverage scaffolding"
        );
    }

    #[test]
    fn absent_profile_directory_permits_no_scaffolding() {
        let call = attempt("mkdir");
        assert!(
            !is_coverage_profile_scaffolding(&call, Path::new("/home"), None),
            "without a profile directory no mkdir should be excused"
        );
    }
}
