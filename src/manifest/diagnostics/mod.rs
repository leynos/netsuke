//! Translates manifest parsing errors into actionable diagnostics.
//!
//! This module wraps raw parser outputs in domain-friendly types:
//! [`ManifestSource`] retains the YAML content, [`ManifestName`] labels the
//! origin, and mapping helpers (e.g. [`map_yaml_error`], [`map_data_error`])
//! convert parser and deserialization failures into rich [`miette`]
//! diagnostics with spans, hints, and stable diagnostic codes.
//
// Module-level suppression for version-dependent lint false positives from
// miette/thiserror derive macros.
//
// Rationale:
// - The `unused_assignments` lint fires in some Rust versions but not others
//   due to generated code in the derive macros. Since `#[expect]` fails when
//   the lint doesn't fire, and `unfulfilled_lint_expectations` cannot itself
//   be expected, we must use `#[allow]` here.
// - The `clippy::allow_attributes` lints complain about using `#[allow]`
//   itself, creating a circular dependency—scoping the suppression to item
//   level with `#[allow]` would still trigger these same clippy lints.
//
// FIXME: Once upstream miette/thiserror fixes the version-dependent behaviour,
// remove this module-level suppression and replace with item-level
// `#[expect(..., reason = "...")]` on the two Error derives (`ManifestError`
// and `DataError`).
#![allow(
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    unused_assignments
)]

use crate::localization::{self, LocalizedMessage, keys};
use crate::manifest::schema_version::{SUPPORTED, SchemaVersionRejection};
use miette::Diagnostic;
use thiserror::Error;

mod yaml;

pub use yaml::map_yaml_error;

/// YAML source content for a manifest.
///
/// # Examples
/// ```rust
/// use netsuke::manifest::ManifestSource;
/// let source = ManifestSource::from("foo: 1");
/// assert_eq!(source.as_str(), "foo: 1");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ManifestSource(String);

impl ManifestSource {
    /// Construct a new manifest source buffer from any owned string type.
    #[must_use]
    pub fn new(src: impl Into<String>) -> Self {
        Self(src.into())
    }

    /// View the stored source contents as a string slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl From<&str> for ManifestSource {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for ManifestSource {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl AsRef<str> for ManifestSource {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl std::fmt::Display for ManifestSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_str())
    }
}

/// Display name for a manifest source used in diagnostics.
///
/// # Examples
/// ```rust
/// use netsuke::manifest::ManifestName;
/// let name = ManifestName::new("Netsukefile");
/// assert_eq!(name.as_str(), "Netsukefile");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ManifestName(String);

impl ManifestName {
    /// Construct a diagnostic label describing the manifest being processed.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Access the label as a borrowed string slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl From<&str> for ManifestName {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for ManifestName {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl AsRef<str> for ManifestName {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl std::fmt::Display for ManifestName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_str())
    }
}

/// Error raised when manifest parsing fails.
///
/// # Examples
/// ```rust
/// use miette::MietteDiagnostic;
/// use netsuke::manifest::ManifestError;
/// use netsuke::localization::{self, keys};
///
/// let msg = localization::message(keys::MANIFEST_PARSE);
/// let err = ManifestError::Parse {
///     source: Box::new(MietteDiagnostic::new("bad manifest")),
///     message: msg.clone(),
/// };
/// // Match on the variant to verify fields without asserting on message text
/// if let ManifestError::Parse { message, .. } = &err {
///     assert_eq!(message.to_string(), msg.to_string());
/// }
/// ```
#[derive(Debug, Error, Diagnostic)]
pub enum ManifestError {
    /// Manifest parsing failed and produced the supplied diagnostic.
    #[error("{message}")]
    #[diagnostic(code(netsuke::manifest::parse))]
    Parse {
        /// Underlying diagnostic reported by the parser or validator.
        #[source]
        #[diagnostic_source]
        source: Box<dyn Diagnostic + Send + Sync + 'static>,
        /// Localized parse summary.
        message: LocalizedMessage,
    },
}

/// Diagnostic for a `serde_json` data-structure error.
#[derive(Debug, Error, Diagnostic)]
#[error("{message}")]
#[diagnostic(code(netsuke::manifest::structure))]
struct DataDiagnostic {
    /// Underlying `serde_json` deserialization error.
    #[source]
    source: serde_json::Error,
    /// Localized diagnostic message.
    message: LocalizedMessage,
}

/// A safe diagnostic for a rejected manifest schema declaration.
#[derive(Debug, Error, Diagnostic)]
#[error("{message}")]
#[diagnostic(code(netsuke::manifest::schema_version), help("{help}"))]
struct SchemaVersionDiagnostic {
    /// Localized explanation of the schema-version rejection.
    message: LocalizedMessage,
    /// Localized remedy that names the supported declaration shape.
    help: LocalizedMessage,
}

/// Map schema-version policy facts to a localized coded diagnostic.
///
/// # Examples
///
/// ```ignore
/// use miette::Diagnostic;
///
/// let diagnostic = map_schema_version_error(
///     SchemaVersionRejection::Unsupported { major: 1, minor: 1 },
///     &ManifestName::new("Netsukefile"),
/// );
/// assert_eq!(diagnostic.code().unwrap().to_string(), "netsuke::manifest::schema_version");
/// ```
pub(super) fn map_schema_version_error(
    rejection: SchemaVersionRejection,
    name: &ManifestName,
) -> Box<dyn Diagnostic + Send + Sync + 'static> {
    let message = match rejection {
        SchemaVersionRejection::Missing => {
            localization::message(keys::MANIFEST_SCHEMA_VERSION_MISSING)
        }
        SchemaVersionRejection::NotAString
        | SchemaVersionRejection::Invalid
        | SchemaVersionRejection::NotCanonical => {
            localization::message(keys::MANIFEST_SCHEMA_VERSION_INVALID)
        }
        SchemaVersionRejection::Unsupported { major, minor } => {
            localization::message(keys::MANIFEST_SCHEMA_VERSION_UNSUPPORTED)
                .with_arg("name", name.as_str())
                .with_arg("declared", format!("{major}.{minor}"))
                .with_arg(
                    "supported",
                    format!("{}.{}", SUPPORTED.major, SUPPORTED.max_minor),
                )
        }
    };
    Box::new(SchemaVersionDiagnostic {
        message,
        help: localization::message(keys::MANIFEST_SCHEMA_VERSION_HELP),
    })
}

/// Map a [`serde_json`] structural error into a diagnostic without a source
/// span. `serde_json` does not report byte offsets for data validation
/// failures, so the resulting diagnostic only carries the manifest name and
/// error message.
#[must_use]
pub fn map_data_error(
    err: serde_json::Error,
    name: &ManifestName,
) -> Box<dyn Diagnostic + Send + Sync + 'static> {
    let details = err.to_string();
    structure_error(err, name, details)
}

/// Report an expanded field such as `rules[0].name` without inventing a YAML span.
pub(super) fn map_typed_error(
    error: serde_path_to_error::Error<serde_json::Error>,
    name: &ManifestName,
) -> Box<dyn Diagnostic + Send + Sync + 'static> {
    use crate::terminal_text::{bound_scalars, terminal_safe};
    use std::io::Write as _;

    let details = super::registration::localize_recipe_error(error.inner());
    let context = if error.path().iter().len() == 0 {
        details
    } else {
        // A full buffer contains more than 128 scalars even with four-byte UTF-8.
        // The preview discards any incomplete trailing scalar.
        const CAPACITY: usize = 4 * 129;
        let mut buffer = [0_u8; CAPACITY];
        let mut output = &mut buffer[..];
        let bytes = match write!(output, "{}", error.path()) {
            Ok(()) => CAPACITY - output.len(),
            Err(_) => buffer.len(),
        };
        let path = String::from_utf8_lossy(buffer.split_at(bytes).0);
        let escaped = terminal_safe(&path);
        format!("{}: {details}", bound_scalars(&escaped, 128))
    };
    structure_error(error.into_inner(), name, context)
}

/// Pair localized structural details with the original deserializer failure.
fn structure_error(
    err: serde_json::Error,
    name: &ManifestName,
    details: String,
) -> Box<dyn Diagnostic + Send + Sync + 'static> {
    let message = localization::message(keys::MANIFEST_STRUCTURE_ERROR)
        .with_arg("name", name.as_ref())
        .with_arg("details", details);
    Box::new(DataDiagnostic {
        source: err,
        message,
    })
}

#[cfg(test)]
mod tests {
    //! Unit tests for manifest diagnostic construction and rendering.
    use super::*;
    use anyhow::{Context, Result, ensure};
    use miette::Diagnostic;
    use serde_json::Value;
    use test_support::{localizer_test_lock, set_en_localizer};

    #[test]
    fn map_data_error_formats_message_and_code() -> Result<()> {
        let _lock = localizer_test_lock().expect("localizer test lock poisoned");
        let _guard = set_en_localizer();
        let name = ManifestName::new("test.json");
        let err = serde_json::from_str::<Value>("{\"key\":}")
            .expect_err("expected serde_json parse error");
        let details = err.to_string();
        let diag = map_data_error(err, &name);
        let message = diag.to_string();
        let expected = localization::message(keys::MANIFEST_STRUCTURE_ERROR)
            .with_arg("name", "test.json")
            .with_arg("details", details)
            .to_string();
        ensure!(message == expected, "unexpected message: {message}");
        let code = diag
            .code()
            .map(|c| c.to_string())
            .context("structure diagnostic should expose a code")?;
        ensure!(
            code == "netsuke::manifest::structure",
            "unexpected diagnostic code {code}"
        );
        Ok(())
    }

    #[test]
    fn map_data_error_is_wrapped_by_manifest_error() -> Result<()> {
        let _lock = localizer_test_lock().expect("localizer test lock poisoned");
        let _guard = set_en_localizer();
        let name = ManifestName::new("example");
        let err = serde_json::from_str::<Value>("not json")
            .expect_err("expected serde_json parse failure");
        let diag = map_data_error(err, &name);
        let wrapped = ManifestError::Parse {
            source: diag,
            message: localization::message(keys::MANIFEST_PARSE),
        };
        let expected = localization::message(keys::MANIFEST_PARSE).to_string();
        ensure!(
            wrapped.to_string() == expected,
            "unexpected outer error message: {wrapped}"
        );
        let parse_code = wrapped
            .code()
            .map(|c| c.to_string())
            .context("parse diagnostic should expose a code")?;
        ensure!(
            parse_code == "netsuke::manifest::parse",
            "unexpected parse diagnostic code {parse_code}"
        );
        let inner_code = match &wrapped {
            ManifestError::Parse { source, .. } => source
                .code()
                .map(|c| c.to_string())
                .context("source diagnostic should have a code")?,
        };
        ensure!(
            inner_code == "netsuke::manifest::structure",
            "unexpected inner diagnostic code {inner_code}"
        );
        Ok(())
    }

    #[rstest::rstest]
    #[case("targets: []\ndefaults: [ok, 5]", "defaults[1]")]
    #[case("targets: []\nrules: [{name: 4, command: echo}]", "rules[0].name")]
    fn typed_failures_keep_the_path_and_json_cause(#[case] body: &str, #[case] path: &str) {
        let yaml = format!("netsuke_version: '1.0.0'\n{body}\n");
        let error = crate::manifest::from_str(&yaml).expect_err("wrong field type should fail");
        let chain = format!("{error:#}");
        assert!(chain.contains(path), "expected {path} in {chain}");
        assert!(
            error
                .chain()
                .any(<dyn std::error::Error>::is::<serde_json::Error>),
            "missing Serde cause in {chain}"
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
