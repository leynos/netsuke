//! Render a configuration-load error for a person reading a terminal.
//!
//! A configuration error mixes framing written by `OrthoConfig` with text the
//! project controls. This module tells them apart from the typed error, never
//! from the rendered wording: it writes the framing and its line breaks
//! itself, and passes every other piece through [`terminal_safe`]. A variant
//! it does not take apart is escaped whole, so it can flatten a report but
//! cannot forge a line. JSON diagnostics and tracing fields do not come here.

use std::{error::Error, fmt::Display};

use ortho_config::{OrthoError, figment, toml};

use crate::terminal_text::terminal_safe;

mod toml_excerpt;

#[cfg(test)]
mod tests;

/// Render a configuration error as terminal-safe text, keeping its layout.
///
/// Text carrying no terminal control renders exactly as its `Display` form,
/// except that the carets of a TOML excerpt mark characters where the parser
/// counts bytes.
/// This is for the `netsuke` binary only and is not a supported library API.
///
/// # Examples
///
/// ```
/// let error = std::io::Error::other("first\nsecond");
/// assert_eq!(netsuke::render_config_error(&error), r"first\nsecond");
/// ```
#[must_use]
pub fn render_config_error(error: &(dyn Error + 'static)) -> String {
    error
        .downcast_ref::<OrthoError>()
        .map_or_else(|| leaf(&error), render_ortho)
}

/// Escape one piece of untrusted text, line breaks included.
fn leaf(value: &impl Display) -> String {
    terminal_safe(&value.to_string()).into_owned()
}

/// Rebuild the trusted framing of the variants that carry layout.
fn render_ortho(error: &OrthoError) -> String {
    match error {
        OrthoError::Aggregate(errors) => {
            let members: Vec<String> = errors
                .iter()
                .zip(1_usize..)
                .map(|(member, number)| format!("{number}: {}", render_ortho(member)))
                .collect();
            format!("multiple configuration errors:\n{}", members.join("\n"))
        }
        OrthoError::File { path, source } => format!(
            "Configuration file error in '{}': {}",
            leaf(&path.display()),
            render_source(source.as_ref())
        ),
        OrthoError::Gathering(source) => {
            format!("Failed to gather configuration: {}", render_figment(source))
        }
        OrthoError::Merge { source } => format!(
            "Failed to merge CLI with configuration: {}",
            render_figment(source)
        ),
        other => leaf(other),
    }
}

/// Render the cause of a file error according to its concrete type.
fn render_source(source: &(dyn Error + Send + Sync + 'static)) -> String {
    if let Some(error) = source.downcast_ref::<toml::de::Error>() {
        return toml_excerpt::render(error);
    }
    source
        .downcast_ref::<figment::Error>()
        .map_or_else(|| leaf(&source), render_figment)
}

/// Render a `figment` error chain, one escaped error per line.
fn render_figment(error: &figment::Error) -> String {
    let errors: Vec<String> = error.clone().into_iter().map(|one| leaf(&one)).collect();
    errors.join("\n")
}
