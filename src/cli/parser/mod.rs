//! Localisation-aware parsing helpers for the CLI command schema.
//!
//! [`super::command`] owns [`Cli`] and its Clap definitions. This module
//! localises that schema, installs validation parsers for every typed argument,
//! and provides [`parse_with_localizer_from`] for downstream
//! processing.
//!
//! **Pipeline position:** parsing layer.
//!
//! - Receives raw `OsStr` arguments from the process entry point.
//! - Delegates value validation to [`super::parsing`] helpers.
//! - Returns a `Cli`/`ArgMatches` pair consumed by [`super::merge`].
//!
//! [`LocalizedValueParser`]: super::value_parser::LocalizedValueParser

use camino::Utf8PathBuf;
use clap::builder::{TypedValueParser, ValueParser};
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{ArgMatches, ColorChoice, CommandFactory, FromArgMatches};
use ortho_config::{LocalizationArgs, Localizer, localize_clap_error_with_command};
use std::ffi::{OsStr, OsString};
use std::sync::Arc;

use super::command::Cli;
use super::parsing::{
    parse_accessibility_policy, parse_color_policy, parse_emoji_policy, parse_host_pattern,
    parse_jobs, parse_locale, parse_progress_policy, parse_scheme, parse_utf8_path,
};
use super::policy::values::{
    accessibility_policy_possible_values, colour_policy_possible_values,
    emoji_policy_possible_values, progress_policy_possible_values,
};
use super::value_parser::LocalizedValueParser;
use crate::cli::l10n::localize_command;
pub use crate::cli::l10n::{colour_hint_from_args, json_hint_from_args, locale_hint_from_args};
use crate::cli_localization::build_localizer;
use crate::localization::keys;

/// A Clap parser that keeps an argument's raw `OsStr` until UTF-8 path
/// validation can emit a localized diagnostic.
#[derive(Clone)]
struct LocalizedUtf8PathParser {
    /// Shared localizer used to format the path validation message.
    localizer: Arc<dyn Localizer>,
    /// Localization key for this argument's non-UTF-8 diagnostic.
    key: &'static str,
    /// English fallback when the active locale has no matching message.
    fallback: &'static str,
}

impl LocalizedUtf8PathParser {
    /// Construct a parser for one UTF-8-only CLI path argument.
    fn new(localizer: Arc<dyn Localizer>, key: &'static str, fallback: &'static str) -> Self {
        Self {
            localizer,
            key,
            fallback,
        }
    }
}

impl TypedValueParser for LocalizedUtf8PathParser {
    type Value = Utf8PathBuf;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        _arg: Option<&clap::Arg>,
        value: &OsStr,
    ) -> Result<Self::Value, clap::Error> {
        let mut command = cmd.clone();
        parse_utf8_path(self.localizer.as_ref(), value, self.key, self.fallback)
            .map_err(|error| command.error(ErrorKind::ValueValidation, error))
    }
}

/// Return the localized message for `key`, or `fallback` when no translation exists.
pub(super) fn validation_message(
    localizer: &dyn Localizer,
    key: &'static str,
    args: Option<&LocalizationArgs<'_>>,
    fallback: &str,
) -> String {
    localizer.message(key, args, fallback)
}

/// Parse CLI arguments with localized Clap output.
///
/// Returns both the parsed CLI struct and the `ArgMatches` required for
/// configuration merging.
///
/// # Errors
///
/// Returns a `clap::Error` with localization applied when parsing fails.
pub fn parse_with_localizer_from<I, T>(
    iter: I,
    localizer: &Arc<dyn Localizer>,
    color_choice: ColorChoice,
) -> Result<(Cli, ArgMatches), clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let mut command = configured_command(Some(localizer)).color(color_choice);
    let active_localizer = localizer.as_ref();
    let matches = command
        .try_get_matches_from_mut(iter)
        .map_err(|error| localize_parse_error(error, active_localizer, &command))?;
    let cli = Cli::from_arg_matches(&matches).map_err(|error| {
        localize_parse_error(error.with_cmd(&command), active_localizer, &command)
    })?;
    Ok((cli, matches))
}

/// Localize a `clap` error, keeping the validator's reason for a rejection.
///
/// `ortho_config` replaces the first line of the rendered error with the
/// catalogue template. For a rejected value that template names only the
/// argument and value, so a Netsuke validator's localized reason would be lost.
/// [`LocalizedValueParser`] records that reason as `Custom` context, and it is
/// printed on the line below the template. Errors from clap's own typed parsers
/// carry no such context, so their English explanation is not appended to a
/// translated message.
///
/// An empty value is the exception. `ortho_config` forwards `clap` context into
/// Fluent arguments but drops empty strings, so a `ValueValidation` error from
/// an option written as `--option=` reaches the localizer without a `value`
/// argument. The `clap-error-value-validation` template cannot interpolate
/// `{ $value }` in that state; the lookup returns the fallback and logs a
/// missing-translation warning even though every catalogue defines the key.
/// Restoring a placeholder value would render the generic template in place of
/// the validator's specific message, so the error is returned as produced.
/// Netsuke's validators already localize the empty case
/// (`cli.validation.locale.empty` and friends); for clap's own parsers the
/// stock diagnostic is preserved.
fn localize_parse_error(
    error: clap::Error,
    localizer: &dyn Localizer,
    command: &clap::Command,
) -> clap::Error {
    if is_empty_value_validation(&error) {
        return error;
    }
    let Some(headline_probe) = reason_below_headline(&error, command) else {
        return localize_clap_error_with_command(error, localizer, Some(command));
    };
    let translated = localize_clap_error_with_command(headline_probe, localizer, Some(command));
    // A catalogue miss hands the probe back, context intact; a translation
    // is a new error without any.
    if translated.get(ContextKind::InvalidValue).is_some() {
        error
    } else {
        translated
    }
}

/// Rebuild a validator's rejection with its reason on the second line.
///
/// Returns `None` for an error that records no validator reason. The first line
/// is left empty for the catalogue template to fill, so `ortho_config` carries
/// the whole reason, however many lines it spans, over with the usage text.
fn reason_below_headline(error: &clap::Error, command: &clap::Command) -> Option<clap::Error> {
    let Some(ContextValue::String(reason)) = error.get(ContextKind::Custom) else {
        return None;
    };
    let mut probe = command
        .clone()
        .error(error.kind(), format_args!("\n{reason}"));
    for kind in [ContextKind::InvalidArg, ContextKind::InvalidValue] {
        if let Some(value) = error.get(kind) {
            probe.insert(kind, value.clone());
        }
    }
    Some(probe)
}

/// Report whether `error` is a value-validation failure for an empty value.
///
/// Both context shapes are checked. `ortho_config` joins a multi-value list
/// with `", "` before testing for emptiness, so such a list is lost only when
/// every entry is empty; a mixed list still renders the joined value.
fn is_empty_value_validation(error: &clap::Error) -> bool {
    if error.kind() != ErrorKind::ValueValidation {
        return false;
    }
    match error.get(ContextKind::InvalidValue) {
        Some(ContextValue::String(value)) => value.is_empty(),
        Some(ContextValue::Strings(values)) => values.iter().all(String::is_empty),
        _ => false,
    }
}

/// Construct the command with every typed validation parser installed.
///
/// A supplied localizer localizes the command; without one, the helper retains
/// source `en-US` wording for runtime help consumers.
pub(crate) fn configured_command(localizer: Option<&Arc<dyn Localizer>>) -> clap::Command {
    let parser_localizer = localizer
        .cloned()
        .unwrap_or_else(|| Arc::from(build_localizer(None)));
    let command = localizer.map_or_else(Cli::command, |active_localizer| {
        localize_command(Cli::command(), active_localizer.as_ref())
    });
    configure_validation_parsers(command, &parser_localizer)
}

/// Install localized UTF-8 path parsers on the build-file and working-directory arguments.
fn configure_utf8_path_parsers(
    mut command: clap::Command,
    localizer: &Arc<dyn Localizer>,
) -> clap::Command {
    let file_parser = LocalizedUtf8PathParser::new(
        Arc::clone(localizer),
        keys::CLI_FILE_NON_UTF8,
        "Manifest path is not valid UTF-8.",
    );
    let directory_parser = LocalizedUtf8PathParser::new(
        Arc::clone(localizer),
        keys::CLI_DIRECTORY_NON_UTF8,
        "Working directory path is not valid UTF-8.",
    );

    command = command.mut_arg("file", |arg| {
        arg.value_parser(ValueParser::new(file_parser))
    });
    command.mut_arg("directory", |arg| {
        arg.value_parser(ValueParser::new(directory_parser))
    })
}

/// Install localized value parsers on non-path CLI arguments.
fn configure_validation_parsers(
    initial_command: clap::Command,
    localizer: &Arc<dyn Localizer>,
) -> clap::Command {
    let mut command = configure_utf8_path_parsers(initial_command, localizer);
    let jobs_parser = LocalizedValueParser::new(Arc::clone(localizer), parse_jobs);
    let locale_parser = LocalizedValueParser::new(Arc::clone(localizer), parse_locale);
    let scheme_parser = LocalizedValueParser::new(Arc::clone(localizer), parse_scheme);
    let host_parser = LocalizedValueParser::new(Arc::clone(localizer), parse_host_pattern);
    let color_policy_parser = LocalizedValueParser::with_possible_values(
        Arc::clone(localizer),
        parse_color_policy,
        colour_policy_possible_values(),
    );
    let emoji_policy_parser = LocalizedValueParser::with_possible_values(
        Arc::clone(localizer),
        parse_emoji_policy,
        emoji_policy_possible_values(),
    );
    let progress_policy_parser = LocalizedValueParser::with_possible_values(
        Arc::clone(localizer),
        parse_progress_policy,
        progress_policy_possible_values(),
    );
    let accessibility_policy_parser = LocalizedValueParser::with_possible_values(
        Arc::clone(localizer),
        parse_accessibility_policy,
        accessibility_policy_possible_values(),
    );
    command = command.mut_arg("jobs", |arg| {
        arg.value_parser(ValueParser::new(jobs_parser))
    });
    command = command.mut_arg("locale", |arg| {
        arg.value_parser(ValueParser::new(locale_parser))
    });
    command = command.mut_arg("fetch_allow_scheme", |arg| {
        arg.value_parser(ValueParser::new(scheme_parser.clone()))
    });
    command = command.mut_arg("fetch_allow_host", |arg| {
        arg.value_parser(ValueParser::new(host_parser.clone()))
    });
    command = command.mut_arg("fetch_block_host", |arg| {
        arg.value_parser(ValueParser::new(host_parser))
    });
    command = command.mut_arg("color", |arg| {
        arg.value_parser(ValueParser::new(color_policy_parser))
    });
    command = command.mut_arg("emoji", |arg| {
        arg.value_parser(ValueParser::new(emoji_policy_parser))
    });
    command = command.mut_arg("progress", |arg| {
        arg.value_parser(ValueParser::new(progress_policy_parser))
    });
    command = command.mut_arg("accessibility", |arg| {
        arg.value_parser(ValueParser::new(accessibility_policy_parser))
    });
    command
}

#[cfg(test)]
mod empty_value_tests;

#[cfg(test)]
mod tests;
