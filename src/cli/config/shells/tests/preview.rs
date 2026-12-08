//! Bounding and escaping rules for text rendered into diagnostics.
//!
//! These rules protect a terminal from operator-supplied text that is long or
//! contains control sequences. The startup suite proves the declaring path
//! reaches a real diagnostic through a real configuration load, but a
//! filesystem cannot carry every input these rules exist for: Windows refuses a
//! directory name containing a control character. Stating the rules directly
//! here keeps them exercised on every platform, and keeps the integration case
//! to the input a filesystem can hold everywhere.
//!
//! Every case counts emitted UTF-8 bytes: escape spellings, framing quotes, and
//! the truncation marker. None of the C0, C1, or bidi controls listed here is
//! left raw by `char::escape_debug`, so this suite records the terminal-safety
//! guarantee issue #1028 relies on rather than adding a second sanitizer.

use super::super::preview::{Framing, bounded, escape_preview, preview};
use rstest::rstest;

/// Emitted-byte ceiling the production wrappers promise for one value.
const PRODUCTION_CAP: usize = 64;

/// The visible marker appended when a preview omits input.
const MARKER: &str = "…";

/// Render `text` and assert the emitted-byte bound every preview shares.
fn rendered_within(text: &str, cap: usize, framing: Framing) -> String {
    let rendered = escape_preview(text, cap, framing);
    assert!(
        rendered.len() <= cap,
        "{framing:?} preview of {text:?} emitted {} bytes, over the {cap}-byte cap: {rendered:?}",
        rendered.len()
    );
    rendered
}

/// Render control characters so a diagnostic stays on one line.
#[test]
fn bounded_escapes_control_characters() {
    assert_eq!(
        bounded("odd\u{7}directory"),
        "odd\\u{7}directory",
        "a C0 control must use its visible escape spelling"
    );
    assert_eq!(
        bounded("first\nsecond"),
        "first\\nsecond",
        "a newline must not break the diagnostic across lines"
    );
}

/// Quote a preview so it is distinguishable from the surrounding message.
#[test]
fn preview_is_quoted() {
    assert_eq!(
        preview("odd\u{7}"),
        "\"odd\\u{7}\"",
        "a quoted preview must escape its content inside the frame"
    );
}

/// Degrade a bare preview cap by cap, down to an empty string.
#[rstest]
#[case::zero(0, "")]
#[case::one_byte(1, "")]
#[case::two_bytes(2, "")]
#[case::marker_only(3, "…")]
#[case::one_scalar_and_marker(4, "a…")]
#[case::two_scalars_and_marker(5, "ab…")]
#[case::exact_fit(6, "abcdef")]
#[case::production_cap(PRODUCTION_CAP, "abcdef")]
fn bare_previews_degrade_by_cap(#[case] cap: usize, #[case] expected: &str) {
    let rendered = rendered_within("abcdef", cap, Framing::Bare);
    assert_eq!(rendered, expected, "unexpected bare preview at cap {cap}");
}

/// Degrade a quoted preview cap by cap, keeping the marker inside the frame.
#[rstest]
#[case::zero(0, "")]
#[case::one_byte(1, "")]
#[case::two_bytes(2, "")]
#[case::bare_marker(3, "…")]
#[case::bare_marker_with_room(4, "…")]
#[case::framed_marker(5, "\"…\"")]
#[case::one_scalar_and_marker(6, "\"a…\"")]
#[case::two_scalars_and_marker(7, "\"ab…\"")]
#[case::exact_fit(8, "\"abcdef\"")]
#[case::production_cap(PRODUCTION_CAP, "\"abcdef\"")]
fn quoted_previews_degrade_by_cap(#[case] cap: usize, #[case] expected: &str) {
    let rendered = rendered_within("abcdef", cap, Framing::Quoted);
    assert_eq!(rendered, expected, "unexpected quoted preview at cap {cap}");
}

/// Leave an exact fit whole and unmarked in both framings.
#[rstest]
#[case::bare_ascii("abc", 3, Framing::Bare, "abc")]
#[case::bare_multibyte("é", 2, Framing::Bare, "é")]
#[case::quoted_ascii("abc", 5, Framing::Quoted, "\"abc\"")]
#[case::quoted_multibyte("é", 4, Framing::Quoted, "\"é\"")]
#[case::empty_quoted("", 2, Framing::Quoted, "\"\"")]
#[case::empty_quoted_too_small("", 1, Framing::Quoted, "")]
#[case::empty_bare("", 0, Framing::Bare, "")]
#[case::bare_escape("\u{7}", 6, Framing::Bare, "\\u{7}")]
#[case::quoted_escape("\u{7}", 8, Framing::Quoted, "\"\\u{7}\"")]
fn exact_fits_gain_no_marker(
    #[case] text: &str,
    #[case] cap: usize,
    #[case] framing: Framing,
    #[case] expected: &str,
) {
    let rendered = rendered_within(text, cap, framing);
    assert_eq!(rendered, expected, "unexpected exact fit at cap {cap}");
    assert!(
        !rendered.contains(MARKER),
        "an exact fit must not gain a false truncation marker: {rendered:?}"
    );
}

/// Emit one scalar's complete escape spelling, or omit it whole.
#[rstest]
#[case::c0_bell('\u{7}', "\\u{7}")]
#[case::c0_null('\0', "\\0")]
#[case::c1_nel('\u{85}', "\\u{85}")]
#[case::c1_csi('\u{9b}', "\\u{9b}")]
#[case::bidi_alm('\u{061C}', "\\u{61c}")]
#[case::bidi_lrm('\u{200E}', "\\u{200e}")]
#[case::bidi_rlo('\u{202E}', "\\u{202e}")]
#[case::bidi_lri('\u{2066}', "\\u{2066}")]
#[case::double_quote('"', "\\\"")]
#[case::single_quote('\'', "\\'")]
#[case::backslash('\\', "\\\\")]
#[case::multibyte('🦀', "🦀")]
#[case::combining_mark('\u{301}', "\\u{301}")]
fn single_scalar_spellings_stay_whole(#[case] scalar: char, #[case] escaped: &str) {
    let text = String::from(scalar);
    let bare_cap = escaped.len();
    assert_eq!(
        rendered_within(&text, bare_cap, Framing::Bare),
        escaped,
        "the whole spelling of {scalar:?} must fit its own byte length"
    );

    let short_bare = rendered_within(&text, bare_cap - 1, Framing::Bare);
    assert!(
        short_bare.is_empty() || short_bare == MARKER,
        "one byte short must omit the whole spelling, not split it: {short_bare:?}"
    );

    let quoted_cap = escaped.len() + 2;
    assert_eq!(
        rendered_within(&text, quoted_cap, Framing::Quoted),
        format!("\"{escaped}\""),
        "the quoted spelling of {scalar:?} must fit its own byte length plus quotes"
    );
    let short_quoted = rendered_within(&text, quoted_cap - 1, Framing::Quoted);
    assert!(
        short_quoted.is_empty() || short_quoted == MARKER || short_quoted == "\"…\"",
        "a quoted cap one byte short must omit the whole spelling: {short_quoted:?}"
    );
}

/// Keep every listed terminal control escaped at every cap and in both frames.
#[test]
fn listed_terminal_controls_are_never_emitted_raw() {
    let controls = [
        '\0', '\u{7}', '\u{1b}', '\u{7f}', '\u{85}', '\u{9b}', '\u{061C}', '\u{200E}', '\u{200F}',
        '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}',
        '\u{2068}', '\u{2069}',
    ];
    let text: String = controls.iter().copied().collect();
    for cap in 0..=PRODUCTION_CAP {
        for framing in [Framing::Bare, Framing::Quoted] {
            let rendered = rendered_within(&text, cap, framing);
            for control in controls {
                assert!(
                    !rendered.contains(control),
                    "cap {cap} with {framing:?} framing emitted {control:?} raw: {rendered:?}"
                );
            }
        }
    }
}

/// Mark an escape-heavy value once when it is truncated, never mid-escape.
#[rstest]
#[case::zero(0)]
#[case::one(1)]
#[case::two(2)]
#[case::three(3)]
#[case::four(4)]
#[case::five(5)]
#[case::six(6)]
#[case::seven(7)]
#[case::eight(8)]
#[case::nine(9)]
#[case::ten(10)]
fn escape_heavy_values_obey_the_bound(#[case] cap: usize) {
    let text = "\u{1b}[31mred\u{1b}[0m\u{202E}reversed\u{7}\n";
    for framing in [Framing::Bare, Framing::Quoted] {
        let rendered = rendered_within(text, cap, framing);
        let marker_count = rendered.matches(MARKER).count();
        assert!(
            marker_count <= 1,
            "a truncated preview must append the marker once: {rendered:?}"
        );
        assert!(
            !rendered.contains('\u{1b}') && !rendered.contains('\u{202E}'),
            "escape-heavy input must not reach the terminal raw: {rendered:?}"
        );
    }
}

/// Treat a literal trailing ellipsis as content rather than as a marker.
#[test]
fn a_literal_trailing_ellipsis_is_not_double_marked() {
    let exact = format!("{}…", "x".repeat(PRODUCTION_CAP - MARKER.len()));
    let rendered = rendered_within(&exact, PRODUCTION_CAP, Framing::Bare);
    assert_eq!(
        rendered.matches(MARKER).count(),
        1,
        "an exact fit whose content ends in an ellipsis must not append a second"
    );

    let overlong = format!("{}…", "x".repeat(PRODUCTION_CAP));
    let truncated = rendered_within(&overlong, PRODUCTION_CAP, Framing::Bare);
    assert_eq!(
        truncated.len(),
        PRODUCTION_CAP,
        "the truncated preview must fill its emitted-byte budget"
    );
    assert!(
        truncated.ends_with(MARKER),
        "the omitted literal ellipsis must leave the marker last: {truncated:?}"
    );
    assert_eq!(
        truncated.matches(MARKER).count(),
        1,
        "truncation appends one marker even when the input held one"
    );
}

/// Cap the production wrappers at the same emitted-byte contract.
#[test]
fn production_wrappers_use_the_emitted_byte_cap() {
    let at_cap = "x".repeat(PRODUCTION_CAP);
    assert_eq!(
        bounded(&at_cap),
        at_cap,
        "a bare value at the cap must not be truncated"
    );

    let quoted_at_cap = "x".repeat(PRODUCTION_CAP - 2);
    assert_eq!(
        preview(&quoted_at_cap),
        format!("\"{quoted_at_cap}\""),
        "a quoted value whose frame reaches the cap must not be truncated"
    );

    let truncated = preview(&"x".repeat(PRODUCTION_CAP - 1));
    assert_eq!(
        truncated.len(),
        PRODUCTION_CAP,
        "a quoted preview may not exceed the emitted-byte cap"
    );
    assert!(
        truncated.ends_with(&format!("{MARKER}\"")),
        "the marker must sit inside the closing quote: {truncated:?}"
    );
    assert_eq!(
        truncated.matches(MARKER).count(),
        1,
        "truncation appends exactly one marker"
    );
}
