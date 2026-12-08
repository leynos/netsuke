//! Property tests for the emitted-byte preview contract.
//!
//! An independent oracle escapes every scalar with `char::escape_debug` and
//! then applies the published framing and degrade order. The production
//! escaper must agree across generated Unicode, every cap through the working
//! range, and both framings. The oracle deliberately builds the full escaped
//! value; the production implementation may not.

use super::super::preview::{Framing, bounded, escape_preview, preview};
use proptest::prelude::*;

/// Emitted-byte ceiling the production wrappers promise for one value.
const PRODUCTION_CAP: usize = 64;

/// Visible marker appended when a preview omits input.
const MARKER: &str = "…";

/// Return the opening and closing delimiter for `framing`.
fn delimiters(framing: Framing) -> (&'static str, &'static str) {
    match framing {
        Framing::Quoted => ("\"", "\""),
        Framing::Bare => ("", ""),
    }
}

/// Independently compute the published preview for `text` at `cap`.
fn oracle(text: &str, cap: usize, framing: Framing) -> String {
    let (open, close) = delimiters(framing);
    let full: String = text.chars().flat_map(char::escape_debug).collect();
    if open.len() + full.len() + close.len() <= cap {
        return format!("{open}{full}{close}");
    }
    degraded_or_prefix(text, cap, framing)
}

/// Compute the truncated or degraded form when `text` does not fit.
fn degraded_or_prefix(text: &str, cap: usize, framing: Framing) -> String {
    let (open, close) = delimiters(framing);
    let content_capacity = cap.saturating_sub(open.len() + close.len());
    if content_capacity < MARKER.len() {
        return degraded(cap);
    }
    let prefix = fitting_prefix(text, content_capacity - MARKER.len());
    format!("{open}{prefix}{MARKER}{close}")
}

/// Emit the bare marker a cap too small for a framed value allows.
fn degraded(cap: usize) -> String {
    if cap >= MARKER.len() {
        MARKER.to_owned()
    } else {
        String::new()
    }
}

/// Build the longest whole-unit escaped prefix within `capacity` bytes.
fn fitting_prefix(text: &str, capacity: usize) -> String {
    let mut prefix = String::new();
    for character in text.chars() {
        let unit: String = character.escape_debug().collect();
        if prefix.len() + unit.len() > capacity {
            break;
        }
        prefix.push_str(&unit);
    }
    prefix
}

/// Generate one scalar weighted toward the categories a preview must survive.
fn weighted_scalar() -> impl Strategy<Value = char> {
    prop_oneof![
        4 => prop::char::range('a', 'z'),
        2 => prop::char::range('0', '9'),
        2 => prop::sample::select(vec!['\\', '"', '\'', '…', 'é', '界', '🦀']),
        2 => (0_u8..=0x1f).prop_map(char::from),
        1 => (0x7f_u8..=0x9f).prop_map(char::from),
        1 => prop::sample::select(vec![
            '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
            '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ]),
        2 => any::<char>(),
    ]
}

/// Collect a generated scalar sequence into the input string.
fn text_from(scalars: &[char]) -> String {
    scalars.iter().copied().collect()
}

proptest! {
    /// Agree with the oracle at every generated input and cap.
    #[test]
    fn emitted_previews_match_the_independent_oracle(
        scalars in prop::collection::vec(weighted_scalar(), 0..=40),
        cap in 0_usize..=96,
        quoted in any::<bool>(),
    ) {
        let text = text_from(&scalars);
        let framing = if quoted { Framing::Quoted } else { Framing::Bare };
        let rendered = escape_preview(&text, cap, framing);

        prop_assert_eq!(
            &rendered,
            &oracle(&text, cap, framing),
            "preview of {:?} at cap {} with {:?} framing",
            text,
            cap,
            framing
        );
        prop_assert!(
            rendered.len() <= cap,
            "preview of {:?} emitted {} bytes over a cap of {}",
            text,
            rendered.len(),
            cap
        );
    }

    /// Keep a truncated preview's marker inside its frame and after a whole unit.
    #[test]
    fn truncation_keeps_whole_units_and_places_the_marker_inside(
        scalars in prop::collection::vec(weighted_scalar(), 1..=40),
        cap in 0_usize..=96,
        quoted in any::<bool>(),
    ) {
        let text = text_from(&scalars);
        let framing = if quoted { Framing::Quoted } else { Framing::Bare };
        let (open, close) = match framing {
            Framing::Quoted => ("\"", "\""),
            Framing::Bare => ("", ""),
        };
        let rendered = escape_preview(&text, cap, framing);
        let full: String = text.chars().flat_map(char::escape_debug).collect();
        let frame_bytes = open.len() + close.len();
        let content_capacity = cap.saturating_sub(frame_bytes);

        if content_capacity < MARKER.len() {
            prop_assert!(
                rendered.is_empty() || rendered == MARKER,
                "a cap too small for a framed marker must degrade to a bare marker or nothing: {:?}",
                rendered
            );
        } else if frame_bytes + full.len() <= cap {
            prop_assert_eq!(
                rendered,
                format!("{open}{full}{close}"),
                "a full fit must retain the whole escaped value"
            );
        } else {
            prop_assert!(
                rendered.ends_with(&format!("{MARKER}{close}")),
                "a truncated preview must end with the marker inside its frame: {:?}",
                rendered
            );
            let prefix = rendered
                .strip_prefix(open)
                .and_then(|rest| rest.strip_suffix(close))
                .and_then(|rest| rest.strip_suffix(MARKER))
                .expect("a truncated preview must frame a whole-unit prefix");
            prop_assert!(
                full.starts_with(prefix),
                "the marker must follow a whole-unit prefix: {:?} of {:?}",
                prefix,
                full
            );
            let next = full.get(prefix.len()..).unwrap_or_default();
            prop_assert!(
                !next.is_empty(),
                "an unmarked preview must already hold the whole value"
            );
        }
    }

    /// Route both production wrappers through the shared emitted-byte escaper.
    #[test]
    fn wrappers_match_the_explicit_framings(
        scalars in prop::collection::vec(weighted_scalar(), 0..=40),
    ) {
        let text = text_from(&scalars);
        prop_assert_eq!(
            bounded(&text),
            escape_preview(&text, PRODUCTION_CAP, Framing::Bare),
            "the bare wrapper must use the production cap"
        );
        prop_assert_eq!(
            preview(&text),
            escape_preview(&text, PRODUCTION_CAP, Framing::Quoted),
            "the quoted wrapper must use the production cap"
        );

        let full: String = text.chars().flat_map(char::escape_debug).collect();
        if full.len() <= PRODUCTION_CAP {
            prop_assert_eq!(
                bounded(&text),
                full.as_str(),
                "a bare value that fits must be emitted whole"
            );
        }
        if full.len() + 2 <= PRODUCTION_CAP {
            prop_assert_eq!(
                preview(&text),
                format!("\"{full}\""),
                "a quoted value that fits must be emitted whole"
            );
        }
    }
}

/// Exercise a long, control-heavy input at every cap in the working range.
#[test]
fn a_long_mixed_control_input_obeys_every_cap() {
    let alphabet = ['a', '\u{1b}', 'é', '🦀', '\n', '\u{202E}', '\\', '"', '…'];
    let text: String = alphabet.iter().copied().cycle().take(200).collect();

    for cap in 0..=96 {
        for framing in [Framing::Bare, Framing::Quoted] {
            let rendered = escape_preview(&text, cap, framing);
            assert_eq!(
                rendered,
                oracle(&text, cap, framing),
                "mixed-control input diverged at cap {cap} with {framing:?} framing"
            );
            assert!(
                rendered.len() <= cap,
                "mixed-control input emitted {} bytes over a {cap}-byte cap",
                rendered.len()
            );
        }
    }
}
