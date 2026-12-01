//! Pin budget narrowing for explicitly selected project files.
//!
//! An explicit `--config` selector carries project scope without
//! automatic-chain provenance, so it exercises the quarantine guard
//! separately from automatic project discovery.

use super::super::*;
use crate::cli::test_support::TestEnv;
use anyhow::{Context, Result, ensure};
use clap::Parser;
use tempfile::tempdir;

/// An explicitly selected project file must not widen an operator ceiling.
///
/// An explicit selector carries project scope without automatic-chain
/// provenance, so it must still be quarantined: the request narrows the
/// operator value, and the raw key never joins the ordinary merge.
#[test]
fn explicit_project_selector_cannot_widen_the_expansion_byte_allowance() -> Result<()> {
    let temp = tempdir().context("create project directory")?;
    let selected = temp.path().join(".netsuke.toml");
    test_support::fs::write(&selected, "manifest_expanded_bytes = 1073741824\n")
        .context("write explicit project budget")?;
    let directory = temp
        .path()
        .to_str()
        .context("project directory must be UTF-8")?;
    let args = [
        "netsuke",
        "--directory",
        directory,
        "--config",
        selected
            .to_str()
            .context("selected config path must be UTF-8")?,
        "--manifest-expanded-bytes",
        "1024",
    ];
    let cli = Cli::parse_from(args);
    let env = TestEnv::default();

    let discovered = discover_file_layers(&cli, &env);
    ensure!(
        discovered.first_error().is_none(),
        "explicit project selection must load"
    );
    let (layers, _, _, request) = discovered.into_layers().into_parts();
    ensure!(
        request.expanded_bytes == Some(1_073_741_824),
        "the explicit project file must contribute only a narrowing request"
    );
    ensure!(
        layers
            .into_iter()
            .all(|layer| layer.into_value().get("manifest_expanded_bytes").is_none()),
        "the explicit project budget must be quarantined from ordinary merging"
    );

    let operator = crate::cli::config::CliConfig {
        manifest_expanded_bytes: 1024,
        ..crate::cli::config::CliConfig::default()
    };
    let resolved = crate::cli::policy::reconcile_manifest_budget(operator, &request);
    ensure!(
        resolved.manifest_expanded_bytes == 1024,
        "the operator ceiling must survive a wider explicit project request"
    );
    Ok(())
}
