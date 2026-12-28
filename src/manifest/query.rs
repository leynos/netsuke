//! Workspace-backed manifest loading for builds and discovery queries.
//!
//! This module owns the capability-scoped filesystem boundary shared by normal
//! manifest loading and `netsuke help targets`. The caller supplies the
//! [`StdlibRegistration`] each load needs — a discovery query selects the
//! restricted surface — so this module only reads, names, and hands the
//! manifest to the string loader.

use super::budget::{
    ManifestBudgetExhaustion, ManifestBudgetKind, ManifestBudgetStage, adapter::BudgetErrorExt,
};
use super::{
    ManifestBudgetLimits, ManifestLoadOptions, ManifestLoadStage, ManifestName, NetsukeManifest,
    StdlibRegistration,
    budget::adapter::from_str_named,
    workspace::{ManifestWorkspace, open_manifest_workspace},
};
use crate::{localization, localization::keys};
use anyhow::{Context, Result};
use std::io::{self, Read};
use std::path::Path;

/// Load a manifest for a side-effect-free discovery query.
///
/// # Errors
///
/// Returns an error if the manifest cannot be read, rendered, or parsed, or if
/// it invokes an impure template helper.
#[cfg(test)]
pub(crate) fn from_path_for_manifest_query(
    path: impl AsRef<Path>,
    on_stage: Option<&mut dyn FnMut(ManifestLoadStage)>,
) -> Result<NetsukeManifest> {
    from_path_for_manifest_query_with_limits(path, ManifestBudgetLimits::default(), on_stage)
}

/// Load a manifest query under a pre-built budget for focused tests.
///
/// The collection ceilings are fixed contract values rather than operator
/// settings, so a test that needs small ones constructs the budget directly.
///
/// # Errors
///
/// Returns an error if the manifest cannot be read, rendered, or parsed, or if
/// the supplied budget is exhausted.
#[cfg(test)]
pub(crate) fn from_path_for_manifest_query_with_budget(
    path: impl AsRef<Path>,
    budget: super::budget::ManifestBudget,
    on_stage: Option<&mut dyn FnMut(ManifestLoadStage)>,
) -> Result<NetsukeManifest> {
    let options = ManifestLoadOptions::manifest_query().with_budget(budget);
    load_query(path, options, on_stage).map(|loaded| loaded.manifest)
}

/// Load a manifest query with caller-controlled resource ceilings.
pub(crate) fn from_path_for_manifest_query_with_limits(
    path: impl AsRef<Path>,
    budget_limits: ManifestBudgetLimits,
    on_stage: Option<&mut dyn FnMut(ManifestLoadStage)>,
) -> Result<NetsukeManifest> {
    from_path_for_manifest_query_with_source(path, budget_limits, on_stage)
        .map(|loaded| loaded.manifest)
}

/// Load a manifest for a discovery query, keeping the source text it came from.
///
/// The linter needs the exact bytes the manifest was parsed from so its span
/// index cannot disagree with the compiler's. Returning them from the same
/// capability-scoped read is what guarantees that; reading the path again
/// would open a second, unscoped view of the filesystem.
///
/// # Errors
///
/// Returns an error if the manifest cannot be read, rendered, or parsed, if it
/// exceeds `budget_limits`, or if it invokes an impure template helper.
pub(crate) fn from_path_for_manifest_query_with_source(
    path: impl AsRef<Path>,
    budget_limits: ManifestBudgetLimits,
    on_stage: Option<&mut dyn FnMut(ManifestLoadStage)>,
) -> Result<LoadedManifest> {
    let options = ManifestLoadOptions::manifest_query().with_budget_limits(budget_limits);
    load_query(path, options, on_stage)
}

/// Apply the optional observer and restricted registration to both query budgets.
///
/// # Errors
///
/// Propagate workspace, source admission, rendering and parsing failures.
fn load_query<'a>(
    path: impl AsRef<Path>,
    mut options: ManifestLoadOptions<'a>,
    on_stage: Option<&'a mut dyn FnMut(ManifestLoadStage)>,
) -> Result<LoadedManifest> {
    if let Some(observer) = on_stage {
        options = options.with_stage_observer(observer);
    }
    from_path_with_options(
        path,
        |_workspace| Ok(StdlibRegistration::ManifestQuery),
        options,
    )
}

/// Read one regular source file, yielding no text on a size refusal.
///
/// # Errors
///
/// Preserve filesystem and decoding errors for files within the allowance.
fn read_source(workspace: &ManifestWorkspace, limit: usize) -> io::Result<Option<String>> {
    let file = crate::regular_file::open(
        &workspace.dir,
        camino::Utf8Path::new(&workspace.manifest_file),
    )?;
    read_source_bytes(file, limit)
}

/// Collect up to the inclusive byte ceiling and probe only at the boundary.
///
/// A separate probe avoids adding one to a maximum-sized allowance. Decode
/// after admission so a split code point cannot mask the budget diagnostic.
fn read_source_bytes(mut input: impl Read, limit: usize) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    input.by_ref().take(limit as u64).read_to_end(&mut bytes)?;
    if bytes.len() == limit {
        let mut probe = [0_u8; 1];
        match input.read_exact(&mut probe) {
            Ok(()) => return Ok(None),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
            Err(error) => return Err(error),
        }
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.utf8_error()))
}

/// Read one manifest through the capability-scoped workspace boundary.
///
/// `registration_for` derives the load's capabilities from the opened
/// workspace. That is what lets a path load configure the stdlib against the
/// directory the manifest actually lives in; string loads have no workspace, so
/// they decide their registration up front instead.
pub(super) fn from_path_with_options(
    path: impl AsRef<Path>,
    registration_for: impl FnOnce(ManifestWorkspace) -> Result<StdlibRegistration>,
    mut options: ManifestLoadOptions<'_>,
) -> Result<LoadedManifest> {
    let manifest_path = path.as_ref();
    options.notify(ManifestLoadStage::ManifestIngestion);
    let workspace = open_manifest_workspace(manifest_path, None)?;
    let limit = options.source_limit()?;
    let admitted = read_source(&workspace, limit).with_context(|| {
        localization::message(keys::MANIFEST_READ_FAILED)
            .with_arg("path", manifest_path.display().to_string())
    })?;
    let name = ManifestName::new(manifest_path.display().to_string());
    // Clone the root before the closure consumes the workspace. The closure
    // takes `ManifestWorkspace` by value and moves its `Dir` handle into the
    // `StdlibConfig` it builds, so the path is no longer readable afterwards.
    let manifest_root = Some(workspace.root.clone());
    let registration = registration_for(workspace)?;
    let Some(data) = admitted else {
        let exhaustion = ManifestBudgetExhaustion {
            kind: ManifestBudgetKind::SourceBytes,
            stage: ManifestBudgetStage::Source,
            limit: limit as u64,
        };
        let error =
            anyhow::Error::new(exhaustion.into_error(minijinja::ErrorKind::InvalidOperation));
        if registration.records_expansion_and_budget_telemetry() {
            super::budget::adapter::record_exhaustion(&error);
        }
        return Err(error);
    };
    let manifest = from_str_named(
        &data,
        options
            .with_registration(registration)
            .into_parse(&name, manifest_root),
    )?;
    Ok(LoadedManifest {
        manifest,
        #[cfg(feature = "lint")]
        source: data,
        #[cfg(feature = "lint")]
        name: name.as_ref().to_owned(),
    })
}

/// A rendered manifest together with the source text it was parsed from.
///
/// The source and its display name are kept only for the linter's span index;
/// a build without the `lint` feature has no reader for them.
pub(crate) struct LoadedManifest {
    /// The expanded and rendered manifest.
    pub(crate) manifest: NetsukeManifest,
    /// The manifest source, exactly as read.
    #[cfg(feature = "lint")]
    pub(crate) source: String,
    /// The display name the diagnostics label the source with.
    #[cfg(feature = "lint")]
    pub(crate) name: String,
}

#[cfg(test)]
mod read_tests {
    //! Check consumption as well as the admission result.

    use super::read_source_bytes;
    use rstest::rstest;

    #[rstest]
    #[case::short(8, Some("text"), 4)]
    #[case::exact(4, Some("text"), 4)]
    #[case::oversized(1, None, 2)]
    #[case::maximum(usize::MAX, Some("text"), 4)]
    fn probe_stops_at_the_first_excess_byte(
        #[case] limit: usize,
        #[case] expected: Option<&str>,
        #[case] consumed: u64,
    ) -> anyhow::Result<()> {
        let mut reader = std::io::Cursor::new(b"text");
        let text = read_source_bytes(&mut reader, limit)?;
        anyhow::ensure!(
            text.as_deref() == expected,
            "wrong source admission at {limit}"
        );
        anyhow::ensure!(
            reader.position() == consumed,
            "wrong read extent at {limit}"
        );
        Ok(())
    }
}
