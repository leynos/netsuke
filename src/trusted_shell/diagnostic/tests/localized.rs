//! Sweep every translated catalogue with every diagnostic.
//!
//! The build-time audit already refuses a catalogue that misses a key or
//! interpolates a different variable set. This sweep proves the runtime
//! contract as well: each catalogue resolves the message and help behind every
//! class, retains the program-rendered identifiers, and is actually consulted
//! rather than silently falling back to English.

use super::assert_case;
use super::table::cases;
use crate::cli_localization::build_localizer;
use crate::locale_catalogues::SUPPORTED_LOCALES;
use crate::localization::set_localizer_for_tests;
use ortho_config::Localizer;
use std::sync::Arc;

/// Every translated catalogue supplies every message and keeps its identifiers.
#[test]
fn every_translated_catalogue_renders_every_diagnostic() {
    let _lock =
        test_support::localizer_test_lock().expect("the localizer test lock must be available");
    let rows = cases();
    assert_eq!(
        rows.len(),
        21,
        "the table must cover every diagnostic class and cause"
    );
    let english = {
        let _guard = set_localizer_for_tests(Arc::from(build_localizer(Some("en-US"))));
        rows.iter()
            .map(|case| case.diagnostic.to_string())
            .collect::<Vec<_>>()
    };
    let mut locales = 0usize;
    for catalogue in SUPPORTED_LOCALES {
        let tag = catalogue.tag();
        if tag.starts_with("en-") {
            continue;
        }
        let localizer: Arc<dyn Localizer> = Arc::from(build_localizer(Some(tag)));
        let _guard = set_localizer_for_tests(localizer);
        let translations = rows
            .iter()
            .zip(&english)
            .filter(|(case, english_text)| case.diagnostic.to_string() != **english_text)
            .count();
        for case in &rows {
            assert_case(case, tag);
        }
        assert!(
            translations > 0,
            "{tag} must render at least one diagnostic from its own catalogue"
        );
        locales += 1;
    }
    assert_eq!(
        locales, 33,
        "the sweep must cover every non-English catalogue"
    );
}
