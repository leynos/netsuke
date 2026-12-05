//! Pins the boundary where `OrthoConfig`'s required-value check runs.
//!
//! `OrthoConfig` v0.12.0 makes the derive's `merge_from_layers` report an absent
//! schema requirement through `OrthoError::MissingRequiredValues` instead of
//! leaving it to Serde. Netsuke never calls a derived *loader*, but it does call
//! the generated `merge_from_layers`, so the check runs at this composition
//! boundary. `CliConfig::default()` is the first layer of every production
//! merge; these two cases show the check is live and that the defaults layer
//! alone satisfies it.

use anyhow::{Context, Result, ensure};
use netsuke::cli::CliConfig;
use ortho_config::{MergeComposer, OrthoError, sanitize_value};
use serde_json::json;

/// Merge one layer set through the public configuration schema.
///
/// # Errors
///
/// Propagates the merge failure so each case can assert on its own verdict.
fn merge(push_layers: impl FnOnce(&mut MergeComposer)) -> ortho_config::OrthoResult<CliConfig> {
    let mut composer = MergeComposer::new();
    push_layers(&mut composer);
    CliConfig::merge_from_layers(composer.layers())
}

/// The defaults layer alone must satisfy every required schema key.
///
/// An empty configuration is the common case: no file, no `NETSUKE_*`
/// variable and no explicit option. If `sanitize_value(&CliConfig::default())`
/// ever stopped supplying a key the schema calls required, startup would fail
/// before reading a manifest.
#[test]
fn defaults_layer_satisfies_every_required_schema_key() -> Result<()> {
    let defaults = sanitize_value(&CliConfig::default())
        .context("the default configuration should serialize")?;
    let merged = merge(|composer| composer.push_defaults(defaults))?;

    ensure!(
        merged == CliConfig::default(),
        "the defaults layer should round-trip through the merge unchanged"
    );
    Ok(())
}

/// A composition without a defaults layer reports the missing keys.
///
/// This is the negative control: it proves the v0.12.0 check is live at this
/// boundary rather than vacuously satisfied, so a future change that stopped
/// supplying a required key would be caught by the case above.
#[test]
fn a_composition_without_defaults_reports_missing_required_values() -> Result<()> {
    let error = merge(|composer| composer.push_file(json!({}), None))
        .expect_err("an empty configuration should report missing required values");

    ensure!(
        matches!(error.as_ref(), OrthoError::MissingRequiredValues(_)),
        "the derived merge should report missing required values, got {error:?}"
    );
    Ok(())
}

/// A `null` in a higher layer clears a populated append vector.
///
/// `OrthoConfig`'s append strategy concatenates lower layers first and resets the
/// accumulator on a `null`, so a project or environment layer can clear values
/// an earlier layer supplied. The first composition stops before the `null`
/// layer and shows the values it supplied, so the second composition proves the
/// reset empties an already-populated vector rather than passing on an empty
/// one. The CLI layer cannot produce a `null` because `sanitize_value` removes
/// `None` fields, so this drives the file layers directly.
#[test]
fn a_null_in_a_higher_layer_clears_an_append_vector() -> Result<()> {
    let defaults = sanitize_value(&CliConfig::default())
        .context("the default configuration should serialize")?;
    let populated = merge(|composer| {
        composer.push_defaults(defaults.clone());
        composer.push_file(json!({"fetch_allow_scheme": ["https", "git"]}), None);
    })?;
    ensure!(
        populated.fetch_allow_scheme.as_slice() == ["https", "git"],
        "the lower layer should populate the vector before the reset, got {:?}",
        populated.fetch_allow_scheme
    );

    let cleared = merge(|composer| {
        composer.push_defaults(defaults);
        composer.push_file(json!({"fetch_allow_scheme": ["https", "git"]}), None);
        composer.push_file(json!({"fetch_allow_scheme": null}), None);
    })?;
    ensure!(
        cleared.fetch_allow_scheme.is_empty(),
        "a null higher layer should clear a populated vector, got {:?}",
        cleared.fetch_allow_scheme
    );
    Ok(())
}
