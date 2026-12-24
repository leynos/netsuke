//! Adapts typed manifest conversion failures into bounded diagnostics.
//!
//! Serde quotes manifest keys in both its field path and its message, so every
//! rendered form of a failure is escaped and bounded here. The deserializer's
//! own error stays reachable through [`ManifestConversionError::original`] but
//! is deliberately kept off the `source()` chain, which renderers print.

use super::{ManifestName, structure_error};
use crate::terminal_text::{bound_scalars, terminal_safe};
use miette::Diagnostic;
use std::borrow::Cow;
use std::io::Write as _;
use thiserror::Error;

/// Largest number of Unicode scalar values shown for one path or reason.
const PREVIEW_SCALARS: usize = 128;

/// The visible cause of a typed manifest conversion failure.
///
/// It displays a localized or escaped and bounded reason. Find it on an
/// error's cause chain to inspect the untouched deserializer failure.
///
/// # Examples
///
/// ```rust
/// use netsuke::manifest::{self, ManifestConversionError};
///
/// let yaml = "netsuke_version: '1.0.0'\ntargets: []\ndefaults: [5]";
/// let error = manifest::from_str(yaml).expect_err("5 is not a string");
/// let cause = error
///     .chain()
///     .find_map(|cause| cause.downcast_ref::<ManifestConversionError>())
///     .expect("typed conversion cause");
/// assert!(cause.original().is_data());
/// ```
#[derive(Debug, Error)]
#[error("{reason}")]
pub struct ManifestConversionError {
    /// Text that is safe to show.
    reason: String,
    /// Deserializer failure as raised, which may quote hostile keys.
    original: serde_json::Error,
}

impl ManifestConversionError {
    /// Borrow the deserializer failure.
    ///
    /// Its message is neither localized, escaped, nor bounded, so do not show
    /// it to a user.
    #[must_use]
    pub const fn original(&self) -> &serde_json::Error {
        &self.original
    }
}

/// Report an expanded field such as `rules[0].name` without inventing a YAML span.
pub(in crate::manifest) fn map_typed_error(
    error: serde_path_to_error::Error<serde_json::Error>,
    name: &ManifestName,
) -> Box<dyn Diagnostic + Send + Sync + 'static> {
    let reason = crate::manifest::registration::localize_recipe_error(error.inner())
        .unwrap_or_else(|| preview(&error.inner().to_string()).into_owned());
    let details = if error.path().iter().len() == 0 {
        reason.clone()
    } else {
        format!("{}: {reason}", path_preview(error.path()))
    };
    let cause = ManifestConversionError {
        reason,
        original: error.into_inner(),
    };
    structure_error(cause, name, details)
}

/// Escape terminal controls, then bound the result.
fn preview(text: &str) -> Cow<'_, str> {
    match terminal_safe(text) {
        Cow::Borrowed(safe) => bound_scalars(safe, PREVIEW_SCALARS),
        Cow::Owned(safe) => Cow::Owned(bound_scalars(&safe, PREVIEW_SCALARS).into_owned()),
    }
}

/// Preview a field path without first allocating its full spelling.
fn path_preview(path: &serde_path_to_error::Path) -> String {
    // A full buffer contains more than 128 scalars even with four-byte UTF-8.
    // The preview discards any incomplete trailing scalar.
    const CAPACITY: usize = 4 * (PREVIEW_SCALARS + 1);
    let mut buffer = [0_u8; CAPACITY];
    let mut output = &mut buffer[..];
    let bytes = match write!(output, "{path}") {
        Ok(()) => CAPACITY - output.len(),
        Err(_) => buffer.len(),
    };
    preview(&String::from_utf8_lossy(buffer.split_at(bytes).0)).into_owned()
}

#[cfg(test)]
mod tests {
    //! Verify typed conversion paths, causes, and preview bounds.
    use super::*;

    /// The production loader names the field and keeps the deserializer error.
    #[rstest::rstest]
    #[case("targets: []\ndefaults: [ok, 5]", "defaults[1]")]
    #[case("targets: []\nrules: [{name: 4, command: echo}]", "rules[0].name")]
    fn typed_failures_keep_the_path_and_json_cause(#[case] body: &str, #[case] path: &str) {
        let yaml = format!("netsuke_version: '1.0.0'\n{body}\n");
        let error = crate::manifest::from_str(&yaml).expect_err("wrong field type should fail");
        let chain = format!("{error:#}");
        assert!(chain.contains(path), "expected {path} in {chain}");
        let cause = error
            .chain()
            .find_map(|link| link.downcast_ref::<ManifestConversionError>());
        assert!(
            cause.is_some_and(|found| found.original().is_data()),
            "missing Serde cause in {chain}"
        );
    }

    /// An embedder's alternate rendering stays bounded, yet the key survives.
    #[test]
    fn hostile_key_is_bounded_on_the_chain_and_whole_in_the_original() {
        let key = format!("{}SENTINEL", "k".repeat(600));
        let yaml = format!("netsuke_version: '1.0.0'\ntargets: []\n{key}: 1\n");
        let error = crate::manifest::from_str(&yaml).expect_err("unknown field should fail");
        let chain = format!("{error:#}");
        assert!(!chain.contains("SENTINEL"), "unbounded chain: {chain}");
        let original = error
            .chain()
            .find_map(|link| link.downcast_ref::<ManifestConversionError>())
            .map(|cause| cause.original().to_string());
        assert!(
            original.is_some_and(|text| text.contains(&key)),
            "the original error must keep the key"
        );
    }

    #[test]
    fn typed_map_key_is_escaped_and_bounded() {
        let key = format!("x\n{}end", "🍐".repeat(256));
        let value = serde_json::json!({ (key): false });
        let error =
            serde_path_to_error::deserialize::<_, std::collections::BTreeMap<String, u32>>(value)
                .expect_err("a Boolean cannot supply the integer value");
        let message = map_typed_error(error, &ManifestName::new("test")).to_string();
        let preview = format!("x\\n{}…", "🍐".repeat(124));
        assert!(
            message.contains(&preview),
            "missing bounded key in {message}"
        );
        assert!(!message.contains("🍐end"), "key suffix leaked in {message}");
    }
}
