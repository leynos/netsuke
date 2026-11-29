//! Content checks over every catalogue in the locale registry.
//!
//! These read the embedded catalogue text rather than rendering messages, so
//! they cover properties the build-time audit does not: the CLDR plural
//! categories each locale declares, the bidi marking right-to-left catalogues
//! rely on, and the guarantee that a translation is not simply a copy of the
//! English source.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use netsuke::locale_catalogues::{LocaleCatalogue, SOURCE_LOCALE, SUPPORTED_LOCALES, catalogue};

/// Message used to demonstrate plural handling in every catalogue.
const PLURAL_EXAMPLE: &str = "example.files_processed";

/// Locales whose copy may legitimately match the English source, because they
/// are English.
const ENGLISH_LOCALES: [&str; 2] = ["en-GB", SOURCE_LOCALE];

/// Embedded catalogue text for `tag`.
///
/// # Errors
///
/// Returns an error when the tag is absent from the locale registry.
fn catalogue_text(tag: &str) -> Result<&'static str> {
    catalogue(tag)
        .map(LocaleCatalogue::resource)
        .with_context(|| format!("{tag} should be in the locale registry"))
}

/// Extract a complete message value, including space-indented continuations.
///
/// Keep this textual helper local to catalogue-content checks. The build audit
/// separately validates catalogue syntax; blank lines do not end a pattern,
/// and an indented `#` is pattern text rather than a comment.
fn message_value(text: &str, key: &str) -> Option<String> {
    let mut lines = text.lines();
    let first_line = lines.find_map(|line| {
        let (id, value) = line.split_once('=')?;
        (id.trim_end() == key).then_some(value)
    })?;
    let value = std::iter::once(first_line)
        .chain(lines.take_while(|line| line.trim().is_empty() || line.starts_with(' ')))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");
    Some(value.trim().to_owned())
}

/// Whether `value` opens a `select` expression.
fn opens_select(value: &str) -> bool {
    value.ends_with("->")
}

/// Collect the CLDR variants a `select` expression declares, and whether each
/// carries the `*` default marker.
///
/// The scan runs in two passes over one iterator: find the line defining
/// `key`, then read variant lines until the closing brace. Only a `select`
/// opens a variant block — a plain message with the same key yields the empty
/// map rather than letting the scan run on and collect the categories of
/// whichever `select` came next.
///
/// Variant lines look like `[one] …` or `*[other] …`. The marker is recorded
/// rather than trimmed away: Fluent falls back to the *starred* variant, so a
/// catalogue offering a plain `[other]` has no default at all and must not
/// pass for one. Numeric selectors such as `[0]` are exact matches rather than
/// CLDR categories, so they are skipped.
fn plural_variants(text: &str, key: &str) -> BTreeMap<String, bool> {
    let mut lines = text.lines().map(str::trim);
    let Some((_, value)) =
        lines.find_map(|trimmed| trimmed.split_once('=').filter(|(id, _)| id.trim() == key))
    else {
        return BTreeMap::new();
    };
    if !opens_select(value.trim()) {
        return BTreeMap::new();
    }
    lines
        .take_while(|trimmed| *trimmed != "}")
        .filter_map(|trimmed| {
            let starred = trimmed.starts_with('*');
            let name = trimmed
                .trim_start_matches('*')
                .strip_prefix('[')?
                .split(']')
                .next()?;
            (!name.chars().all(|ch| ch.is_ascii_digit())).then(|| (name.to_owned(), starred))
        })
        .collect()
}

/// The CLDR categories a `select` expression declares, marker aside.
fn plural_categories(text: &str, key: &str) -> BTreeSet<String> {
    plural_variants(text, key).into_keys().collect()
}

fn categories(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// The CLDR cardinal plural categories each shipped locale must declare.
///
/// Fluent selects variants through `intl_pluralrules` (7.0.2, per
/// `Cargo.lock`), so these are that crate's cardinal categories rather than
/// any newer CLDR release. Revisit the table when that dependency is bumped.
///
/// The Romance locales carry `one`/`other` only. CLDR also defines `many` for
/// French, Spanish, Italian and Portuguese, but solely for large round numbers
/// in compact notation ("2 millions"); Netsuke counts files and errors as
/// plain integers, which never select it.
const PLURAL_CATEGORIES: &[(&str, &[&str])] = &[
    ("ar", &["zero", "one", "two", "few", "many", "other"]),
    ("cs", &["one", "few", "many", "other"]),
    ("cy", &["zero", "one", "two", "few", "many", "other"]),
    ("da", &["one", "other"]),
    ("de", &["one", "other"]),
    ("el", &["one", "other"]),
    ("en-GB", &["one", "other"]),
    ("en-US", &["one", "other"]),
    ("es-419", &["one", "other"]),
    ("es-ES", &["one", "other"]),
    ("fa", &["one", "other"]),
    ("fi", &["one", "other"]),
    ("fr", &["one", "other"]),
    ("gd", &["one", "two", "few", "other"]),
    // intl_pluralrules 7.0.2 implements CLDR 37, which gives Hebrew four
    // cardinal categories: one, two, many, and other.
    ("he", &["one", "two", "many", "other"]),
    ("hi", &["one", "other"]),
    // Hungarian keeps the noun singular after a numeral, so both variants read
    // alike, but CLDR still defines `one` and a catalogue must offer it.
    ("hu", &["one", "other"]),
    ("id", &["other"]),
    ("it", &["one", "other"]),
    ("ja", &["other"]),
    ("ko", &["other"]),
    ("nb", &["one", "other"]),
    ("nl", &["one", "other"]),
    ("pl", &["one", "few", "many", "other"]),
    ("pt-BR", &["one", "other"]),
    ("pt-PT", &["one", "other"]),
    ("ro", &["one", "few", "other"]),
    ("ru", &["one", "few", "many", "other"]),
    ("sv", &["one", "other"]),
    ("th", &["other"]),
    ("tr", &["one", "other"]),
    ("uk", &["one", "few", "many", "other"]),
    ("vi", &["other"]),
    ("zh-Hans", &["other"]),
    ("zh-Hant", &["other"]),
];

/// The table must name every shipped locale, or a catalogue could ship with
/// the wrong categories and never be checked.
#[test]
fn the_plural_table_covers_every_registry_locale() -> Result<()> {
    let tabled: BTreeSet<&str> = PLURAL_CATEGORIES.iter().map(|(tag, _)| *tag).collect();
    for entry in SUPPORTED_LOCALES {
        ensure!(
            tabled.contains(entry.tag()),
            "{} has no entry in PLURAL_CATEGORIES",
            entry.tag()
        );
    }
    ensure!(
        tabled.len() == SUPPORTED_LOCALES.len(),
        "PLURAL_CATEGORIES has {} entries for {} locales",
        tabled.len(),
        SUPPORTED_LOCALES.len()
    );
    Ok(())
}

/// Every locale must declare exactly the CLDR plural categories its language
/// uses; a translator who drops `few` from Polish silently loses a form.
#[test]
fn plural_examples_declare_the_language_categories() -> Result<()> {
    for (tag, expected) in PLURAL_CATEGORIES {
        let found = plural_categories(catalogue_text(tag)?, PLURAL_EXAMPLE);
        ensure!(
            found == categories(expected),
            concat!(
                "{tag} declares the CLDR plural categories {found:?} ",
                "for {PLURAL_EXAMPLE}, expected {expected:?}"
            )
        );
    }
    Ok(())
}

/// Every catalogue's plural example must offer the `other` default, which
/// Fluent falls back to when no category matches.
///
/// The variant has to be starred. Fluent resolves the fallback by the marker,
/// not by the name, so a plain `[other]` leaves the message with no default
/// and is a parse error rather than a working catalogue.
#[test]
fn every_plural_example_offers_the_default_variant() {
    for entry in SUPPORTED_LOCALES {
        let found = plural_variants(entry.resource(), PLURAL_EXAMPLE);
        assert!(
            found.get("other") == Some(&true),
            "{} must declare the default `*[other]` variant, found {found:?}",
            entry.tag()
        );
    }
}

/// A catalogue that merely copies the English source is not a translation.
#[test]
fn translations_are_not_copies_of_the_source() -> Result<()> {
    let source = catalogue_text(SOURCE_LOCALE)?;
    let sampled = ["cli.about", "manifest.parse", "status.state.pending"];
    let translated_locales = SUPPORTED_LOCALES
        .iter()
        .filter(|entry| !ENGLISH_LOCALES.contains(&entry.tag()));
    for entry in translated_locales {
        for key in sampled {
            let translated = message_value(entry.resource(), key);
            ensure!(
                translated.is_some() && translated != message_value(source, key),
                "{}: {key} still matches the English source",
                entry.tag()
            );
        }
    }
    Ok(())
}

/// Netsuke identifiers that users type must survive translation verbatim.
#[test]
fn catalogues_preserve_netsuke_identifiers() {
    for entry in SUPPORTED_LOCALES {
        let text = entry.resource();
        for token in ["cwd_mode", "with_suffix", "group_by", "ninja -t clean"] {
            assert!(
                text.contains(token),
                "{} should keep the identifier `{token}` untranslated",
                entry.tag()
            );
        }
    }
}

/// A key that names a plain message must not borrow a later `select`'s
/// categories.
///
/// This is the failure the two-pass scan exists to prevent: the requested key
/// is found, is not a `select`, and the scan stops there rather than running
/// on into `other.plural`.
#[test]
fn a_matching_non_select_message_yields_no_categories() -> Result<()> {
    let catalogue = concat!(
        "wanted.key = Just a message.\n",
        "other.plural = { $count ->\n",
        "    [one] One.\n",
        "   *[other] Many.\n",
        "}\n",
    );
    let found = plural_categories(catalogue, "wanted.key");
    ensure!(found.is_empty(), "expected no categories, got {found:?}");
    Ok(())
}

/// A key absent from the catalogue yields nothing rather than the first
/// `select` it happens to meet.
#[test]
fn an_absent_key_yields_no_categories() -> Result<()> {
    let catalogue = "other.plural = { $count ->\n    [one] One.\n   *[other] Many.\n}\n";
    let found = plural_categories(catalogue, "wanted.key");
    ensure!(found.is_empty(), "expected no categories, got {found:?}");
    Ok(())
}

/// Named selectors are collected; numeric ones are exact matches, not CLDR
/// categories, so they are skipped. The default `*` marker is not part of the
/// name.
#[test]
fn named_selectors_are_collected_and_numeric_ones_skipped() -> Result<()> {
    let catalogue = concat!(
        "wanted.key = { $count ->\n",
        "    [0] None at all.\n",
        "    [one] One.\n",
        "    [few] A few.\n",
        "   *[other] Many.\n",
        "}\n",
    );
    let found = plural_categories(catalogue, "wanted.key");
    ensure!(
        found == categories(&["few", "one", "other"]),
        "expected the named categories only, got {found:?}"
    );
    Ok(())
}

/// The scan stops at the closing brace, so a `select` defined after the
/// requested one contributes nothing.
#[test]
fn the_scan_terminates_at_the_closing_brace() -> Result<()> {
    let catalogue = concat!(
        "wanted.key = { $count ->\n",
        "    [one] One.\n",
        "   *[other] Many.\n",
        "}\n",
        "later.plural = { $count ->\n",
        "    [two] Two.\n",
        "   *[other] Many.\n",
        "}\n",
    );
    let found = plural_categories(catalogue, "wanted.key");
    ensure!(
        found == categories(&["one", "other"]),
        "expected only the requested select's categories, got {found:?}"
    );
    Ok(())
}

#[test]
fn every_rejection_reason_has_a_translation() -> Result<()> {
    let source = catalogue_text(SOURCE_LOCALE)?;
    let prefixes = [
        "ir.invalid_command_reason.",
        "ir.heredoc_delimiter_reason.",
        "ir.heredoc_boundary_reason.",
    ];
    let reason_keys: Vec<_> = netsuke::localization::ALL_KEYS
        .iter()
        .filter(|key| prefixes.iter().any(|prefix| key.starts_with(prefix)))
        .collect();
    ensure!(
        reason_keys.len() == 19,
        "the catalogue check must cover all 19 bounded reasons, found {}",
        reason_keys.len()
    );
    for entry in SUPPORTED_LOCALES {
        for key in &reason_keys {
            let english = message_value(source, key)
                .with_context(|| format!("the English source must define {key}"))?;
            let translated = message_value(entry.resource(), key)
                .with_context(|| format!("{} must define {key}", entry.tag()))?;
            ensure!(
                !translated.is_empty() && !translated.contains('{'),
                "{}: {key} must be a nonempty, variable-free reason",
                entry.tag()
            );
            if ENGLISH_LOCALES.contains(&entry.tag()) {
                ensure!(
                    translated == english,
                    "{}: {key} must preserve English text",
                    entry.tag()
                );
            } else {
                ensure!(
                    translated != english,
                    "{}: {key} still matches English",
                    entry.tag()
                );
            }
        }
    }
    Ok(())
}

#[rstest::rstest]
#[case::single_line("reason = translated\n", "translated")]
#[case::continuation(
    "reason = translated\n    { $unexpected }\n",
    "translated\n{ $unexpected }"
)]
#[case::blank_line(
    "reason = translated\n\n    { $unexpected }\n",
    "translated\n\n{ $unexpected }"
)]
#[case::indented_hash(
    "reason = translated\n    # { $unexpected }\n",
    "translated\n# { $unexpected }"
)]
#[case::next_message("reason = translated\nnext = { $other }\n", "translated")]
#[case::indented_assignment("    reason = wrong\nreason = right\n", "right")]
fn complete_message_values_preserve_continuations(#[case] source: &str, #[case] expected: &str) {
    assert_eq!(
        message_value(source, "reason").as_deref(),
        Some(expected),
        "the complete reason value must include continuations and exclude other entries"
    );
}
