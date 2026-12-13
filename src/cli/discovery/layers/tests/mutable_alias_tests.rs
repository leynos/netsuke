//! Regression tests for mutable project aliases during explicit selection.
//!
//! The explicit project key is captured before the selected chain loads. A
//! selector that spells the project configuration path is project-scoped even
//! when the alias resolves elsewhere while the chain is classified.

use super::super::super::discover_file_layers_with_normalizer;
use super::super::super::paths::PinnedProjectNormalizer;
use super::super::{ProjectKey, RootProvenance, ScopedFileLayer, scope_selected_primary_layer};
use super::{TestEnv, utf8_directory};
use crate::cli::Cli;
use anyhow::{Context, Result, ensure};
use ortho_config::MergeLayer;
use serde_json::json;
use std::borrow::Cow;
use std::path::Path;
use tempfile::tempdir;

/// An explicit project selector keeps project scope when its alias moves.
///
/// The selector names the project configuration path, but the path is a
/// mutable alias: a stale resolution must not demote the loaded occurrence to
/// operator scope, because that would leave its environment grants unquarantined.
#[test]
fn explicit_project_selector_is_quarantined_when_alias_target_moves() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    let project_file = project_dir.join(".netsuke.toml");
    test_support::fs::write(&project_file, "env_allow_var = [\"CI_SECRET\"]\n")
        .context("write project config")?;
    let stale = temp.path().join("stale-target.toml");
    test_support::fs::write(&stale, "jobs = 9\n").context("write stale target")?;

    let normalizer = PinnedProjectNormalizer::new(
        project_file.clone(),
        dunce::canonicalize(&stale).context("canonicalize stale target")?,
    );
    let cli = Cli {
        config: Some(project_file),
        directory: Some(utf8_directory(&project_dir)?),
        ..Cli::default()
    };

    let discovered = discover_file_layers_with_normalizer(&cli, &TestEnv::default(), &normalizer);
    ensure!(
        discovered.first_error().is_none(),
        "the explicit project selector should load: {:?}",
        discovered.first_error()
    );
    let (layers, errors, _, _) = discovered.into_layers().into_parts();
    ensure!(
        errors.is_empty(),
        "discovery should not record errors: {errors:?}"
    );
    let value = layers
        .into_iter()
        .next()
        .context("the explicit chain should retain its layer")?
        .into_value();
    ensure!(
        value.get("env_allow_var").is_none(),
        "a project-spelling selector must quarantine environment grants"
    );
    Ok(())
}

/// A chain of `count` empty layers with distinct recorded paths.
fn unscoped_chain(count: usize) -> Vec<MergeLayer<'static>> {
    (0..count)
        .map(|index| {
            MergeLayer::file(
                Cow::Owned(json!({})),
                Some(format!("layer-{index}.toml").into()),
            )
        })
        .collect()
}

/// Report whether every occurrence is quarantined to project scope.
fn all_project_scoped(layers: &[ScopedFileLayer]) -> bool {
    !layers.is_empty() && layers.iter().all(ScopedFileLayer::is_project_scope)
}

/// An unresolved selection quarantines the whole explicit chain.
///
/// An explicit selector whose identity could not be established may itself be
/// the project file, so no occurrence in its chain can be proven distinct. The
/// chain must be project-scoped rather than fall through to operator scope.
#[test]
fn unresolved_selection_quarantines_the_whole_chain() {
    let boundary = Path::new("/projects/boundary");
    let project_key = ProjectKey::classify(
        &super::super::super::paths::FsPathNormalizer,
        &boundary.join(".netsuke.toml"),
    );

    let scoped = scope_selected_primary_layer(
        unscoped_chain(3),
        RootProvenance::Untrusted,
        Some(&project_key),
        true,
    );

    assert!(
        all_project_scoped(&scoped),
        "an unresolved selection must quarantine the whole explicit chain"
    );
}

/// An inconsistent identity quarantines the whole explicit chain.
///
/// The project path changed while the chain loaded, so the operator selection
/// cannot be proven unrelated to the project file; the chain is quarantined.
#[test]
fn inconsistent_identity_quarantines_the_whole_chain() {
    let boundary = Path::new("/projects/boundary");
    let project_key = ProjectKey::classify(
        &super::super::super::paths::FsPathNormalizer,
        &boundary.join(".netsuke.toml"),
    );

    let scoped = scope_selected_primary_layer(
        unscoped_chain(3),
        RootProvenance::Operator,
        Some(&project_key),
        false,
    );

    assert!(
        all_project_scoped(&scoped),
        "an inconsistent identity must quarantine the whole explicit chain"
    );
}
