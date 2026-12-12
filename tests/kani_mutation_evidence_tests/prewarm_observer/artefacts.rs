//! Bounded sampling of completed build artefacts under the Kani target.
//!
//! "Did anything compile?" is answered from the shared target directory, not
//! from Cargo's progress lines alone. A cold dependency build writes `.rlib`
//! and `.rmeta` files into `deps` directories; a run that never got a compiler
//! slot writes none. Completion is counted per file from its modification time
//! relative to the run start, so an artefact rewritten in place and an addition
//! offset by a deletion both count. A baseline count difference would miss both.
//!
//! The sampler returns an error for any I/O failure; the caller maps that to an
//! incomplete sample at one named boundary. The walk is bounded in entries and
//! depth so sampling cannot itself become the slow part of a heavily contended
//! run, and a cap marks the sample incomplete. An incomplete sample can never
//! support the conclusion "zero artefacts".
//!
//! Only regular files directly inside a directory named `deps` are counted.
//! Those are the artefact files Cargo writes for compiled units; build-script
//! output and fingerprints live elsewhere and would answer a different
//! question.

use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use camino::Utf8Path;
use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, DirEntry},
};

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
    /// Files modified at or after the run started.
    pub(super) completed: u64,
    /// Latest modification time among the completed files.
    pub(super) last_modified: Option<SystemTime>,
    /// Whether the walk covered the tree within its limits and without errors.
    pub(super) complete: bool,
}

/// Count the artefact files currently present under `target`.
///
/// A file is complete when its modification time is at or after `since`, the
/// run start. An absent target directory is a complete sample of zero: before
/// the first compile there is nothing to count.
///
/// # Errors
///
/// Returns an error when the target or a directory below it cannot be read, or
/// when a file's metadata or modification time cannot be read. The caller maps
/// that to an incomplete sample rather than reading the failure as "no
/// artefacts".
pub(super) fn sample(
    target: &Utf8Path,
    limits: ArtefactLimits,
    since: SystemTime,
) -> Result<ArtefactSample> {
    let mut walk = Walk::new(limits, since);
    match Dir::open_ambient_dir(target, ambient_authority()) {
        Ok(directory) => walk.visit(&directory, 0, false)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("open artefact target {target}"));
        }
    }
    Ok(walk.state.into_sample())
}

/// Mutable counters for one bounded walk.
struct WalkState {
    /// Files counted so far.
    files: u64,
    /// Files completed at or after the run start.
    completed: u64,
    /// Latest completion time seen.
    last_modified: Option<SystemTime>,
    /// Entries visited so far, including directories.
    entries: u64,
    /// Whether every directory was read within the limits.
    complete: bool,
}

impl WalkState {
    /// Render the counters as the public sample.
    #[must_use]
    const fn into_sample(self) -> ArtefactSample {
        ArtefactSample {
            files: self.files,
            completed: self.completed,
            last_modified: self.last_modified,
            complete: self.complete,
        }
    }
}

/// One bounded walk's limits and running state.
struct Walk {
    /// Limits for the walk.
    limits: ArtefactLimits,
    /// The run start completion is measured against.
    since: SystemTime,
    /// Counters for the walk.
    state: WalkState,
}

impl Walk {
    /// Start a walk with no entries visited.
    #[must_use]
    const fn new(limits: ArtefactLimits, since: SystemTime) -> Self {
        Self {
            limits,
            since,
            state: WalkState {
                files: 0,
                completed: 0,
                last_modified: None,
                entries: 0,
                complete: true,
            },
        }
    }

    /// Visit one directory, counting files in any `deps` directory it reaches.
    fn visit(&mut self, directory: &Dir, depth: u64, in_deps: bool) -> Result<()> {
        let entries = directory.entries().context("read an artefact directory")?;
        for entry_result in entries {
            if !self.take_entry() {
                return Ok(());
            }
            let entry = entry_result.context("read an artefact directory entry")?;
            self.visit_entry(&entry, depth, in_deps)?;
        }
        Ok(())
    }

    /// Visit one entry: count it, or descend into a directory.
    fn visit_entry(&mut self, entry: &DirEntry, depth: u64, in_deps: bool) -> Result<()> {
        let file_type = entry.file_type().context("read an artefact entry type")?;
        if file_type.is_dir() {
            self.visit_directory(entry, depth)?;
        } else if file_type.is_file() && in_deps {
            self.count_file(entry)?;
        }
        Ok(())
    }

    /// Count one `deps` file and whether it completed during the run.
    fn count_file(&mut self, entry: &DirEntry) -> Result<()> {
        self.state.files = self.state.files.saturating_add(1);
        let metadata = entry.metadata().context("read artefact metadata")?;
        let modified_std = metadata
            .modified()
            .context("read artefact modification time")?
            .into_std();
        if modified_std >= self.since {
            self.state.completed = self.state.completed.saturating_add(1);
            self.state.last_modified = Some(
                self.state
                    .last_modified
                    .map_or(modified_std, |last| last.max(modified_std)),
            );
        } else if same_whole_second(modified_std, self.since) {
            // The file may predate the run or may have been written after it
            // within a filesystem that truncates timestamps. Neither reading is
            // safe, so the sample cannot support a completion or absence
            // verdict.
            self.state.complete = false;
        }
        Ok(())
    }

    /// Descend into a directory unless the depth limit is reached.
    fn visit_directory(&mut self, entry: &DirEntry, depth: u64) -> Result<()> {
        if depth >= self.limits.max_depth {
            self.state.complete = false;
            return Ok(());
        }
        let name = entry
            .file_name()
            .context("read an artefact directory name")?;
        let subdirectory = entry.open_dir().context("open an artefact directory")?;
        self.visit(&subdirectory, depth.saturating_add(1), name == "deps")
    }

    /// Take one entry from the budget, or mark the sample incomplete.
    const fn take_entry(&mut self) -> bool {
        if self.state.entries >= self.limits.max_entries {
            self.state.complete = false;
            return false;
        }
        self.state.entries = self.state.entries.saturating_add(1);
        true
    }
}

/// Whether two times fall in the same whole Unix second.
fn same_whole_second(left: SystemTime, right: SystemTime) -> bool {
    left.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
        == right.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}
