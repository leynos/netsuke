//! Runner command boundary for generated dyndep sidecar publication.
//!
//! Bundle generation is a query. This module owns the commands that turn a
//! generated bundle into working-directory state, opening ambient authority at
//! the outer runner boundary and injecting the resulting `Dir` into the
//! materializer. Every command takes the reservation refusal's proof and
//! re-verifies it before writing or pruning, so no publishing path can mutate
//! generated state for a workspace the refusal did not judge. Only `runner`
//! command handlers may call this module.

use super::super::phony_state::{ReservedStateChecked, Workspace, verify_reservation};
use super::super::process::{self, DyndepPublicationLease};
use crate::ninja_gen::{GeneratedDyndep, GeneratedNinja};
use anyhow::Result;

/// Publication lease that protects one serial bundle while a command consumes it.
///
/// The lease owns the verified dyndep directory handle, so a command that
/// published a bundle prunes through exactly the directory it wrote, never
/// through a fresh resolution of the workspace capability.
pub(in crate::runner) struct DyndepPublication {
    /// Advisory lease holding sidecar publication for command consumption.
    lease: DyndepPublicationLease,
}

/// Publish a generated bundle's sidecars before a runner command uses its main file.
///
/// `reservation` is the refusal's proof for `workspace`, and it is re-verified
/// here, so publication cannot write into a workspace the refusal did not judge.
///
/// # Errors
///
/// Returns an error when the proof belongs to another workspace, when a
/// recorded path now resolves into reserved state, or when a sidecar cannot be
/// materialized.
pub(in crate::runner) fn materialize_dyndep_bundle(
    workspace: &Workspace,
    reservation: &ReservedStateChecked,
    bundle: &GeneratedNinja,
) -> Result<DyndepPublication> {
    verify_reservation(workspace, reservation)?;
    if bundle.dyndep_files().is_empty() {
        return Ok(DyndepPublication {
            lease: DyndepPublicationLease::empty(),
        });
    }
    let lease = process::materialize_dyndep_files(workspace.dir(), bundle.dyndep_files())?;
    Ok(DyndepPublication { lease })
}

/// Apply retention while respecting a bundle publication lease when available.
///
/// A sidecar-free bundle never opened the dyndep directory, so retention has to
/// establish it here; that path refuses an aliased component instead of
/// resolving through it.
///
/// # Errors
///
/// Returns an error when the proof belongs to another workspace, when a
/// recorded path now resolves into reserved state, or when retention fails.
pub(in crate::runner) fn prune_dyndep_bundle(
    workspace: &Workspace,
    reservation: &ReservedStateChecked,
    current: &[GeneratedDyndep],
    publication: &DyndepPublication,
) -> Result<()> {
    verify_reservation(workspace, reservation)?;
    if publication.lease.is_empty() {
        process::prune_dyndep_cache(workspace.dir(), current)?;
    } else {
        publication.lease.prune(current)?;
    }
    Ok(())
}
