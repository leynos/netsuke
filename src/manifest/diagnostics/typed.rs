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
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    /// State the preview rule independently of the production helpers.
    fn expected_preview(raw: &str) -> String {
        let escaped: String = raw
            .chars()
            .map(|character| match character {
                '\n' => "\\n".to_owned(),
                '\r' => "\\r".to_owned(),
                '\t' => "\\t".to_owned(),
                control if is_unsafe(control) => format!("\\u{{{:x}}}", u32::from(control)),
                printable => printable.to_string(),
            })
            .collect();
        if escaped.chars().count() <= 128 {
            escaped
        } else {
            escaped.chars().take(127).chain(['…']).collect()
        }
    }

    /// Return whether a character may not reach a terminal unescaped.
    const fn is_unsafe(character: char) -> bool {
        matches!(
            character,
            '\0'..='\u{1f}'
                | '\u{7f}'..='\u{9f}'
                | '\u{61c}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
        )
    }

    /// Generate keys that reach past the path buffer at every UTF-8 alignment.
    ///
    /// The run of one repeated scalar carries the key across the buffer's end;
    /// the short ASCII pad shifts where that end falls within a scalar.
    fn key() -> impl Strategy<Value = String> {
        let scalar = || {
            prop_oneof![
                any::<char>(),
                prop::sample::select(vec!['\n', '\u{1b}', '\u{9b}', '\u{202e}', '\u{fffd}']),
            ]
        };
        let filler = prop::sample::select(vec!['a', 'é', '界', '🍐', '\u{fffd}', '\u{1b}']);
        let edge = || prop::collection::vec(scalar(), 0..4);
        let long =
            (0_usize..4, filler, 0_usize..600, edge()).prop_map(|(pad, repeated, count, tail)| {
                let mut key = "p".repeat(pad);
                key.extend(std::iter::repeat_n(repeated, count));
                key.extend(tail);
                key
            });
        prop_oneof![
            prop::collection::vec(scalar(), 0..160).prop_map(String::from_iter),
            long,
        ]
    }

    /// Check one preview against the independent rule and its safety bounds.
    fn check_preview(actual: &str, raw: &str) -> Result<(), TestCaseError> {
        prop_assert!(actual.chars().count() <= 128, "too long: {actual:?}");
        prop_assert!(!actual.chars().any(is_unsafe), "raw control: {actual:?}");
        prop_assert_eq!(actual, expected_preview(raw), "raw input: {:?}", raw);
        Ok(())
    }

    /// Four-byte scalars fill the path buffer fastest, at any byte alignment.
    #[rstest::rstest]
    fn path_preview_marks_a_cut_at_the_buffer_end(#[values(0, 1, 2, 3)] pad: usize) {
        let key = format!("{}{}", "p".repeat(pad), "🍐".repeat(200));
        let value = serde_json::json!({ (key.as_str()): false });
        let error = serde_path_to_error::deserialize::<_, BTreeMap<String, u32>>(value)
            .expect_err("a Boolean cannot supply the integer value");
        assert_eq!(
            path_preview(error.path()),
            expected_preview(&key),
            "cut path must be marked at pad {pad}"
        );
    }

    proptest! {
        /// A map key in the field path is previewed whole or visibly cut.
        #[test]
        fn path_previews_are_safe_bounded_and_marked(outer in key(), inner in key()) {
            let value = serde_json::json!({ (outer.as_str()): { (inner.as_str()): false } });
            let Err(error) = serde_path_to_error::deserialize::<
                _,
                BTreeMap<String, BTreeMap<String, u32>>,
            >(value) else {
                return Err(TestCaseError::fail("a Boolean cannot supply an integer"));
            };
            check_preview(&path_preview(error.path()), &format!("{outer}.{inner}"))?;
        }

        /// A Serde reason quoting an unknown key obeys the same rule.
        #[test]
        fn reason_previews_are_safe_bounded_and_marked(unknown in key()) {
            #[derive(Debug, serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Empty {}

            let value = serde_json::json!({ (unknown.as_str()): 1 });
            let Err(error) = serde_path_to_error::deserialize::<_, Empty>(value) else {
                return Err(TestCaseError::fail("the field is unknown"));
            };
            let raw = error.inner().to_string();
            let diagnostic = map_typed_error(error, &ManifestName::new("test"));
            let cause = std::error::Error::source(&*diagnostic).map(ToString::to_string);
            check_preview(cause.as_deref().unwrap_or_default(), &raw)?;
        }
    }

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
