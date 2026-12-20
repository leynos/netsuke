//! Read structured path attempts and working-directory changes from a trace.
//!
//! Unlike the attempt reader in [`crate::syscall_trace`], which reports the
//! *fact* that a syscall changed a path, this reader reports the resolved path
//! itself so a caller can decide whether it lay inside or outside a tree. The
//! distinction matters for a closure assertion: a build may legitimately write
//! its own outputs while a write anywhere else is the finding.
//!
//! A relative path is resolved against the issuing process's working directory.
//! That directory is learned from successful `chdir`/`fchdir` calls, inheritance
//! from a spawning parent, and the `-y` decoded `AT_FDCWD</path>` annotation
//! that strace prints on every `*at` call. When a path still cannot be resolved
//! unambiguously — a relative path whose process never recorded a directory, or
//! a path whose `..` cannot be resolved from trace evidence — the attempt is
//! reported as unresolved and the caller is expected to fail closed rather than
//! guess. Rename calls report both the source and destination they mutate.

mod arguments;
mod resolver;

use self::arguments::split_arguments;
use self::resolver::{DirectoryTracker, PathQuery, Resolution, result_annotation};
use super::calls::{self, Call};
use super::strings::{quoted, unquoted};
use std::path::{Path, PathBuf};

/// What a path attempt asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Read the path.
    Read,
    /// Write, create, remove, rename, or otherwise change the path.
    Write,
}

/// One path a traced run touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathAttempt {
    /// The process id that issued the call.
    pub pid: u32,
    /// The syscall name, such as `openat` or `rename`.
    pub syscall: String,
    /// The path as it was passed, which may be relative.
    pub path: PathBuf,
    /// The path resolved against the issuing process's working directory, or
    /// `None` when it could not be resolved unambiguously.
    pub resolved: Option<PathBuf>,
    /// The directory base a relative path was resolved against, when known.
    pub base: Option<PathBuf>,
    /// Whether the call asked to read or to write.
    pub intent: Intent,
}

/// Read every path attempt in a trace, in trace order.
///
/// Calls split across an `<unfinished ...>` line and a resumed line are paired
/// before this reader sees them, so a write issued by one process while another
/// was logging is still reported. A rename reports both endpoints, source
/// before destination.
///
/// # Examples
///
/// ```
/// # #[cfg(unix)]
/// # {
/// use test_support::syscall_trace::path_io::{Intent, attempts};
///
/// let log = concat!(
///     "1 chdir(\"/work\") = 0\n",
///     "1 openat(AT_FDCWD, \"out.txt\", O_WRONLY|O_CREAT, 0666) = 3\n",
/// );
/// let found = attempts(log);
/// assert_eq!(found[0].resolved.as_deref(), Some(std::path::Path::new("/work/out.txt")));
/// assert_eq!(found[0].intent, Intent::Write);
/// # }
/// ```
#[must_use]
pub fn attempts(log: &str) -> Vec<PathAttempt> {
    attempts_from(log, None)
}

/// Read every path attempt in a trace, seeding the traced root's directory.
///
/// The traced command starts in `initial_directory`, and every process it
/// spawns inherits that directory until it changes it. Passing it lets a
/// relative path in a process that has not issued an `AT_FDCWD`-annotated call
/// resolve to the right location instead of remaining ambiguous.
#[must_use]
pub fn attempts_from(log: &str, initial_directory: Option<&Path>) -> Vec<PathAttempt> {
    let mut directories = DirectoryTracker::new(initial_directory);
    let mut found = Vec::new();
    for call in calls::resolve(log) {
        directories.observe(&call);
        if is_directory_change(&call) {
            continue;
        }
        found.extend(read_call(&directories, &call));
    }
    found
}

/// Report whether `call` changes a process's working directory.
fn is_directory_change(call: &Call) -> bool {
    matches!(call.name.as_str(), "chdir" | "fchdir")
}

/// One path operand of a call and the argument segment that held it.
struct Operand {
    /// The path text as recorded.
    path: String,
    /// The argument segment index, used to find an `*at` directory descriptor.
    segment: Option<usize>,
}

/// Return the paths a call acts on as write or read operands.
///
/// Renames mutate both their source and destination, so both are returned in
/// call order. Link and symlink calls only mutate their final path; a symlink's
/// target text is not a second mutated path.
fn call_operands(call: &Call) -> Vec<Operand> {
    let segments = split_arguments(&call.arguments);
    if RENAME_SYSCALLS.contains(&call.name.as_str()) {
        return quoted_segments(&segments).into_iter().take(2).collect();
    }
    let strings = quoted(&call.arguments);
    let selected = if DESTINATION_ONLY_SYSCALLS.contains(&call.name.as_str()) {
        strings
            .last()
            .map(|path| locate_operand(&segments, path, true))
    } else {
        strings
            .first()
            .map(|path| locate_operand(&segments, path, false))
    };
    selected.into_iter().collect()
}

/// Return each argument segment that starts with a quoted path, in order.
fn quoted_segments(segments: &[String]) -> Vec<Operand> {
    segments
        .iter()
        .enumerate()
        .filter_map(|(index, segment)| {
            quoted(segment).into_iter().next().map(|path| Operand {
                path,
                segment: Some(index),
            })
        })
        .collect()
}

/// Find the segment holding `path`, choosing the first or last occurrence.
fn locate_operand(segments: &[String], path: &str, take_last: bool) -> Operand {
    let mut matching = segments
        .iter()
        .enumerate()
        .filter(|(_, segment)| quoted(segment).iter().any(|value| value == path))
        .map(|(index, _)| index);
    let segment = if take_last {
        matching.next_back()
    } else {
        matching.next()
    };
    Operand {
        path: path.to_owned(),
        segment,
    }
}

/// Read one resolved call as one or more path attempts, when it carries paths.
fn read_call(directories: &DirectoryTracker, call: &Call) -> Vec<PathAttempt> {
    let Some(intent) = intent_of(call) else {
        return Vec::new();
    };
    let operands = call_operands(call);
    let is_at_call = AT_SYSCALLS.contains(&call.name.as_str());
    let annotation = if operands.len() == 1 {
        result_annotation(call)
    } else {
        None
    };
    operands
        .into_iter()
        .map(|operand| {
            let resolution = annotation.clone().map_or_else(
                || {
                    directories.resolve_with_base(PathQuery {
                        pid: call.pid,
                        path: &operand.path,
                        arguments: &call.arguments,
                        is_at_call,
                        segment: operand.segment,
                    })
                },
                |path| Resolution {
                    path: Some(path),
                    base: None,
                },
            );
            PathAttempt {
                pid: call.pid,
                syscall: call.name.clone(),
                path: PathBuf::from(operand.path),
                resolved: resolution.path,
                base: resolution.base,
                intent,
            }
        })
        .collect()
}

/// Calls that mutate both of their path arguments.
const RENAME_SYSCALLS: [&str; 3] = ["rename", "renameat", "renameat2"];

/// Calls whose earlier quoted argument is a target or source, not a mutation.
const DESTINATION_ONLY_SYSCALLS: [&str; 4] = ["link", "symlink", "linkat", "symlinkat"];

/// Calls whose path is preceded by a possibly-decoded directory descriptor.
const AT_SYSCALLS: [&str; 17] = [
    "openat",
    "openat2",
    "mkdirat",
    "unlinkat",
    "fchmodat",
    "fchownat",
    "utimensat",
    "futimesat",
    "newfstatat",
    "statx",
    "readlinkat",
    "symlinkat",
    "linkat",
    "mknodat",
    "execveat",
    "renameat",
    "renameat2",
];

/// Return whether the call reads or writes the path it names.
fn intent_of(call: &Call) -> Option<Intent> {
    let name = call.name.as_str();
    if WRITE_SYSCALLS.contains(&name) {
        return Some(Intent::Write);
    }
    if READ_SYSCALLS.contains(&name) {
        return Some(Intent::Read);
    }
    if OPEN_SYSCALLS.contains(&name) {
        return Some(open_intent(call));
    }
    None
}

/// Return the intent of an open call from its flag text.
fn open_intent(call: &Call) -> Intent {
    let flags = unquoted(&call.arguments);
    if WRITE_FLAGS.iter().any(|flag| flags.contains(flag)) {
        Intent::Write
    } else {
        Intent::Read
    }
}

/// Opens, whose intent depends on their flags rather than on the call name.
const OPEN_SYSCALLS: [&str; 3] = ["open", "openat", "openat2"];

/// Read-only path calls.
const READ_SYSCALLS: [&str; 7] = [
    "stat",
    "lstat",
    "access",
    "readlink",
    "readlinkat",
    "statx",
    "newfstatat",
];

/// Calls that create, remove, rename, or otherwise change a path.
const WRITE_SYSCALLS: [&str; 29] = [
    "creat",
    "mkdir",
    "mkdirat",
    "unlink",
    "unlinkat",
    "rmdir",
    "rename",
    "renameat",
    "renameat2",
    "link",
    "linkat",
    "symlink",
    "symlinkat",
    "mknod",
    "mknodat",
    "truncate",
    "chmod",
    "fchmodat",
    "chown",
    "lchown",
    "fchownat",
    "utime",
    "utimes",
    "futimesat",
    "utimensat",
    "setxattr",
    "lsetxattr",
    "removexattr",
    "lremovexattr",
];

/// Open flags that ask for the path to be written.
const WRITE_FLAGS: [&str; 5] = ["O_WRONLY", "O_RDWR", "O_CREAT", "O_TRUNC", "O_APPEND"];

#[cfg(test)]
mod tests;
