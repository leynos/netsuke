//! One elapsed budget and the caller's Cargo target directory.
//!
//! The wider exclusion observation runs several probes, each of which could
//! otherwise wait for the runner's own timeout. They all draw on one deadline.
//! The compiler probe additionally needs an absolute target directory shared
//! with the build that produced the running test, so its dependencies are not
//! rebuilt in a private cache.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};

use crate::mutation_selection::files;

/// One elapsed budget shared by every probe in the observation.
pub(super) struct Budget {
    /// When the observation started.
    started: Instant,
    /// The total allowance.
    total: Duration,
}

impl Budget {
    /// Start a budget of `total`.
    pub(super) fn new(total: Duration) -> Self {
        Self {
            started: Instant::now(),
            total,
        }
    }

    /// What is left, or an error naming the missed deadline.
    ///
    /// # Errors
    ///
    /// Returns an error once the total allowance has elapsed.
    pub(super) fn remaining(&self) -> Result<Duration> {
        self.total
            .checked_sub(self.started.elapsed())
            .filter(|remaining| !remaining.is_zero())
            .with_context(|| {
                format!(
                    "the wider exclusion evidence exceeded its {:?} deadline",
                    self.total
                )
            })
    }
}

/// The running test binary's Cargo target directory, as an absolute path.
///
/// Cargo writes `CACHEDIR.TAG` at the target root. Walking up from the test
/// executable finds the caller's target directory without reading the ambient
/// environment, whose configuration belongs to the process that started the
/// test rather than to this observation.
pub(super) fn caller_target_dir() -> Result<PathBuf> {
    let executable = std::env::current_exe().context("locate the running test binary")?;
    let mut directory = executable
        .parent()
        .context("the running test binary has no parent directory")?
        .to_path_buf();
    loop {
        if files::is_file(&directory, "CACHEDIR.TAG")? {
            return Ok(directory);
        }
        directory = directory
            .parent()
            .with_context(|| {
                format!(
                    "no Cargo target directory lies above {}",
                    executable.display()
                )
            })?
            .to_path_buf();
    }
}
