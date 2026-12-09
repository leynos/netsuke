//! Sample the observed target's artefacts, preserving every I/O failure.
//!
//! A target that cannot be opened is not evidence of absence, so sampling
//! returns the error to its caller. The scheduler and `run_observed` decide
//! the visible warning and the incomplete-sample mapping; this unit does not
//! choose that policy.
//!
//! The sampler is a function seam so a scheduler test can observe when a
//! sample is taken. The target directory itself is not abstracted: the
//! sampling tests use real temporary directories, and a directory-opener trait
//! with one production implementation would add a speculative layer.

use std::sync::Arc;
use std::time::SystemTime;

use anyhow::Result;
use camino::Utf8Path;

use super::artefacts::{ArtefactLimits, ArtefactSample, sample};

/// Reads one artefact sample.
pub(super) type Sampler =
    Arc<dyn Fn(&Utf8Path, ArtefactLimits, SystemTime) -> Result<ArtefactSample> + Send + Sync>;

/// Take one artefact sample for the production publisher.
///
/// # Errors
///
/// Returns the target's I/O error so the caller can report it and record an
/// incomplete sample rather than treating it as no artefacts.
pub(super) fn take_sample(
    target: &Utf8Path,
    limits: ArtefactLimits,
    since: SystemTime,
) -> Result<ArtefactSample> {
    sample(target, limits, since)
}
