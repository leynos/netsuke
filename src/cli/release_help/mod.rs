//! Release-help metadata derived from Netsuke's configuration and CLI models.
//!
//! `cargo-orthohelp` consumes [`ReleaseHelpCli`] rather than [`CliConfig`]
//! directly. The adapter retains the configuration-field metadata generated
//! for `CliConfig` and adds parser-only arguments and Clap subcommands that
//! users can invoke.

use anyhow::{Context, Result};
use clap::{Command, CommandFactory};
use ortho_config::docs::{CliMetadata, DocMetadata, FieldMetadata, OrthoConfigDocs};

use super::{Cli, CliConfig, configured_command};
use crate::{cli::l10n::top_level_flag_help_key, localization::keys};

mod parser_fields;

use parser_fields::{
    cli_metadata_from_argument, documented_clap_parser_fields, is_documented_root_argument,
};

/// Documentation root used by release help generators.
///
/// ```
/// use netsuke::cli::ReleaseHelpCli;
/// use ortho_config::docs::OrthoConfigDocs;
///
/// let metadata = ReleaseHelpCli::get_doc_metadata();
/// assert!(metadata.subcommands.iter().any(|command| command.app_name == "help"));
/// ```
pub struct ReleaseHelpCli;

impl ReleaseHelpCli {
    /// Compose complete release-help metadata from configuration and parser sources.
    ///
    /// The root `about_id` is replaced with Netsuke's own key and the root
    /// `synopsis_id` is cleared, so `cargo-orthohelp` renders its option-listing
    /// fallback rather than an unresolved derived identifier (#959).
    fn try_get_doc_metadata() -> Result<DocMetadata> {
        let mut metadata = CliConfig::get_doc_metadata();
        // The configured command carries the possible values the policy
        // arguments advertise in `--help`, so it is the authority for every
        // configuration field's CLI shape.
        let command = configured_command(None);
        keys::CLI_ABOUT.clone_into(&mut metadata.about_id);
        // `ortho_config` 0.12.0's derive defaults the root `synopsis_id` to the
        // generated `<app>-usage` identifier, which no catalogue declares, so
        // `cargo-orthohelp` printed `[missing: netsuke-usage]` into the man
        // page. `None` selects the generator's option-listing fallback, which
        // is what the 0.9.0 derive produced. Do not substitute upstream's
        // `cli-usage`: `cargo-orthohelp` never supplies `LocalizationArgs`, so
        // that parameterized key cannot format and renders `[missing:
        // cli-usage]` instead. A curated synopsis must be a variable-free key
        // declared in `src/localization/keys.rs` and present in every
        // catalogue; see #959 and leynos/ortho-config#630.
        metadata.synopsis_id = None;
        metadata.fields = localized_config_help(&command, metadata.fields)?;
        // `configured_command` installs value parsers with `mut_arg`, which
        // moves each touched argument to the end of Clap's argument map. The
        // parser-only selectors keep the declared order the manual page has
        // always used, and their value parsers carry no extra metadata, so
        // discovery reads the declared command instead.
        let parser_fields = documented_clap_parser_fields(&Cli::command(), &metadata.fields)?;
        metadata.fields.extend(parser_fields);
        metadata.subcommands = documented_clap_subcommands(&metadata);
        Ok(metadata)
    }
}

impl OrthoConfigDocs for ReleaseHelpCli {
    /// Return the composed metadata consumed by release-help generators.
    fn get_doc_metadata() -> DocMetadata {
        match Self::try_get_doc_metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                panic!("release-help metadata contract is invalid: {error}");
            }
        }
    }
}

/// Configuration fields that release help does not describe.
///
/// Release help documents the command-line surface, so a field describes a
/// real option only when the parser declares one. Both entries below lack
/// that: `cmds` is the structural per-subcommand container, and `shells` is
/// file-only operator policy declared `skip_cli`, with the environment and
/// project roots rejected. Rendering either as an option would document a
/// spelling the binary refuses.
const UNPUBLISHED_CONFIGURATION_FIELDS: [&str; 2] = ["cmds", "shells"];

/// Report whether release help describes the configuration field `name`.
fn is_published_configuration_field(name: &str) -> bool {
    !UNPUBLISHED_CONFIGURATION_FIELDS.contains(&name)
}

/// Project existing CLI Fluent keys onto release-help configuration fields.
///
/// `CliConfig` remains the source of the fields and their configuration
/// sources. Its generated CLI metadata is not trustworthy: the derive invents
/// long and short flags from Rust field names and omits fields marked
/// `skip_cli`, while Netsuke's binary parses with the handwritten command in
/// `src/cli/command.rs`. Every field's `cli` member is therefore replaced by
/// the shape the parser actually accepts, leaving help keys, environment and
/// file sources, value types and defaults untouched.
///
/// Fields without a command-line surface, or that are not a public
/// configuration setting at all, are omitted rather than documented as
/// options that do not exist; see [`UNPUBLISHED_CONFIGURATION_FIELDS`].
///
/// # Errors
///
/// Returns an error when a published configuration field has no declared
/// top-level Fluent help key.
fn localized_config_help(
    command: &Command,
    fields: Vec<FieldMetadata>,
) -> Result<Vec<FieldMetadata>> {
    fields
        .into_iter()
        .filter(|field| is_published_configuration_field(&field.name))
        .map(|mut field| {
            let help_key = top_level_flag_help_key(&field.name).with_context(|| {
                format!(
                    "release-help configuration field {} must declare a top-level Fluent help key",
                    field.name
                )
            })?;
            help_key.clone_into(&mut field.help_id);
            field.long_help_id = None;
            field.cli = reconciled_cli_metadata(command, &field.name);
            Ok(field)
        })
        .collect()
}

/// Return the parser's CLI metadata for the argument named `field_name`.
///
/// A configuration field with no matching parser argument keeps no CLI
/// surface: the field is still settable through configuration files and
/// environment variables, but release help must not invent a flag for it.
fn reconciled_cli_metadata(command: &Command, field_name: &str) -> Option<CliMetadata> {
    command
        .get_arguments()
        .find(|argument| is_documented_root_argument(argument) && argument.get_id() == field_name)
        .map(cli_metadata_from_argument)
}

/// Return documentation metadata for every Clap subcommand with an about key.
fn documented_clap_subcommands(root: &DocMetadata) -> Vec<DocMetadata> {
    Cli::command()
        .get_subcommands()
        .filter_map(|command| {
            release_help_about_key(command.get_name())
                .map(|about_id| documented_subcommand(root, command.get_name(), about_id))
        })
        .collect()
}

/// Build documentation metadata for `name`, reusing the root's shared fields.
fn documented_subcommand(root: &DocMetadata, name: &str, about_id: &str) -> DocMetadata {
    DocMetadata {
        ir_version: root.ir_version.clone(),
        app_name: name.to_owned(),
        bin_name: Some(name.to_owned()),
        about_id: about_id.to_owned(),
        synopsis_id: None,
        sections: root.sections.clone(),
        fields: Vec::new(),
        subcommands: Vec::new(),
        windows: None,
        // Netsuke declares no behavioural, rendering, structured-output or
        // profile metadata; each omission is the upstream "undeclared" value
        // rather than a claim inferred from the command name or its flags.
        behaviour: None,
        renderer: None,
        output: None,
        profiles: None,
    }
}

/// Return the localization key for `name`'s about text, or `None` when the
/// subcommand has no release documentation.
fn release_help_about_key(name: &str) -> Option<&'static str> {
    match name {
        "build" => Some(keys::CLI_SUBCOMMAND_BUILD_ABOUT),
        "clean" => Some(keys::CLI_SUBCOMMAND_CLEAN_ABOUT),
        "graph" => Some(keys::CLI_SUBCOMMAND_GRAPH_ABOUT),
        "generate" => Some(keys::CLI_SUBCOMMAND_GENERATE_ABOUT),
        // The long description is the release artefact's only representation
        // of nested help topics, so retain the `help targets` invocation.
        "help" => Some(keys::CLI_SUBCOMMAND_HELP_LONG_ABOUT),
        _ => None,
    }
}

#[cfg(test)]
mod metadata_tests;

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests {
    //! Tests for release-help metadata assembled from the Clap command tree.

    use super::metadata_tests::{inert_field_metadata, recognised_configuration_field_names};
    use super::*;
    use anyhow::{Context, Result, ensure};
    use proptest::prelude::*;

    /// Resolve a release-help metadata description through the English localizer.
    ///
    /// # Errors
    ///
    /// Returns an error when the requested metadata or its Fluent message is absent.
    fn localized_release_help_description(
        find_help_id: impl FnOnce(&DocMetadata) -> Option<String>,
        missing_message: &'static str,
    ) -> Result<String> {
        let metadata = ReleaseHelpCli::get_doc_metadata();
        let help_id = find_help_id(&metadata).context(missing_message)?;
        crate::cli_localization::build_localizer(Some("en-US"))
            .lookup(&help_id, None)
            .context("release help metadata should resolve its description")
    }

    /// Verify that the help subcommand documents the available help targets.
    #[test]
    fn metadata_documents_help_targets_through_the_help_subcommand() {
        let metadata = ReleaseHelpCli::get_doc_metadata();
        let help = metadata
            .subcommands
            .iter()
            .find(|command| command.app_name == "help")
            .expect("Clap help command should be present in release metadata");

        assert_eq!(help.about_id, keys::CLI_SUBCOMMAND_HELP_LONG_ABOUT);
        assert_eq!(
            metadata
                .subcommands
                .iter()
                .map(|command| command.app_name.as_str())
                .collect::<Vec<_>>(),
            ["build", "clean", "graph", "generate", "help"]
        );
    }

    /// Verify that Cargo selects the release-help Clap metadata adapter.
    #[test]
    fn cargo_metadata_selects_the_clap_documentation_adapter() {
        assert!(
            include_str!("../../../Cargo.toml")
                .contains("root_type = \"netsuke::cli::ReleaseHelpCli\""),
            "cargo-orthohelp should load the metadata that includes Clap subcommands"
        );
    }

    /// Verify that the help-targets description resolves through localization.
    #[test]
    fn release_help_metadata_localizes_the_help_targets_description() -> Result<()> {
        let description = localized_release_help_description(
            |metadata| {
                metadata
                    .subcommands
                    .iter()
                    .find(|command| command.app_name == "help")
                    .map(|command| command.about_id.clone())
            },
            "release help metadata should include the help command",
        )?;

        ensure!(
            description.contains("help targets"),
            "release help description should document the targets topic: {description}"
        );
        Ok(())
    }

    /// Verify that the configuration selector description resolves through localization.
    #[test]
    fn release_help_metadata_localizes_the_config_description() -> Result<()> {
        let description = localized_release_help_description(
            |metadata| {
                metadata
                    .fields
                    .iter()
                    .find(|field| field.name == "config")
                    .map(|field| field.help_id.clone())
            },
            "release help metadata should include the config selector",
        )?;

        ensure!(
            description == "Path to a configuration file, bypassing automatic discovery.",
            "release help config description should be localized: {description}"
        );
        Ok(())
    }

    /// Verify that every published field has a resolvable localized description.
    ///
    /// # Errors
    ///
    /// Returns an error when release-help metadata omits a field property or its
    /// Fluent description cannot be resolved.
    #[test]
    fn release_help_metadata_localizes_every_published_field() -> Result<()> {
        let metadata = ReleaseHelpCli::get_doc_metadata();
        let localizer = crate::cli_localization::build_localizer(Some("en-US"));

        for field in metadata.fields {
            ensure!(
                is_published_configuration_field(&field.name),
                "release help must not expose the file-only field {}",
                field.name
            );
            ensure!(
                field.long_help_id.is_none(),
                "release help should use one resolved help key for {}",
                field.name
            );
            let description = localizer
                .lookup(&field.help_id, None)
                .with_context(|| format!("release help should localize {}", field.name))?;
            ensure!(
                !description.starts_with("[missing:"),
                "release help should not emit a missing message for {}: {description}",
                field.name
            );
        }
        Ok(())
    }

    proptest! {
        /// Verify that configuration metadata is projected or rejected consistently.
        #[test]
        fn localized_config_help_preserves_the_configuration_metadata_contract(
            field_names in prop::collection::vec(
                prop_oneof![
                    3 => prop::sample::select(recognised_configuration_field_names()),
                    1 => prop::sample::select(
                        UNPUBLISHED_CONFIGURATION_FIELDS
                            .iter()
                            .map(|name| (*name).to_owned())
                            .collect::<Vec<_>>(),
                    ),
                    1 => "unknown[a-z]{0,12}".prop_map(|suffix| format!("unknown{suffix}")),
                ],
                0..64,
            ),
        ) {
            let is_unrecognised = |name: &String| {
                is_published_configuration_field(name) && top_level_flag_help_key(name).is_none()
            };
            let contains_unrecognised_field = field_names.iter().any(is_unrecognised);
            let expected_recognised_names = field_names
                .iter()
                .filter(|name| !is_unrecognised(name))
                .filter(|name| is_published_configuration_field(name))
                .cloned()
                .collect::<Vec<_>>();
            let projection = localized_config_help(
                &configured_command(None),
                field_names
                    .iter()
                    .cloned()
                    .map(inert_field_metadata)
                    .collect(),
            );

            if contains_unrecognised_field {
                prop_assert!(projection.is_err());
            } else {
                let projected_fields = projection
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;

                prop_assert_eq!(
                    projected_fields.iter().map(|field| field.name.clone()).collect::<Vec<_>>(),
                    expected_recognised_names,
                );
                let has_valid_localized_fields = projected_fields.iter().all(|field| {
                    is_published_configuration_field(&field.name)
                        && field.long_help_id.is_none()
                        && top_level_flag_help_key(&field.name) == Some(field.help_id.as_str())
                });
                prop_assert!(has_valid_localized_fields);
            }
        }
    }
}
// weave: run 'weave explain src/cli/release_help/mod.rs' for per-hunk detail, 'weave check' to verify your resolution
