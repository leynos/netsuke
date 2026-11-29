//! Rendering tests for the reserved-output-path diagnostic.
//!
//! `ninja_gen.reserved_output_path` now names all of Netsuke's generated build
//! state, not only the serial-dependency namespace. Every catalogue must carry
//! its own translation of that meaning. The parse sweep in
//! `tests/localization_tests.rs` proves a catalogue parses; this sweep proves
//! the key resolves and interpolates `$path` when the English fallback is
//! switched off.
//!
//! The replacement wording is machine-assisted pending native-speaker review,
//! so the sweep does not freeze it. Instead it asserts the negative that is
//! already settled: no catalogue still renders the superseded serial-only
//! phrase it carried before this change.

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

/// Locale-specific phrases that belonged only to the superseded wording.
///
/// Each phrase is a distinctive substring of the serial-only value this change
/// replaced. The assertion is deliberately negative: the new wording awaits
/// native-speaker review, so freezing it in a test would make every review
/// correction churn the suite. The old meaning, unlike the new wording, is
/// settled history, and a catalogue that still renders one of these phrases
/// has not received the change. Persian keeps its U+200C because the phrase is
/// matched against rendered text.
const SUPERSEDED_SERIAL_PHRASES: [(&str, &str); 33] = [
    ("ar", "تبعيات Netsuke التسلسلية"),
    ("cs", "sériových závislostí"),
    ("cy", "dibyniaethau cyfresol"),
    ("da", "serielle afhængighedstilstand"),
    ("de", "seriellen Abhängigkeitsstatus"),
    ("el", "σειριακών εξαρτήσεων"),
    ("es-419", "dependencias seriales"),
    ("es-ES", "dependencias seriales"),
    ("fa", "وابستگی\u{200c}های ترتیبی"),
    ("fi", "sarjariippuvuuksien"),
    ("fr", "dépendances séquentielles"),
    ("gd", "eisimeileachdan shreathach"),
    ("he", "התלויות הסדרתיות"),
    ("hi", "क्रमिक निर्भरता"),
    ("hu", "soros függőségi"),
    ("id", "dependensi serial"),
    ("it", "dipendenze seriali"),
    ("ja", "直列依存関係"),
    ("ko", "직렬 종속성"),
    ("nb", "serielle avhengighetstilstand"),
    ("nl", "seriële afhankelijkheidsstatus"),
    ("pl", "szeregowych zależności"),
    ("pt-BR", "dependências seriais"),
    ("pt-PT", "dependências seriais"),
    ("ro", "dependențelor seriale"),
    ("ru", "последовательных зависимостей"),
    ("sv", "seriella beroendetillstånd"),
    ("th", "การขึ้นต่อกันแบบลำดับ"),
    ("tr", "seri bağımlılık durumu"),
    ("uk", "послідовних залежностей"),
    ("vi", "phụ thuộc tuần tự"),
    ("zh-Hans", "串行依赖状态"),
    ("zh-Hant", "序列相依性狀態"),
];

/// The superseded serial-only phrase for `tag`, when this change replaced one.
fn superseded_serial_phrase(tag: &str) -> Option<&'static str> {
    SUPERSEDED_SERIAL_PHRASES
        .iter()
        .find(|(candidate, _)| *candidate == tag)
        .map(|(_, phrase)| *phrase)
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

/// Every catalogue resolves the new message and no longer renders the old one.
///
/// A catalogue that merely inherits the English source would still render in
/// the fallback sweep, so this test builds each resource alone and requires
/// the lookup to succeed without defaults. The rendered text must interpolate
/// the probe path, must contain neither the raw key nor an unsubstituted
/// placeable, and must not contain the superseded serial-only phrase. Every
/// assertion names the offending tag.
#[test]
fn every_catalogue_replaces_the_serial_only_wording_without_fallback() -> Result<()> {
    let mut covered = 0usize;
    let mut replaced = 0usize;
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
        if let Some(phrase) = superseded_serial_phrase(entry.tag()) {
            ensure!(
                !rendered.contains(phrase),
                "locale {} still renders the superseded serial-only phrase {phrase:?}: {rendered:?}",
                entry.tag()
            );
            replaced += 1;
        }
        covered += 1;
    }
    ensure!(
        covered == EXPECTED_SHIPPED_LOCALE_COUNT,
        "the sweep covered {covered} locales, expected {EXPECTED_SHIPPED_LOCALE_COUNT}"
    );
    ensure!(
        replaced == SUPERSEDED_SERIAL_PHRASES.len(),
        "the sweep checked {replaced} superseded phrases, expected {}",
        SUPERSEDED_SERIAL_PHRASES.len()
    );
    ensure!(
        SUPERSEDED_SERIAL_PHRASES.len() == EXPECTED_SHIPPED_LOCALE_COUNT - 2,
        "expected {} non-lead catalogues in the superseded table, found {}",
        EXPECTED_SHIPPED_LOCALE_COUNT - 2,
        SUPERSEDED_SERIAL_PHRASES.len()
    );
    Ok(())
}
