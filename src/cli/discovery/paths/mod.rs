//! Path comparison helpers and candidate derivation for configuration discovery.
//!
//! `OrthoConfig` derives its own candidate list, but that order places every
//! system location above the home fallbacks, so a valid system file can
//! outrank the user's own configuration. This module supplies what a
//! Netsuke-owned user pass needs to run first: the ordered user-scope
//! candidates, and the base directories each one resolves beneath.
//!
//! Two rules keep the derivation independent of process state. A base variable
//! that is empty, or that is not absolute, reads as unset, because a relative
//! value would resolve against the working directory or, on Windows, the
//! current drive. And a candidate the loader reports as absent is probed
//! through a directory capability, so a symbolic link whose target is missing
//! is distinguished from a file that is not installed and fails closed.
//!
//! `crate::cli::discovery::layers::user_candidate` is the only consumer. Its
//! user pass reads [`user_scope_candidates`]; its fallback hands the
//! dependency's scan a [`SanitisedUserBases`] view and `ortho_config` then
//! performs that later discovery pass, which runs only when no user candidate
//! exists. The project pass uses [`project_scope_file`], and discovery's
//! identity comparisons resolve paths through a [`PathNormalizer`], so every
//! helper here answers one of those callers rather than being a general-purpose
//! utility.
//!
//! The [`sanitised`] submodule owns the environment view and the base predicate
//! it shares with the derivation. The presence probe behind the fail-closed
//! rule lives beside the `CandidateProbe` trait in the consumer's `probe`
//! submodule, because it answers that pass's rejection rule rather than path
//! derivation.

use ortho_config::EnvSource;
use std::io;
use std::path::{Path, PathBuf};

pub(super) mod sanitised;

use sanitised::is_usable_base;

pub(super) use sanitised::SanitisedUserBases;

/// Application directory name used beneath every configuration base.
const APP_DIR: &str = "netsuke";

/// Nested configuration file name, matching `OrthoConfig`'s default.
const CONFIG_FILE_NAME: &str = "config.toml";

/// Base-level dotfile name, matching `OrthoConfig`'s default.
const DOTFILE_NAME: &str = ".netsuke.toml";

/// Return the expected project file, or `None` without a working directory.
pub(super) fn project_scope_file(directory: Option<&Path>) -> Option<PathBuf> {
    let root = directory
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())?;
    Some(root.join(".netsuke.toml"))
}

/// Collect the user-scope configuration candidates in preference order.
///
/// `OrthoConfig` 0.12.0 interleaves `XDG_CONFIG_DIRS` — a system scope — between
/// the `XDG_CONFIG_HOME` and home user candidates, and its walk stops at the
/// first file that loads. A valid system file therefore hides the user's own
/// configuration, including the environment and fetch restrictions it carries.
/// Netsuke derives this user pass itself: it mirrors the dependency's user
/// subset in the same order and omits every system location.
///
/// The order is `XDG_CONFIG_HOME`, `APPDATA`, `LOCALAPPDATA`, then the home
/// `.config` tree followed by the home dotfile. Each base contributes its
/// nested `netsuke/config.toml` before its `.netsuke.toml`.
///
/// # Examples
///
/// With only `HOME` set, the three home candidates are produced in order:
///
/// ```ignore
/// let mut env = MapEnv::new();
/// env.insert("HOME", "/home/user");
/// assert_eq!(
///     user_scope_candidates(&env),
///     [
///         PathBuf::from("/home/user/.config/netsuke/config.toml"),
///         PathBuf::from("/home/user/.config/.netsuke.toml"),
///         PathBuf::from("/home/user/.netsuke.toml"),
///     ]
/// );
/// ```
pub(super) fn user_scope_candidates(env_source: &dyn EnvSource) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(base) = absolute_base(env_source, "XDG_CONFIG_HOME") {
        push_base_candidates(&mut candidates, &base);
    }
    for key in ["APPDATA", "LOCALAPPDATA"] {
        if let Some(base) = absolute_base(env_source, key) {
            push_base_candidates(&mut candidates, &base);
        }
    }
    if let Some(home) = resolve_home(env_source) {
        push_base_candidates(&mut candidates, &home.join(".config"));
        candidates.push(home.join(DOTFILE_NAME));
    }
    candidates
}

/// Append a base's nested configuration file and dotfile in that order.
fn push_base_candidates(candidates: &mut Vec<PathBuf>, base: &Path) {
    candidates.push(base.join(APP_DIR).join(CONFIG_FILE_NAME));
    candidates.push(base.join(DOTFILE_NAME));
}

/// Read `key` as an absolute base directory, treating anything else as unset.
///
/// An empty or relative value joined with a file name yields a
/// working-directory relative candidate, which would load configuration from
/// wherever the tool happened to be run rather than from a user location. Such a
/// file would then be merged with operator authority, so the value is ignored
/// and the next base is tried, exactly as for an empty value.
///
/// [`is_usable_base`] is the shared predicate, and it compares `is_absolute()`
/// rather than `has_root()`: a Windows value such as `\config` is rooted but
/// names no drive, so it would resolve on whichever drive the process runs
/// from.
fn absolute_base(env_source: &dyn EnvSource, key: &str) -> Option<PathBuf> {
    env_source
        .get(key)
        .filter(|value| is_usable_base(value))
        .map(PathBuf::from)
}

/// Resolve the home directory from the injected environment.
///
/// `HOME` outranks `USERPROFILE`, and an empty, relative, or drive-relative
/// value counts as unset so a populated `USERPROFILE` stays reachable. The environment source's own
/// `home_fallback` is deliberately not consulted: Netsuke injects a closed set
/// of documented variables, and a platform lookup would make the candidate list
/// depend on the host rather than on the environment Netsuke was given.
fn resolve_home(env_source: &dyn EnvSource) -> Option<PathBuf> {
    absolute_base(env_source, "HOME").or_else(|| absolute_base(env_source, "USERPROFILE"))
}

/// Resolves a path to the canonical form used for layer comparison.
///
/// This is the seam through which discovery reaches the filesystem, so tests can
/// force a resolution failure without depending on the ambient environment.
pub(super) trait PathNormalizer {
    /// Resolve `path`, propagating any I/O error to the caller.
    fn normalize(&self, path: &Path) -> io::Result<PathBuf>;

    /// Report whether `path` names an existing filesystem entry.
    ///
    /// Callers use this only to decide what an *unresolvable* path means, so the
    /// query stays on this seam rather than reaching for `Path::exists`. That
    /// inherent method collapses every I/O error into `false`, which would let
    /// an unreadable directory entry masquerade as an absent file; reporting the
    /// error instead keeps that distinction available to the caller.
    fn exists(&self, path: &Path) -> io::Result<bool>;
}

/// Production normalizer that exactly mirrors `OrthoConfig`'s canonical paths.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct FsPathNormalizer;

impl PathNormalizer for FsPathNormalizer {
    fn normalize(&self, path: &Path) -> io::Result<PathBuf> {
        // `ortho_config` canonicalizes layer paths with `dunce` on Windows so
        // diagnostics and comparisons stay free of UNC prefixes and short-name
        // forms; mirror that here so the project-scope dedup key and the
        // injected explicit config path compare equal to the recorded layer
        // path. On other platforms `dunce` is a thin wrapper over
        // `std::fs::canonicalize`, so the behaviour is unchanged.
        dunce::canonicalize(path)
    }

    fn exists(&self, path: &Path) -> io::Result<bool> {
        path.try_exists()
    }
}

/// Return the canonical expectation key for `path` in discovery tests.
///
/// Test fixtures compare the paths `OrthoConfig` records against the canonical
/// form of an expected file. Resolution failure is reported rather than
/// absorbed, so a fixture can distinguish an absent path from an unresolvable
/// one.
#[cfg(test)]
pub(super) fn normalized_path_key(
    normalizer: &impl PathNormalizer,
    path: &str,
) -> io::Result<PathBuf> {
    normalizer.normalize(Path::new(path))
}

/// A normalizer that always fails, so the failure branch is deterministic.
///
/// Real canonicalization failure depends on the ambient filesystem — a missing
/// file, an unreadable directory — which a test cannot force portably.
#[cfg(test)]
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct FailingPathNormalizer;

#[cfg(test)]
impl PathNormalizer for FailingPathNormalizer {
    fn normalize(&self, _path: &Path) -> io::Result<PathBuf> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "normalization refused for test",
        ))
    }

    /// Defer existence to the real filesystem, which the fixture controls.
    ///
    /// This double models a path that will not *resolve*; the cases that use it
    /// distinguish a missing project file from an existing one, so the
    /// existence answer must still be genuine.
    fn exists(&self, path: &Path) -> io::Result<bool> {
        FsPathNormalizer.exists(path)
    }
}

/// A normalizer that cannot resolve a path or report whether it exists.
///
/// An unreadable directory entry is not the same fact as a missing file, and
/// discovery must be able to tell the two apart. The real filesystem produces
/// this state for the agent's own tests only if permissions are arranged just
/// so, which a test cannot do portably.
#[cfg(test)]
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct UnreadablePathNormalizer;

#[cfg(test)]
impl PathNormalizer for UnreadablePathNormalizer {
    fn normalize(&self, _path: &Path) -> io::Result<PathBuf> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "normalization refused for test",
        ))
    }

    fn exists(&self, _path: &Path) -> io::Result<bool> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "existence query refused for test",
        ))
    }
}

/// Return `path` as an absolute lexical spelling without resolving links.
///
/// Authority compares spellings so that `./config` and `/cwd/config` agree
/// without a filesystem observation that a concurrent writer could change.
///
/// This is deliberately a lexical key, not an identity: it joins the process
/// working directory but never resolves links, so a mutable project alias
/// cannot change which file the spelling names. Both inputs to a comparison
/// come from the same declared configuration root in one discovery pass, so
/// they share the working directory this reads. Failure to make the path
/// absolute falls back to the given spelling, which can only make two
/// spellings compare unequal and therefore withhold authority; it never grants
/// it. That fail-closed fallback is why the helper stays infallible rather than
/// threading an error to a caller that would only treat it as "not the project
/// file".
pub(super) fn absolute_spelling(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// A normalizer that pins the project path to a stale resolution.
///
/// The project configuration path is a mutable alias. This double models an
/// alias that named `target` when the project key was captured while a later
/// load reads whatever the real filesystem currently holds. Every other path
/// resolves through the real filesystem, so ordinary candidates keep their
/// identity.
#[cfg(test)]
pub(super) struct PinnedProjectNormalizer {
    /// Project configuration path whose resolution is pinned.
    project: PathBuf,
    /// Resolution the project path reports, whatever the filesystem says.
    target: PathBuf,
}

#[cfg(test)]
impl PinnedProjectNormalizer {
    /// Pin `project` to `target` for every resolution.
    pub(super) fn new(project: impl Into<PathBuf>, target: impl Into<PathBuf>) -> Self {
        Self {
            project: project.into(),
            target: target.into(),
        }
    }

    /// Report whether `path` spells the pinned project path.
    fn is_project(&self, path: &Path) -> bool {
        absolute_spelling(path) == absolute_spelling(&self.project)
    }
}

#[cfg(test)]
impl PathNormalizer for PinnedProjectNormalizer {
    fn normalize(&self, path: &Path) -> io::Result<PathBuf> {
        if self.is_project(path) {
            Ok(self.target.clone())
        } else {
            FsPathNormalizer.normalize(path)
        }
    }

    fn exists(&self, path: &Path) -> io::Result<bool> {
        FsPathNormalizer.exists(path)
    }
}
