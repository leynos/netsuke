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

/// The reviewed generated-build-state phrase for each non-lead catalogue.
///
/// These are distinctive core phrases from the reviewed wording, not whole
/// sentences, so a future correction can adjust surrounding grammar without
/// rewriting the table. The review of record is the independent GPT-6 Astra
/// review recorded on the pull request; native-speaker review was not
/// available. Pairing a positive anchor with the negative marker above proves
/// both that the old meaning is gone and that the new meaning is present.
const GENERATED_BUILD_STATE_ANCHORS: [(&str, &str); 33] = [
    ("ar", "حالة البناء المُنشأة"),
    ("cs", "vygenerovaný stav sestavení"),
    ("cy", "cyflwr adeiladu"),
    ("da", "genererede build-tilstand"),
    ("de", "generierten Build-Zustand"),
    ("el", "παραγόμενη κατάσταση δόμησης"),
    ("es-419", "estado de compilación generado"),
    ("es-ES", "estado de compilación generado"),
    ("fa", "وضعیت ساخت تولید\u{200c}شده"),
    ("fi", "luodun koontitilan"),
    ("fr", "état de build généré"),
    ("gd", "staid togail"),
    ("he", "מצב ה-Build שנוצר"),
    ("hi", "उत्पन्न बिल्ड स्थिति"),
    ("hu", "generált build-állapota"),
    ("id", "status build yang dihasilkan"),
    ("it", "stato di build generato"),
    ("ja", "Netsukeが生成するビルド状態"),
    ("ko", "생성된 빌드 상태"),
    ("nb", "genererte byggetilstand"),
    ("nl", "gegenereerde buildtoestand"),
    ("pl", "wygenerowanego stanu kompilacji"),
    ("pt-BR", "estado de build gerado"),
    ("pt-PT", "estado de compilação gerado"),
    ("ro", "starea de build generată"),
    ("ru", "сгенерированного состояния сборки"),
    ("sv", "tillståndsinformation som Netsuke genererar"),
    ("th", "สถานะการสร้างที่ Netsuke สร้างขึ้น"),
    ("tr", "oluşturulan derleme durumu"),
    ("uk", "згенерованого стану збирання"),
    ("vi", "trạng thái bản dựng do Netsuke tạo ra"),
    ("zh-Hans", "Netsuke生成的构建状态"),
    ("zh-Hant", "Netsuke 產生的建置狀態"),
];

/// The reviewed generated-build-state phrase for `tag`, when one applies.
fn generated_build_state_anchor(tag: &str) -> Option<&'static str> {
    GENERATED_BUILD_STATE_ANCHORS
        .iter()
        .find(|(candidate, _)| *candidate == tag)
        .map(|(_, anchor)| *anchor)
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
/// Builds a localizer with the English defaults disabled and returns the
/// normalized rendering. A missing message is an error: the fallback sweep
/// must not let the English source stand in for a translation.
fn render_catalogue_message(entry: &LocaleCatalogue) -> Result<String> {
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
    Ok(normalize_fluent_isolates(&raw))
}

/// Assert the rendering invariants every catalogue must satisfy.
fn assert_rendering_invariants(tag: &str, rendered: &str) -> Result<()> {
    ensure!(
        rendered.contains(PROBE_PATH),
        "locale {tag} rendered {rendered:?}, which does not interpolate the path"
    );
    ensure!(
        !rendered.contains(keys::NINJA_GEN_RESERVED_OUTPUT_PATH),
        "locale {tag} rendered the raw key instead of a message: {rendered:?}"
    );
    ensure!(
        !rendered.contains("{ $path }"),
        "locale {tag} rendered the placeable unsubstituted: {rendered:?}"
    );
    Ok(())
}

/// Assert that the superseded serial-only phrase, if any, is absent.
///
/// Returns whether this tag had a superseded phrase, so the caller can prove
/// the whole table was exercised.
fn assert_superseded_phrase_absent(tag: &str, rendered: &str) -> Result<bool> {
    let Some(phrase) = superseded_serial_phrase(tag) else {
        return Ok(false);
    };
    ensure!(
        !rendered.contains(phrase),
        "locale {tag} still renders the superseded serial-only phrase {phrase:?}: {rendered:?}"
    );
    Ok(true)
}

/// Assert that the reviewed generated-build-state anchor, if any, is present.
///
/// Returns whether this tag had a reviewed anchor, so the caller can prove the
/// whole table was exercised.
fn assert_generated_anchor_present(tag: &str, rendered: &str) -> Result<bool> {
    let Some(anchor) = generated_build_state_anchor(tag) else {
        return Ok(false);
    };
    ensure!(
        rendered.contains(anchor),
        "locale {tag} does not render the reviewed generated-build-state phrase {anchor:?}: {rendered:?}"
    );
    Ok(true)
}

/// Assert that the sweep covered every locale and both phrase tables.
fn assert_sweep_coverage(covered: usize, replaced: usize, anchored: usize) -> Result<()> {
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
    ensure!(
        anchored == GENERATED_BUILD_STATE_ANCHORS.len(),
        "the sweep checked {anchored} reviewed anchors, expected {}",
        GENERATED_BUILD_STATE_ANCHORS.len()
    );
    ensure!(
        GENERATED_BUILD_STATE_ANCHORS.len() == EXPECTED_SHIPPED_LOCALE_COUNT - 2,
        "expected {} non-lead catalogues in the anchor table, found {}",
        EXPECTED_SHIPPED_LOCALE_COUNT - 2,
        GENERATED_BUILD_STATE_ANCHORS.len()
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
    let mut covered = 0usize;
    let mut replaced = 0usize;
    let mut anchored = 0usize;
    for entry in SUPPORTED_LOCALES {
        let rendered = render_catalogue_message(entry)?;
        assert_rendering_invariants(entry.tag(), &rendered)?;
        replaced += usize::from(assert_superseded_phrase_absent(entry.tag(), &rendered)?);
        anchored += usize::from(assert_generated_anchor_present(entry.tag(), &rendered)?);
        covered += 1;
    }
    assert_sweep_coverage(covered, replaced, anchored)
}
