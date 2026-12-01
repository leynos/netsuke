//! The capture file a scenario's payload writes, read as one capability.
//!
//! `tee` inside the scope writes the payload's output to `/tmp/<unit>.out`, and
//! that file is the evidence that outlives the unit: a collected scope leaves
//! nothing in the manager, but its capture is still readable. The path is
//! derived from [`Unit`], so the read cannot disagree with the write.
//!
//! The reads are fallible and their failures are reported, never folded into
//! absence: a capture that could not be removed is not a capture that was
//! never written.

use anyhow::{Context, Result};
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::unit::{CAPTURE_DIR, Unit};

/// Open `/tmp` as a capability, which is the whole surface a capture needs.
fn capture_dir() -> Result<Dir> {
    Dir::open_ambient_dir(CAPTURE_DIR, ambient_authority())
        .with_context(|| format!("open {CAPTURE_DIR} to reach the captured output"))
}

/// Read the payload's captured output for `unit`.
///
/// The path is derived from the unit, so the read cannot disagree with the
/// write.
pub(super) fn captured(unit: &Unit) -> Result<String> {
    let capture = unit.capture_name();
    capture_dir()?
        .read_to_string(&capture)
        .with_context(|| format!("read the captured output from {CAPTURE_DIR}/{capture}"))
}

/// Whether the payload's captured output exists for `unit`.
pub(super) fn capture_exists(unit: &Unit) -> Result<bool> {
    let capture = unit.capture_name();
    capture_dir()?
        .try_exists(&capture)
        .with_context(|| format!("probe for the captured output at {CAPTURE_DIR}/{capture}"))
}

/// Remove the payload's captured output for `unit`.
///
/// A capture that was never written is already in the state this asks for, so
/// its absence is not an error; every other failure is.
pub(super) fn remove_capture(unit: &Unit) -> Result<()> {
    let capture = unit.capture_name();
    match capture_dir()?.remove_file(&capture) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err)
            .with_context(|| format!("remove the captured output at {CAPTURE_DIR}/{capture}")),
    }
}
