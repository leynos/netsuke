//! Locale-aware helpers for CLI messaging.
//!
//! Builds Fluent-backed localizers from the catalogue registry in
//! [`crate::locale_catalogues`], layering the requested locale over the
//! English source catalogue so any message a translation has not yet covered
//! still renders. Catalogue selection is by exact tag with the registry's
//! documented fallback rules, so region and script variants stay distinct.

use crate::locale_catalogues::{self as locales, LocaleCatalogue};
use ortho_config::LanguageIdentifier;
use ortho_config::{
    FluentLocalizer, FluentLocalizerBuilder, LocalizationArgs, Localizer, NoOpLocalizer,
};
use std::str::FromStr;

/// Localizer that consults a primary catalogue before falling back to a
/// secondary one.
struct LayeredLocalizer {
    /// First tier of the lookup, consulted before the fallback.
    primary: Box<dyn Localizer>,
    /// Second tier consulted when the primary has no message.
    fallback: Box<dyn Localizer>,
}

impl LayeredLocalizer {
    /// Build a localizer layering `primary` over `fallback`.
    fn new(primary: Box<dyn Localizer>, fallback: Box<dyn Localizer>) -> Self {
        Self { primary, fallback }
    }
}

impl Localizer for LayeredLocalizer {
    fn lookup(
        &self,
        id: &str,
        args: Option<&ortho_config::LocalizationArgs<'_>>,
    ) -> Option<String> {
        self.primary
            .lookup(id, args)
            .or_else(|| self.fallback.lookup(id, args))
    }
}

/// The message `clap` reports for `--flag=`.
const TOO_MANY_VALUES_ID: &str = "clap-error-too-many-values";

/// The `$value` text restored for `--flag=`.
///
/// `clap` renders the empty value it reports the same way, so a diagnostic for
/// `--verbose=` keeps the shape of the one for `--verbose=false` instead of
/// ending in a separator with nothing after it.
const EMPTY_VALUE_TEXT: &str = "''";

/// Restores the empty value that `ortho_config` drops from clap's context.
///
/// `ortho_config` 0.12.0 omits every empty context value when it builds the
/// localization arguments, and `clap` reports `--flag=` as `TooManyValues` with
/// an empty `InvalidValue`. Formatting `clap-error-too-many-values` therefore
/// cannot resolve `$value`: the adapter logs a missing-translation warning and
/// falls back to clap's untranslated text. `TooManyValues` always carries an
/// `InvalidValue`, so an absent `value` here means an empty one, and restoring
/// it is what keeps the localized message reachable.
struct EmptyClapValueLocalizer {
    /// Localizer consulted once the arguments are complete.
    inner: Box<dyn Localizer>,
}

impl EmptyClapValueLocalizer {
    /// Wrap `inner` so `--flag=` keeps a resolvable `$value`.
    fn new(inner: Box<dyn Localizer>) -> Self {
        Self { inner }
    }
}

/// Whether `id` needs the empty `value` restored to format successfully.
///
/// Only `TooManyValues` is repaired here. A `ValueValidation` error for
/// `--option=` also loses its empty `value`, but Netsuke's value parsers
/// already localize that case to an option-specific message, and
/// `parse_with_localizer_from` deliberately keeps it rather than restoring a
/// placeholder that would replace the specific diagnostic with the generic
/// template. Other kinds keep whatever diagnostic their producer supplied.
fn needs_empty_value(id: &str, args: Option<&LocalizationArgs<'_>>) -> bool {
    id == TOO_MANY_VALUES_ID && args.is_some_and(|supplied| !supplied.contains_key("value"))
}

impl Localizer for EmptyClapValueLocalizer {
    fn lookup(&self, id: &str, args: Option<&LocalizationArgs<'_>>) -> Option<String> {
        if !needs_empty_value(id, args) {
            return self.inner.lookup(id, args);
        }
        let mut restored = args.cloned().unwrap_or_default();
        restored.insert("value", EMPTY_VALUE_TEXT.into());
        self.inner.lookup(id, Some(&restored))
    }

    fn locale(&self) -> Option<&LanguageIdentifier> {
        self.inner.locale()
    }
}

/// Parse a locale tag into a `LanguageIdentifier`, returning `None` when invalid.
fn parse_locale_identifier(locale: &str) -> Option<LanguageIdentifier> {
    LanguageIdentifier::from_str(locale).ok()
}

/// Build a localizer over the English source catalogue, degrading to a no-op
/// localizer when the embedded resources fail to load.
fn build_en_localizer() -> Box<dyn Localizer> {
    match FluentLocalizer::with_en_us_defaults([locales::source_catalogue().resource()]) {
        Ok(localizer) => Box::new(localizer) as Box<dyn Localizer>,
        Err(err) => {
            tracing::warn!(error = %err, "failed to load default localization resources");
            Box::new(NoOpLocalizer::new()) as Box<dyn Localizer>
        }
    }
}

/// Build a localizer from a consumer catalogue, returning `None` when the
/// resource fails to parse.
fn build_consumer_localizer(
    builder: FluentLocalizerBuilder,
    tag: &'static str,
    resource: &'static str,
) -> Option<Box<dyn Localizer>> {
    match builder
        .with_consumer_resources([resource])
        .disable_defaults()
        .try_build()
    {
        Ok(localizer) => Some(Box::new(localizer) as Box<dyn Localizer>),
        Err(err) => {
            // The build-time audit checks key parity but not Fluent syntax, so
            // a malformed catalogue first shows up here. Silence would look
            // like the locale simply having no translations.
            tracing::warn!(
                locale = tag,
                error = %err,
                "failed to load locale catalogue; falling back to the source locale"
            );
            None
        }
    }
}

/// Build a localizer for `catalogue`, layered over the English source copy.
///
/// `fallback` becomes the layered localizer's second tier. When the catalogue
/// itself fails to parse, it is handed straight back rather than rebuilt.
///
/// The bundle is built for the catalogue's own locale, not the requested one.
/// A request resolves to a catalogue that may name a different tag — `pt-AO`
/// serves European Portuguese — and Fluent takes plural rules and number
/// formatting from the bundle's locale. Building the bundle for `pt-AO` while
/// loading the `pt-PT` catalogue would pair one locale's messages with
/// another's rules.
fn build_layered_localizer(
    requested: &LanguageIdentifier,
    catalogue: &'static LocaleCatalogue,
    fallback: Box<dyn Localizer>,
) -> Box<dyn Localizer> {
    let locale = parse_locale_identifier(catalogue.tag()).unwrap_or_else(|| requested.clone());
    let builder = FluentLocalizer::builder(locale);
    match build_consumer_localizer(builder, catalogue.tag(), catalogue.resource()) {
        Some(primary) => Box::new(LayeredLocalizer::new(primary, fallback)),
        None => fallback,
    }
}

/// Whether resolution abandoned the requested language for the source one.
///
/// This is the case worth a warning: the user asked for a language Netsuke
/// does not ship and got English instead. The two ways of landing on the
/// source catalogue *without* leaving the requested language behind are ruled
/// out first, because warning about either would fire on correct input, and a
/// warning that fires on correct input trains readers to ignore it.
///
/// The tag is compared after normalization, since `en-us` parses to `en-US`;
/// and the language is compared as well as the tag, since bare `en` — or a
/// region English ships no catalogue for — resolves to the source catalogue
/// through the fallback policy working as intended. The source language is
/// read from the tag rather than written out, so moving the source locale
/// cannot leave a stale `en` behind here.
fn fell_back_from_another_language(
    locale: &LanguageIdentifier,
    catalogue: &LocaleCatalogue,
) -> bool {
    if catalogue.tag() != locales::SOURCE_LOCALE {
        return false;
    }
    // `LanguageIdentifier`'s comparison against a string parses the string, so
    // this is the normalized comparison without building one to throw away.
    if *locale == locales::SOURCE_LOCALE {
        return false;
    }
    locale.language.as_str() != locales::tag_language(locales::SOURCE_LOCALE)
}

/// Build a CLI localizer with an English fallback.
///
/// `preferred_locale` is matched against the catalogue registry; unsupported or
/// unparseable tags fall back to the English source catalogue.
///
/// # Examples
///
/// The returned localizer is self-contained — nothing global is installed —
/// so lookups can be compared across independently built instances.
///
/// ```
/// use netsuke::cli_localization::build_localizer;
/// use netsuke::localization::keys;
/// use ortho_config::Localizer;
///
/// // A shipped locale renders its own catalogue.
/// let french = build_localizer(Some("fr"));
/// let about = french.lookup(keys::CLI_ABOUT, None);
/// assert!(about.is_some_and(|text| text.contains("manifestes")));
///
/// // An unsupported locale falls back to the English source rendering.
/// let unsupported = build_localizer(Some("is-IS"));
/// let source = build_localizer(Some("en-US"));
/// assert_eq!(
///     unsupported.lookup(keys::CLI_ABOUT, None),
///     source.lookup(keys::CLI_ABOUT, None),
/// );
/// ```
#[must_use]
pub fn build_localizer(preferred_locale: Option<&str>) -> Box<dyn Localizer> {
    Box::new(EmptyClapValueLocalizer::new(build_catalogue_localizer(
        preferred_locale,
    )))
}

/// Select the catalogue localizer that [`build_localizer`] wraps.
fn build_catalogue_localizer(preferred_locale: Option<&str>) -> Box<dyn Localizer> {
    let fallback = build_en_localizer();
    let Some(preferred) = preferred_locale else {
        return fallback;
    };
    let Some(locale) = parse_locale_identifier(preferred) else {
        // A request that cannot be honoured at all: warned, not debugged, so a
        // run that silently falls back to English says so without `--verbose`.
        tracing::warn!(
            requested = preferred,
            effective = locales::SOURCE_LOCALE,
            reason = "unparseable",
            "locale request did not parse; falling back to the source locale"
        );
        return fallback;
    };

    let catalogue = locales::resolve_catalogue(&locale);
    if fell_back_from_another_language(&locale, catalogue) {
        // Asked for something specific and got English. That is the case a
        // user would report as a bug, so it has to be visible by default.
        tracing::warn!(
            requested = preferred,
            effective = locales::SOURCE_LOCALE,
            reason = "unsupported",
            "no catalogue for the requested locale; falling back to the source locale"
        );
        return fallback;
    }
    // A resolution that landed on a real catalogue is routine; the detail is
    // only wanted when tracing the choice.
    tracing::debug!(
        requested = preferred,
        effective = catalogue.tag(),
        "resolved locale catalogue"
    );
    if catalogue.tag() == locales::SOURCE_LOCALE {
        return fallback;
    }
    build_layered_localizer(&locale, catalogue, fallback)
}

#[cfg(test)]
mod tracing_tests;

#[cfg(all(test, netsuke_runtime))]
mod nested_fallback_tests;
