//! Windows device-name classification for generated sidecar names.
//!
//! Windows resolves the DOS device namespace before the filesystem, so a
//! sidecar named after a device cannot be created however well it matches the
//! generated name shape. The retention properties in
//! `super::retention_proptests` filter against this rule; the directed cases
//! here pin the rule itself, and the property check there compares generated
//! names against a literal device set so a weakened predicate cannot pass both.
//!
//! The rule is Microsoft's: the compared text is everything before the first
//! `.`, ASCII letter case is ignored, and the reserved families are `CON`,
//! `PRN`, `AUX`, `NUL`, plus `COM` or `LPT` followed by exactly one of `1`–`9`
//! or the superscript digits `¹`, `²` and `³`. `COM0` and `COM10` are ordinary
//! names.

use rstest::rstest;

/// Return whether `name` names a Windows device rather than a file.
///
/// Windows resolves a device name in every directory, in any letter case, and
/// regardless of what follows it: the compared text is everything before the
/// first `.`, so `prn.dd`, `PrN` and `nul.tar.gz` all name devices, and
/// `prn.dd` cannot be created as a sidecar however well it matches the
/// generated shape. Only the four bare stems are reachable from the generated
/// `[a-z]{1,4}` base, and the numbered families keep the predicate correct if
/// that shape ever widens.
pub(super) fn is_windows_device_name(name: &str) -> bool {
    /// Report whether `stem` is a device name ignoring letter case.
    fn is_device_stem(stem: &str) -> bool {
        let is_bare_device = ["con", "prn", "aux", "nul"]
            .iter()
            .any(|device| stem.eq_ignore_ascii_case(device));
        let is_numbered_device = ["com", "lpt"].iter().any(|prefix| {
            stem.get(..prefix.len())
                .is_some_and(|device| device.eq_ignore_ascii_case(prefix))
                && stem
                    .get(prefix.len()..)
                    .is_some_and(is_single_device_number)
        });
        is_bare_device || is_numbered_device
    }

    /// Report whether `number` names exactly one device in its family.
    ///
    /// Microsoft lists the superscript forms beside the digits, so `COM¹` and
    /// `COM1` name the same device while `COM10` names none.
    fn is_single_device_number(number: &str) -> bool {
        matches!(
            number,
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
    }

    let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
    is_device_stem(stem)
}

/// Device names are recognized in every spelling Windows accepts.
///
/// The extension, its absence, the letter case and the position of the first
/// dot must all leave the stem classified as a device: each of these forms has
/// failed to materialize on a Windows host or is documented as equivalent to
/// the bare device name.
#[rstest]
#[case::con("con.dd")]
#[case::prn("prn.dd")]
#[case::aux("aux.dd")]
#[case::nul("nul.dd")]
#[case::com1("com1.dd")]
#[case::com9("com9.dd")]
#[case::lpt1("lpt1.dd")]
#[case::lpt9("lpt9.dd")]
#[case::mixed_case("PrN.dd")]
#[case::uppercase("NUL.DD")]
#[case::mixed_case_numbered("Com1.dd")]
#[case::other_extension("prn.txt")]
#[case::multiple_extensions("nul.tar.gz")]
#[case::stem_before_first_dot("prn.txt.dd")]
#[case::superscript_one("com¹.dd")]
#[case::superscript_three("lpt³.dd")]
#[case::without_extension("aux")]
fn device_names_are_recognized(#[case] name: &str) {
    assert!(
        is_windows_device_name(name),
        "{name} must be classified as a Windows device name"
    );
}

/// Near misses stay ordinary sidecar names.
///
/// A predicate that accepted these would silently shrink the generated domain,
/// which is why they are as important as the device cases above.
#[rstest]
#[case::zero("com0.dd")]
#[case::two_digits("com10.dd")]
#[case::longer_base("printer.dd")]
#[case::prefixed_base("conx.dd")]
#[case::similar_base("prnx.dd")]
#[case::shorter_base("co.dd")]
fn ordinary_names_are_not_devices(#[case] name: &str) {
    assert!(
        !is_windows_device_name(name),
        "{name} must remain an ordinary sidecar name"
    );
}
