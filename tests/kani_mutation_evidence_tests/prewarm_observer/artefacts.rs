//! Bounded sampling of completed build artefacts under the Kani target.
//!
//! "Did anything compile?" is answered from the shared target directory, not
//! from Cargo's progress lines alone. A cold dependency build writes `.rlib`
//! and `.rmeta` files into `deps` directories; a run that never got a compiler
//! slot writes none. The walk is bounded in entries and depth so sampling
//! cannot itself become the slow part of a heavily contended run, and it
//! reports whether it covered the tree completely. An incomplete sample can
//! never support the conclusion "zero artefacts".
//!
//! Only regular files directly inside a directory named `deps` are counted.
//! Those are the artefact files Cargo writes for compiled units; build-script
//! output and fingerprints live elsewhere and would answer a different
//! question.

use std::io;

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

/// Limits that keep one sample bounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ArtefactLimits {
    /// Most directory entries the walk may visit.
    pub(super) max_entries: u64,
    /// Deepest directory level the walk may open, counting the target as zero.
    pub(super) max_depth: u64,
}

impl ArtefactLimits {
    /// The production limits.
    ///
    /// Fifty thousand entries is an order of magnitude above a cold Kani
    /// dependency build, and six levels covers Cargo's `target/<profile>/deps`
    /// layout with room for a custom build directory.
    pub(super) const DEFAULT: Self = Self {
        max_entries: 50_000,
        max_depth: 6,
    };
}

/// One bounded count of files in `deps` directories.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ArtefactSample {
    /// Regular files counted directly inside `deps` directories.
    pub(super) files: u64,
    /// Whether the walk covered the tree within its limits and without errors.
    pub(super) complete: bool,
}

/// Count the artefact files currently present under `target`.
///
/// An absent target directory is a complete sample of zero: before the first
/// compile there is nothing to count. Any other open failure is incomplete,
/// because a permission or I/O error must not read as "no artefacts".
#[must_use]
pub(super) fn sample(target: &Utf8Path, limits: ArtefactLimits) -> ArtefactSample {
    let mut state = WalkState {
        files: 0,
        entries: 0,
        complete: true,
    };
    match Dir::open_ambient_dir(target, ambient_authority()) {
        Ok(directory) => walk(&directory, 0, false, limits, &mut state),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => state.complete = false,
    }
    ArtefactSample {
        files: state.files,
        complete: state.complete,
    }
}

/// Mutable counters for one bounded walk.
struct WalkState {
    /// Files counted so far.
    files: u64,
    /// Entries visited so far, including directories.
    entries: u64,
    /// Whether every directory was read within the limits.
    complete: bool,
}

/// Walk `directory`, counting files in any `deps` directory it reaches.
fn walk(directory: &Dir, depth: u64, in_deps: bool, limits: ArtefactLimits, state: &mut WalkState) {
    let entries = match directory.entries() {
        Ok(entries) => entries,
        Err(_) => {
            state.complete = false;
            return;
        }
    };
    for entry_result in entries {
        if state.entries >= limits.max_entries {
            state.complete = false;
            return;
        }
        state.entries = state.entries.saturating_add(1);
        let Ok(entry) = entry_result else {
            state.complete = false;
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            state.complete = false;
            continue;
        };
        if file_type.is_dir() {
            if depth >= limits.max_depth {
                state.complete = false;
                continue;
            }
            let Ok(name) = entry.file_name() else {
                state.complete = false;
                continue;
            };
            let Ok(subdirectory) = entry.open_dir() else {
                state.complete = false;
                continue;
            };
            walk(
                &subdirectory,
                depth.saturating_add(1),
                name == "deps",
                limits,
                state,
            );
        } else if file_type.is_file() && in_deps {
            state.files = state.files.saturating_add(1);
        }
    }
}
