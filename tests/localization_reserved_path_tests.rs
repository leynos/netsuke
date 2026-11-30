//! Rendering tests for the reserved-output-path diagnostic.
//!
//! `ninja_gen.reserved_output_path` now names all of Netsuke's generated build
//! state, not only the serial-dependency namespace. Every catalogue must carry
//! its own translation of that meaning. The parse sweep in
//! `tests/localization_tests.rs` proves a catalogue parses; this sweep proves
//! the key resolves and interpolates `$path` when the English fallback is
//! switched off.
//!
//! The sweep checks both directions. A positive anchor asserts that the
//! reviewed generated-build-state phrase is present for each locale, and a
//! negative marker asserts that the superseded serial-only phrase is absent.
//! Native-speaker review was not available; the positive anchors record the
//! independent review against the style guide, glossary, and translator guide
//! that the owner accepted instead. A future native-speaker correction should
//! update the anchor and the catalogue together.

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

/// One locale's reviewed phrase pair.
struct ReviewedPhrases {
    /// BCP 47 tag of the catalogue.
    tag: &'static str,
    /// Phrase that only the superseded serial-only wording used.
    superseded: &'static str,
    /// Distinctive phrase from the reviewed generated-build-state wording.
    anchor: &'static str,
}

/// The reviewed phrase fixture, embedded so the test is independent of the
/// working directory.
///
/// Each row is `tag`, `superseded` phrase, and reviewed `anchor`, separated by
/// tabs. Keeping the data outside the test module separates translation updates
/// from test logic and keeps this file well below the 400-line cap.
const REVIEWED_PHRASES_TSV: &str = include_str!("data/reviewed_phrases.tsv");

/// Parse the reviewed phrase fixture.
///
/// Skips blank and comment lines. A malformed row is an error rather than a
/// silently dropped locale, because the coverage checks rely on the row count.
fn reviewed_phrases() -> Result<Vec<ReviewedPhrases>> {
    REVIEWED_PHRASES_TSV
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split('\t');
            let tag = fields.next().context("reviewed phrase row has no tag")?;
            let superseded = fields
                .next()
                .context("reviewed phrase row has no superseded phrase")?;
            let anchor = fields.next().context("reviewed phrase row has no anchor")?;
            ensure!(
                fields.next().is_none(),
                "reviewed phrase row for {tag} has extra fields"
            );
            Ok(ReviewedPhrases {
                tag,
                superseded,
                anchor,
            })
        })
        .collect()
}

/// A catalogue's tag and the message it rendered for the probe path.
struct RenderedCatalogue {
    /// BCP 47 tag of the catalogue.
    tag: &'static str,
    /// Normalized rendering of the reserved-output-path message.
    message: String,
}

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

/// Render the reserved-output-path message from one catalogue alone.
///
/// A missing message is an error: the fallback sweep must not let the English
/// source stand in for a translation.
fn render_catalogue_message(entry: &LocaleCatalogue) -> Result<RenderedCatalogue> {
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
    Ok(RenderedCatalogue {
        tag: entry.tag(),
        message: normalize_fluent_isolates(&raw),
    })
}

/// Assert the rendering invariants every catalogue must satisfy.
fn assert_rendering_invariants(rendered: &RenderedCatalogue) -> Result<()> {
    ensure!(
        rendered.message.contains(PROBE_PATH),
        "locale {} rendered {:?}, which does not interpolate the path",
        rendered.tag,
        rendered.message
    );
    ensure!(
        !rendered
            .message
            .contains(keys::NINJA_GEN_RESERVED_OUTPUT_PATH),
        "locale {} rendered the raw key instead of a message: {:?}",
        rendered.tag,
        rendered.message
    );
    ensure!(
        !rendered.message.contains("{ $path }"),
        "locale {} rendered the placeable unsubstituted: {:?}",
        rendered.tag,
        rendered.message
    );
    Ok(())
}

/// Assert that the old phrase is absent and the reviewed anchor is present.
///
/// Returns whether this tag had a reviewed phrase pair, so the caller can
/// prove the whole table was exercised.
fn assert_reviewed_phrases(
    phrases: &[ReviewedPhrases],
    rendered: &RenderedCatalogue,
) -> Result<bool> {
    let Some(entry) = phrases.iter().find(|entry| entry.tag == rendered.tag) else {
        return Ok(false);
    };
    ensure!(
        !rendered.message.contains(entry.superseded),
        "locale {} still renders the superseded serial-only phrase {:?}: {:?}",
        rendered.tag,
        entry.superseded,
        rendered.message
    );
    ensure!(
        rendered.message.contains(entry.anchor),
        "locale {} does not render the reviewed generated-build-state phrase {:?}: {:?}",
        rendered.tag,
        entry.anchor,
        rendered.message
    );
    Ok(true)
}

/// Assert that the sweep covered every locale and the reviewed phrase table.
fn assert_sweep_coverage(covered: usize, reviewed: usize, phrase_count: usize) -> Result<()> {
    ensure!(
        covered == EXPECTED_SHIPPED_LOCALE_COUNT,
        "the sweep covered {covered} locales, expected {EXPECTED_SHIPPED_LOCALE_COUNT}"
    );
    ensure!(
        reviewed == phrase_count,
        "the sweep checked {reviewed} reviewed phrase pairs, expected {phrase_count}"
    );
    ensure!(
        phrase_count == EXPECTED_SHIPPED_LOCALE_COUNT - 2,
        "expected {} non-lead catalogues in the reviewed table, found {phrase_count}",
        EXPECTED_SHIPPED_LOCALE_COUNT - 2
    );
    Ok(())
}

/// Every catalogue resolves the new message and no longer renders the old one.
///
/// A catalogue that merely inherits the English source would still render in
/// the fallback sweep, so each resource is built alone. The rendering must
/// interpolate the probe path, carry neither the raw key nor an unsubstituted
/// placeable, omit the superseded serial-only phrase, and contain the reviewed
/// generated-build-state anchor. Every assertion names the offending tag.
#[test]
fn every_catalogue_replaces_the_serial_only_wording_without_fallback() -> Result<()> {
    let phrases = reviewed_phrases()?;
    let mut covered = 0usize;
    let mut reviewed = 0usize;
    for entry in SUPPORTED_LOCALES {
        let rendered = render_catalogue_message(entry)?;
        assert_rendering_invariants(&rendered)?;
        reviewed += usize::from(assert_reviewed_phrases(&phrases, &rendered)?);
        covered += 1;
    }
    assert_sweep_coverage(covered, reviewed, phrases.len())
}
