//! Exercise per-key fallback when only the outer diagnostic is translated.

use super::{FluentLocalizer, LayeredLocalizer, build_localizer};
use crate::localization::{keys, message};
use ortho_config::Localizer;
use test_support::fluent::normalize_fluent_isolates;

#[test]
fn missing_nested_translation_uses_english_without_replacing_outer_translation() {
    let sparse = FluentLocalizer::builder("fr".parse().expect("French locale must parse"))
        .with_consumer_resources([
            "ir.invalid_command = Interpolation de commande non valide : { $reason }.",
        ])
        .disable_defaults()
        .try_build()
        .expect("the sparse French diagnostic must parse");
    assert!(
        sparse
            .lookup(keys::IR_INVALID_COMMAND_REASON_UNMATCHED_BACKTICK, None)
            .is_none(),
        "the primary catalogue must lack the nested reason to exercise fallback"
    );
    let layered = LayeredLocalizer::new(Box::new(sparse), build_localizer(Some("en-US")));
    let rendered = message(keys::IR_INVALID_COMMAND)
        .with_message(
            "reason",
            message(keys::IR_INVALID_COMMAND_REASON_UNMATCHED_BACKTICK),
        )
        .render_with(&layered);
    assert_eq!(
        normalize_fluent_isolates(&rendered),
        "Interpolation de commande non valide : unmatched backtick.",
        "the nested key must fall back independently of the translated outer key"
    );
}
