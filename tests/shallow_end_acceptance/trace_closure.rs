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
use std::path::{Component, Path};
use test_support::shallow_end::ShallowEndObservation;
use test_support::syscall_trace::DEVICE_PATHS;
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
/// Reads, `/proc`, and the exact character devices `/dev/null`, `/dev/tty`
/// and `/dev/full` are ignored: they are not filesystem writes the closure is
/// about, and Netsuke itself issues a failing `renameat` against `/proc` whose
/// dot-only source `../.` is anchored in that pseudo path. A write elsewhere
/// under `/dev`, such as `/dev/shm`, is not exempt. A `mkdir` that creates an
/// ancestor of the coverage profile directory is also permitted because the
/// coverage runtime does that before writing the profile. An unresolved
/// relative path is a violation, so the check fails closed rather than guessing
/// a working directory.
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
        if attempt.intent != Intent::Write || is_pseudo_rename_probe(attempt) {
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

/// Report whether `attempt` is a dot-only rename probe anchored in a pseudo
/// path.
///
/// Netsuke probes `/proc` with a failing
/// `renameat(fd</proc>, "../.", fd</proc>, ".")`. The source's `..` cannot be
/// resolved soundly, but the probe is not an outside write; ignoring it matches
/// the pseudo-path exemption for the resolved destination. Requiring only `.`
/// and `..` components avoids excusing a rename that escapes a pseudo anchor
/// to a named outside path.
fn is_pseudo_rename_probe(attempt: &PathAttempt) -> bool {
    let is_rename = matches!(
        attempt.syscall.as_str(),
        "rename" | "renameat" | "renameat2"
    );
    let is_dot_only = !attempt.path.as_os_str().is_empty()
        && attempt
            .path
            .components()
            .all(|component| matches!(component, Component::CurDir | Component::ParentDir));
    is_rename && is_dot_only && attempt.base.as_deref().is_some_and(is_platform_pseudo_path)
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

/// Report whether `path` is a pseudo-path the closure ignores.
///
/// Only `/proc` and the exact character-device paths are exempt; matching by a
/// `/dev` prefix would excuse writable filesystems such as `/dev/shm`.
fn is_platform_pseudo_path(path: &Path) -> bool {
    path.starts_with(Path::new("/proc"))
        || path
            .to_str()
            .is_some_and(|text| DEVICE_PATHS.contains(&text))
}

#[cfg(test)]
mod tests {
    //! Unit cases for the coverage-profile `mkdir` allowance, pseudo-path
    //! exemptions, and closure-level write checks.

    use super::{
        assert_trace_write_closure, is_coverage_profile_scaffolding, is_platform_pseudo_path,
    };
    use camino::{Utf8Path, Utf8PathBuf};
    use rstest::rstest;
    use std::collections::BTreeMap;
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::ExitStatus;
    use test_support::shallow_end::{ShallowEndObservation, TraceFindings, TreeDelta};
    use test_support::syscall_trace::execve::ProcessTree;
    use test_support::syscall_trace::path_io::{Intent, PathAttempt};

    /// Build a write-intent attempt with the supplied syscall.
    fn attempt(syscall: &str) -> PathAttempt {
        PathAttempt {
            pid: 1,
            syscall: syscall.to_owned(),
            path: PathBuf::from("/home"),
            resolved: Some(PathBuf::from("/home")),
            base: None,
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

    #[rstest]
    #[case::proc("/proc/self/status", true)]
    #[case::null("/dev/null", true)]
    #[case::tty("/dev/tty", true)]
    #[case::full("/dev/full", true)]
    #[case::shm("/dev/shm/netsuke-state", false)]
    #[case::device_lookalike("/dev/null.log", false)]
    fn platform_pseudo_paths_are_exempt_only_exactly(#[case] path: &str, #[case] expected: bool) {
        let actual = is_platform_pseudo_path(Path::new(path));
        assert_eq!(
            actual, expected,
            "{path:?} should have pseudo-path status {expected}, got {actual}"
        );
    }

    #[rstest]
    #[case::proc_dots("renameat", "../.", Some("/proc"), true)]
    #[case::proc_pid_fd_dots("renameat", "../.", Some("/proc/7/fd"), true)]
    #[case::named_escape("renameat", "../outside", Some("/proc"), false)]
    #[case::normal_base("renameat", "../.", Some("/work"), false)]
    #[case::other_syscall("unlink", "../.", Some("/proc"), false)]
    fn pseudo_rename_probes_are_ignored_only_for_dot_only_pseudo_anchors(
        #[case] syscall: &str,
        #[case] path: &str,
        #[case] base: Option<&str>,
        #[case] expected: bool,
    ) {
        let mut call = attempt(syscall);
        call.path = PathBuf::from(path);
        call.base = base.map(PathBuf::from);
        let actual = super::is_pseudo_rename_probe(&call);
        assert_eq!(
            actual, expected,
            "{syscall} of {path:?} under {base:?} should have probe status {expected}, got {actual}"
        );
    }

    /// Build an observation carrying one write attempt for the closure.
    fn observation_with_write(path: &str) -> ShallowEndObservation {
        let write_attempt = PathAttempt {
            pid: 1,
            syscall: "openat".to_owned(),
            path: PathBuf::from(path),
            resolved: Some(PathBuf::from(path)),
            base: None,
            intent: Intent::Write,
        };
        ShallowEndObservation {
            status: ExitStatus::from_raw(0),
            stdout: String::new(),
            stderr: String::new(),
            ninja: Vec::new(),
            delta: TreeDelta {
                root: Utf8PathBuf::from("/workspace"),
                added: BTreeMap::new(),
                modified: BTreeMap::new(),
                removed: Vec::new(),
            },
            other_trees: Vec::new(),
            proxy_requests: 0,
            proxy_request_lines: Vec::new(),
            proxy_port: 0,
            trace: Some(TraceFindings {
                programs: Vec::new(),
                tree: ProcessTree::default(),
                paths: vec![write_attempt],
                network: Vec::new(),
                attempt_findings: Vec::new(),
            }),
        }
    }

    #[test]
    fn closure_rejects_a_write_to_dev_shm() {
        let observation = observation_with_write("/dev/shm/netsuke-state");
        let roots = [
            Utf8PathBuf::from("/workspace"),
            Utf8PathBuf::from("/tmp/fixture"),
        ];
        let error = assert_trace_write_closure(&observation, &roots)
            .expect_err("a write to /dev/shm/netsuke-state must fail the trace write closure");
        let message = error.to_string();
        assert!(
            message.contains("/dev/shm/netsuke-state") && message.contains("permitted roots"),
            "the failure should name the /dev/shm write and permitted roots, got {message}"
        );
    }

    #[test]
    fn closure_accepts_a_write_to_an_exact_character_device() {
        let observation = observation_with_write("/dev/null");
        let roots = [Utf8PathBuf::from("/workspace")];
        assert_trace_write_closure(&observation, &roots)
            .expect("a write to the exact /dev/null character device is exempt");
    }
}
