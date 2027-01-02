//! Resolve traced paths against tracked working directories and trace evidence.
//!
//! A relative path follows the issuing process's working directory, learned
//! from successful `chdir`/`fchdir` calls, inherited at spawn, and confirmed by
//! `-y` `AT_FDCWD</path>` annotations. A path containing `..` cannot be
//! normalized lexically without following symlinks, so it fails closed unless
//! the trace records the kernel-resolved result path. The same rule applies to
//! absolute paths with `..`.
//!
//! Scope and reuse policy: local to [`super`]'s path reader. Callers treat an
//! unresolved path as a closure violation rather than guessing a location.

use super::super::calls::Call;
use super::super::strings::{decode_escaped, quoted, unquoted};
use super::arguments::{Base, descriptor_directory, split_arguments};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

/// One path and the syscall shape needed to resolve it.
#[derive(Debug, Clone, Copy)]
pub(super) struct PathQuery<'a> {
    /// The process id that issued the call.
    pub(super) pid: u32,
    /// The path text as recorded, which may be relative.
    pub(super) path: &'a str,
    /// The full syscall argument text, used to locate a directory descriptor.
    pub(super) arguments: &'a str,
    /// Whether the call is an `*at` form whose path follows a descriptor.
    pub(super) is_at_call: bool,
    /// The argument segment holding the path, used to find its descriptor.
    pub(super) segment: Option<usize>,
}

/// The resolved path and the directory base it was resolved against.
pub(super) struct Resolution {
    /// The resolved absolute path, or `None` when unresolvable.
    pub(super) path: Option<PathBuf>,
    /// The directory base a relative path used, when known.
    pub(super) base: Option<PathBuf>,
}

/// Track each process's working directory from trace events.
#[derive(Debug, Default)]
pub(super) struct DirectoryTracker {
    /// Latest known working directory keyed by process id; `None` records that
    /// a successful change left the directory unresolved.
    directories: HashMap<u32, Option<PathBuf>>,
    /// Working directory of the traced root command, when supplied.
    initial: Option<PathBuf>,
}

/// Report whether `path` contains a parent-directory component.
fn has_parent_component(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::ParentDir))
}

/// Normalize `.` components without touching the filesystem.
///
/// A path containing `..` is rejected because lexical removal can disagree
/// with the kernel when a preceding component is a symlink. A path without
/// `..` can lose its `.` components safely, and the caller is responsible for
/// passing an absolute path.
fn normalize_path(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || has_parent_component(path) {
        return None;
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        if !matches!(component, Component::CurDir) {
            normalized.push(component.as_os_str());
        }
    }
    Some(normalized)
}

impl DirectoryTracker {
    /// Create a tracker seeded with the traced root's working directory.
    pub(super) fn new(initial: Option<&Path>) -> Self {
        Self {
            directories: HashMap::new(),
            initial: initial.map(Path::to_path_buf),
        }
    }

    /// Update the tracker from one resolved call.
    pub(super) fn observe(&mut self, call: &Call) {
        if let Some(directory) = at_fdcwd_dir(call) {
            self.directories.insert(call.pid, Some(directory));
        }
        match call.name.as_str() {
            "chdir" => self.remember_chdir(call),
            "fchdir" => self.remember_fchdir(call),
            "clone" | "clone3" | "fork" | "vfork" => self.inherit_directory(call),
            _ => {}
        }
    }

    /// Record the directory a successful `chdir` moved its process to.
    ///
    /// A failed `chdir` leaves the kernel's working directory unchanged, and a
    /// successful change whose target cannot be resolved marks the process's
    /// directory unknown so later relative paths fail closed.
    fn remember_chdir(&mut self, call: &Call) {
        if !succeeded(call) {
            return;
        }
        let Some(target) = quoted(&call.arguments).into_iter().next() else {
            self.directories.insert(call.pid, None);
            return;
        };
        let resolved = self.resolve(PathQuery {
            pid: call.pid,
            path: &target,
            arguments: &call.arguments,
            is_at_call: false,
            segment: None,
        });
        self.directories.insert(call.pid, resolved);
    }

    /// Record the directory a successful `fchdir` selected.
    fn remember_fchdir(&mut self, call: &Call) {
        if !succeeded(call) {
            return;
        }
        self.directories.insert(call.pid, descriptor_path(call));
    }

    /// Give a spawned child its parent's directory at spawn time.
    ///
    /// Calls are observed in issue order, so the child's later `chdir` follows
    /// this inheritance even when the parent's spawn resumed after that call.
    fn inherit_directory(&mut self, call: &Call) {
        if let Some(child) = parse_child(call) {
            let inherited = self.tracked_directory(call.pid);
            self.directories.insert(child, inherited);
        }
    }

    /// Resolve `query` against a directory descriptor or the tracked directory.
    ///
    /// An `*at` call names its base explicitly: either `AT_FDCWD` or a
    /// directory descriptor. `-y` annotates a decoded descriptor as `3</tmp>`
    /// or `AT_FDCWD</tmp>`; the argument immediately before the destination
    /// path is the descriptor that governs it. A descriptor with no annotation
    /// has no base the reader can trust, so it fails closed.
    pub(super) fn resolve(&self, query: PathQuery<'_>) -> Option<PathBuf> {
        self.resolve_with_base(query).path
    }

    /// Resolve `query` and retain the directory base used, when known.
    ///
    /// The base lets a closure identify a failed probe anchored in a pseudo
    /// filesystem even when its trailing `..` cannot be resolved soundly.
    pub(super) fn resolve_with_base(&self, query: PathQuery<'_>) -> Resolution {
        let rendered = Path::new(query.path);
        if rendered.is_absolute() {
            return Resolution {
                path: normalize_path(rendered),
                base: None,
            };
        }
        let base = if query.is_at_call {
            self.at_call_base(query)
        } else {
            self.tracked_directory(query.pid)
        };
        let path = if has_parent_component(rendered) {
            None
        } else {
            base.as_ref()
                .filter(|directory| directory.is_absolute() && !has_parent_component(directory))
                .and_then(|directory| normalize_path(&directory.join(rendered)))
        };
        Resolution { path, base }
    }

    /// Return the base directory an `*at` call's descriptor names.
    fn at_call_base(&self, query: PathQuery<'_>) -> Option<PathBuf> {
        let segments = split_arguments(query.arguments);
        let index = query.segment?;
        let descriptor = segments.get(index.checked_sub(1)?)?;
        match descriptor_directory(descriptor.trim())? {
            Base::Directory(found) | Base::Current(Some(found)) => Some(found),
            Base::Current(None) => self.tracked_directory(query.pid),
        }
    }

    /// Return the process's tracked directory, falling back to the seeded root.
    fn tracked_directory(&self, pid: u32) -> Option<PathBuf> {
        self.directories
            .get(&pid)
            .map_or_else(|| self.initial.clone(), Clone::clone)
    }
}

/// Report whether a call returned success.
fn succeeded(call: &Call) -> bool {
    call.result.as_deref() == Some("0")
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
        return None;
    }
    normalize_path(Path::new(&decode_escaped(directory)))
}

/// Read the path a `fchdir` descriptor annotation names, as `-y` writes it.
fn descriptor_path(call: &Call) -> Option<PathBuf> {
    let (_, rest) = call.arguments.split_once('<')?;
    let (path, _) = rest.split_once('>')?;
    normalize_path(Path::new(&decode_escaped(path)))
}

/// Read the resolved path a file descriptor result annotation carries.
///
/// A successful open returns `3</work/out.txt>`; the annotation comes from the
/// kernel's descriptor table and is therefore trustworthy even when the path
/// text used `..` or a symlink. Error results and non-descriptor results yield
/// `None`.
pub(super) fn result_annotation(call: &Call) -> Option<PathBuf> {
    let result = call.result.as_deref()?;
    let (descriptor, rest) = result.split_once('<')?;
    if descriptor.trim().parse::<u32>().is_err() {
        return None;
    }
    let (raw_path, _) = rest.split_once('>')?;
    let resolved = raw_path.strip_suffix(" (deleted)").unwrap_or(raw_path);
    normalize_path(Path::new(&decode_escaped(resolved)))
}
