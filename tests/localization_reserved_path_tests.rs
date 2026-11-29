//! Rendering tests for the reserved-output-path diagnostic.
//!
//! `ninja_gen.reserved_output_path` now names all of Netsuke's generated build
//! state, not only the serial-dependency namespace. Every catalogue must carry
//! its own translation of that meaning. The parse sweep in
//! `tests/localization_tests.rs` proves a catalogue parses; this sweep proves
//! the key resolves and interpolates `$path` when the English fallback is
//! switched off. It deliberately does not assert translated wording, which is
//! review evidence rather than a machine-checkable contract.

use std::str::FromStr;

use anyhow::{Context, Result, bail, ensure};
use netsuke::locale_catalogues::{LocaleCatalogue, SUPPORTED_LOCALES};
use netsuke::localization::keys;
use ortho_config::{FluentLocalizer, LanguageIdentifier, LocalizationArgs, Localizer};
use test_support::fluent::normalize_fluent_isolates;

/// The number of catalogues this release ships.
///
/// `tests/locale_registry_tests.rs` pins the exact tag set; this count lets the
/// sweep assert it covered all of it rather than silently iterating a shortened
/// registry.
const EXPECTED_SHIPPED_LOCALE_COUNT: usize = 35;

/// The path substituted into the diagnostic.
///
/// It is distinctive enough that a message retaining the placeable, or a
/// translation that ignores the argument, cannot match by accident.
const PROBE_PATH: &str = "issue-1180-reserved-path";

/// Build a localizer for one catalogue with the English defaults disabled.
fn catalogue_localizer(entry: &LocaleCatalogue) -> Result<FluentLocalizer> {
    let locale = LanguageIdentifier::from_str(entry.tag())
        .with_context(|| format!("locale {} is not a valid BCP 47 tag", entry.tag()))?;
    FluentLocalizer::builder(locale)
        .with_consumer_resources([entry.resource()])
        .disable_defaults()
        .try_build()
        .with_context(|| format!("locale {} has a catalogue that does not build", entry.tag()))
}

/// Every catalogue resolves the reserved-output-path message on its own.
///
/// A catalogue that merely inherits the English source would still render in
/// the fallback sweep, so this test builds each resource alone and requires
/// the lookup to succeed without defaults. The rendered text must interpolate
/// the probe path and must contain neither the raw key nor an unsubstituted
/// placeable; every assertion names the offending tag.
#[test]
fn every_catalogue_renders_the_reserved_output_path_without_fallback() -> Result<()> {
    let mut covered = 0usize;
    for entry in SUPPORTED_LOCALES {
        let localizer = catalogue_localizer(entry)?;
        let mut args = LocalizationArgs::new();
        args.insert("path", PROBE_PATH.into());
        let Some(raw) = localizer.lookup(keys::NINJA_GEN_RESERVED_OUTPUT_PATH, Some(&args)) else {
            bail!(
                "locale {} has no {} message of its own",
                entry.tag(),
                keys::NINJA_GEN_RESERVED_OUTPUT_PATH
            );
        };
        let rendered = normalize_fluent_isolates(&raw);
        ensure!(
            rendered.contains(PROBE_PATH),
            "locale {} rendered {rendered:?}, which does not interpolate the path",
            entry.tag()
        );
        ensure!(
            !rendered.contains(keys::NINJA_GEN_RESERVED_OUTPUT_PATH),
            "locale {} rendered the raw key instead of a message: {rendered:?}",
            entry.tag()
        );
        ensure!(
            !rendered.contains("{ $path }"),
            "locale {} rendered the placeable unsubstituted: {rendered:?}",
            entry.tag()
        );
        covered += 1;
    }
    ensure!(
        covered == EXPECTED_SHIPPED_LOCALE_COUNT,
        "the sweep covered {covered} locales, expected {EXPECTED_SHIPPED_LOCALE_COUNT}"
    );
    Ok(())
}
