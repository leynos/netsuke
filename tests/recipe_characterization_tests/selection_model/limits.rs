//! The bound on the selector names a rejection reports.
//!
//! `IrGenError::MultipleRules` carries a sample of the selector rather than the
//! whole list, so the model that specifies lowering must apply the same bound.
//! It lives apart from the model so the model's module stays within the
//! file-size limit, and it is public because the contract test compares the two
//! samples.

/// How many rule names `IrGenError::MultipleRules` retains.
///
/// The production constant is crate-private, so this mirrors the published
/// bound rather than importing it; `selector_names_are_bounded` pins that the
/// two still agree for a long selector.
pub const MAX_REPORTED_SELECTOR_NAMES: usize = 8;

/// Sort a selector's names and keep the bounded sample production reports.
///
/// Duplicates are retained, as they are in the production sample, and the
/// omitted count is not part of the payload: the rendered message states it.
pub(super) fn bounded_sample(names: &[String]) -> Vec<String> {
    let mut sorted = names.to_vec();
    sorted.sort();
    sorted.truncate(MAX_REPORTED_SELECTOR_NAMES);
    sorted
}
