//! Read structured path attempts and working-directory changes from a trace.
//!
//! Unlike the attempt reader in [`crate::syscall_trace`], which reports the
//! *fact* that a syscall changed a path, this reader reports the resolved path
//! itself so a caller can decide whether it lay inside or outside a tree. The
//! distinction matters for a closure assertion: a build may legitimately write
//! its own outputs while a write anywhere else is the finding.
//!
//! A relative path is resolved against the issuing process's working directory.
//! That directory is learned from three sources: `chdir`/`fchdir` calls,
//! inheritance from a spawning parent, and the `-y` decoded `AT_FDCWD</path>`
//! annotation that strace prints on every `*at` call. When a path still cannot
//! be resolved unambiguously — a relative path whose process never recorded a
//! directory — the attempt is reported as unresolved and the caller is expected
//! to fail closed rather than guess.

mod arguments;

use self::arguments::{Base, descriptor_directory, destination_argument, split_arguments};
use super::calls::{self, Call};
use super::strings::{quoted, unquoted};
use std::collections::HashMap;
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
    /// Whether the call asked to read or to write.
    pub intent: Intent,
}

/// Read every path attempt in a trace, in trace order.
///
/// Calls split across an `<unfinished ...>` line and a resumed line are paired
/// before this reader sees them, so a write issued by one process while another
/// was logging is still reported.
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
    let mut directories = DirectoryTracker {
        initial: initial_directory.map(Path::to_path_buf),
        ..DirectoryTracker::default()
    };
    let mut found = Vec::new();
    for call in calls::resolve(log) {
        directories.observe(&call);
        if is_directory_change(&call) {
            continue;
        }
        if let Some(attempt) = read_call(&directories, &call) {
            found.push(attempt);
        }
    }
    found
}

/// Report whether `call` changes a process's working directory.
fn is_directory_change(call: &Call) -> bool {
    matches!(call.name.as_str(), "chdir" | "fchdir")
}

/// One path and the syscall shape needed to resolve it.
#[derive(Debug, Clone, Copy)]
struct PathQuery<'a> {
    /// The process id that issued the call.
    pid: u32,
    /// The path text as recorded, which may be relative.
    path: &'a str,
    /// The full syscall argument text, used to locate a directory descriptor.
    arguments: &'a str,
    /// Whether the call is an `*at` form whose path follows a descriptor.
    is_at_call: bool,
    /// Whether the destination is the last matching quoted path.
    take_last_destination: bool,
}

/// Track each process's working directory from trace events.
#[derive(Debug, Default)]
struct DirectoryTracker {
    /// Latest known working directory keyed by process id.
    directories: HashMap<u32, PathBuf>,
    /// Working directory of the traced root command, when supplied.
    initial: Option<PathBuf>,
}

/// Normalize `.` and `..` components lexically without touching the filesystem.
///
/// A path that does not exist yet cannot be canonicalized, but `/workspace/../x`
/// must not pass a lexical `starts_with("/workspace")` closure check. Removing
/// dot components before the containment check closes that gap. The caller is
/// responsible for passing an absolute path.
fn normalize_path(path: &Path) -> PathBuf {
    if !path.is_absolute() {
        return path.to_path_buf();
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

impl DirectoryTracker {
    /// Update the tracker from one resolved call.
    fn observe(&mut self, call: &Call) {
        if let Some(directory) = at_fdcwd_dir(call) {
            self.directories.insert(call.pid, directory);
        }
        match call.name.as_str() {
            "chdir" => self.remember_change(call),
            "fchdir" => {
                if let Some(decoded) = descriptor_path(call) {
                    self.directories.insert(call.pid, PathBuf::from(decoded));
                }
            }
            "clone" | "clone3" | "fork" | "vfork" => {
                if let Some(child) = parse_child(call)
                    && let Some(directory) = self.directories.get(&call.pid).cloned()
                {
                    self.directories.insert(child, directory);
                }
            }
            _ => {}
        }
    }

    /// Record the directory a `chdir` call moved its process to.
    fn remember_change(&mut self, call: &Call) {
        let Some(target) = quoted(&call.arguments).into_iter().next() else {
            return;
        };
        let query = PathQuery {
            pid: call.pid,
            path: &target,
            arguments: &call.arguments,
            is_at_call: false,
            take_last_destination: false,
        };
        if let Some(changed) = self.resolve(query) {
            self.directories.insert(call.pid, changed);
        }
    }

    /// Resolve `query` against a directory descriptor annotation or the
    /// tracked directory of its process.
    ///
    /// An `*at` call names its base explicitly: either `AT_FDCWD` or a
    /// directory descriptor. `-y` annotates a decoded descriptor as
    /// `3</tmp>` or `AT_FDCWD</tmp>`; the argument immediately before the
    /// destination path is the descriptor that governs it. A descriptor with
    /// no annotation has no base the reader can trust, so it fails closed
    /// rather than falling back to the cwd.
    fn resolve(&self, query: PathQuery<'_>) -> Option<PathBuf> {
        let rendered = PathBuf::from(query.path);
        if rendered.is_absolute() {
            return Some(normalize_path(&rendered));
        }
        let base = if query.is_at_call {
            let segments = split_arguments(query.arguments);
            let destination =
                destination_argument(&segments, rendered.as_os_str(), query.take_last_destination)?;
            let descriptor = destination
                .checked_sub(1)
                .and_then(|index| segments.get(index))?;
            match descriptor_directory(descriptor.trim()) {
                Some(Base::Directory(found) | Base::Current(Some(found))) => Some(found),
                Some(Base::Current(None)) => self.tracked_directory(query.pid),
                None => None,
            }
        } else {
            self.tracked_directory(query.pid)
        };
        base.map(|directory| normalize_path(&directory.join(&rendered)))
    }

    /// Return the process's tracked directory, falling back to the seeded root.
    fn tracked_directory(&self, pid: u32) -> Option<PathBuf> {
        self.directories
            .get(&pid)
            .cloned()
            .or_else(|| self.initial.clone())
    }
}

/// Parse a spawn call's returned child process id.
fn parse_child(call: &Call) -> Option<u32> {
    call.result
        .as_deref()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Read the directory a `-y` decoded `AT_FDCWD</path>` annotation names.
///
/// The annotation sits outside every quoted run; normalizing the outer text
/// through [`unquoted`] keeps a quoted path that happens to contain the token
/// from being mistaken for a directory annotation.
fn at_fdcwd_dir(call: &Call) -> Option<PathBuf> {
    let outside = unquoted(&call.arguments);
    let (_, after) = outside.split_once("AT_FDCWD<")?;
    let (directory, _) = after.split_once('>')?;
    if directory.is_empty() {
        None
    } else {
        Some(PathBuf::from(directory))
    }
}

/// Read the path a descriptor annotation names, as `-y` writes `3</tmp>`.
fn descriptor_path(call: &Call) -> Option<&str> {
    let (_, rest) = call.arguments.split_once('<')?;
    rest.split_once('>').map(|(path, _)| path)
}

/// Read one resolved call as a path attempt, when it carries a path.
fn read_call(directories: &DirectoryTracker, call: &Call) -> Option<PathAttempt> {
    let intent = intent_of(call)?;
    let path = path_of(call)?;
    let is_at_call = AT_SYSCALLS.contains(&call.name.as_str());
    let take_last_destination = TWO_PATH_SYSCALLS.contains(&call.name.as_str());
    let resolved = directories.resolve(PathQuery {
        pid: call.pid,
        path: &path,
        arguments: &call.arguments,
        is_at_call,
        take_last_destination,
    });
    Some(PathAttempt {
        pid: call.pid,
        syscall: call.name.clone(),
        resolved,
        path: PathBuf::from(path),
        intent,
    })
}

/// Return the path a call acts on, as it was written.
///
/// Calls whose destination is their second path argument — `rename`, `link`,
/// `symlink` and their `*at` forms — report that destination, which is the end
/// a closure assertion cares about. `execveat`'s path is its first quoted run,
/// because the argument vector follows it. All other calls name one path.
fn path_of(call: &Call) -> Option<String> {
    let mut strings = quoted(&call.arguments);
    if TWO_PATH_SYSCALLS.contains(&call.name.as_str()) {
        strings.pop()
    } else {
        strings.into_iter().next()
    }
}

/// Calls whose destination is their second path argument.
const TWO_PATH_SYSCALLS: [&str; 7] = [
    "rename",
    "link",
    "symlink",
    "renameat",
    "renameat2",
    "linkat",
    "symlinkat",
];

/// Calls whose path is preceded by a possibly-decoded directory descriptor.
const AT_SYSCALLS: [&str; 15] = [
    "openat",
    "openat2",
    "mkdirat",
    "unlinkat",
    "fchmodat",
    "fchownat",
    "utimensat",
    "newfstatat",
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
const READ_SYSCALLS: [&str; 6] = ["stat", "lstat", "access", "readlink", "statx", "newfstatat"];

/// Calls that create, remove, rename, or otherwise change a path.
const WRITE_SYSCALLS: [&str; 22] = [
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
    "utimensat",
];

/// Open flags that ask for the path to be written.
const WRITE_FLAGS: [&str; 5] = ["O_WRONLY", "O_RDWR", "O_CREAT", "O_TRUNC", "O_APPEND"];

#[cfg(test)]
mod tests;
