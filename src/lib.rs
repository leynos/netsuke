//! Netsuke core library.
//!
//! This library provides the command line interface definitions and
//! helper functions for parsing `Netsukefile` manifests.

pub mod ast;
pub mod cli;
pub use cli::localization as cli_localization;
pub mod diagnostic_json;
pub(crate) mod diagnostics;
pub mod graph_view;
pub mod hasher;
pub mod hex;
mod host;
pub(crate) use host::matching as host_matching;
pub use host::pattern as host_pattern;
#[cfg(test)]
mod arbitrary_json_test_support;
pub mod ir;
mod json_envelope;
#[cfg(feature = "lint")]
pub mod lint;
mod load_error_text;
// The binary renders its human configuration errors through the library.
#[doc(hidden)]
pub use load_error_text::render_config_error;
mod locale;
pub use locale::{catalogues as locale_catalogues, resolution as locale_resolution};
pub mod localization;
pub mod manifest;
pub mod ninja_gen;
mod output;
pub use output::{mode as output_mode, plan as display_plan, prefs as output_prefs};
mod power_shell_location;
pub mod recipe_shell;
mod regular_file;
mod result_json;
pub mod runner;
pub mod shell_selection;
mod shell_word;
#[cfg(test)]
mod snapshot_test_support;
pub mod status;
pub mod stdlib;
mod terminal_text;
#[cfg(test)]
pub(crate) mod test_tracing_capture;
pub mod theme;
mod trusted_shell;
