//! Translate operator shell definitions into domain registry entries.
//!
//! The configuration schema owns discovery, layering, and field validation;
//! this adapter copies the three validated fields into the domain's own value,
//! so no configuration type reaches the resolver. One test drives the
//! production `CliConfig::merge_from_layers` through this translation into
//! `ShellResolver::new`, so the merge is exercised and not only the domain
//! constructor.

use crate::cli::config::shells::ShellDefinition;
use crate::trusted_shell::registry::ConfiguredShell;

/// Translate each validated definition into a domain entry, in merge order.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "roadmap 11.2.3: the composition root translates definitions \
                  only from 11.3.1"
    )
)]
pub(crate) fn configured_shells(definitions: &[ShellDefinition]) -> Vec<ConfiguredShell> {
    definitions
        .iter()
        .map(|definition| ConfiguredShell {
            name: definition.name.clone(),
            executable: definition.executable.as_str().to_owned(),
            args: definition.args.as_slice().to_vec(),
        })
        .collect()
}
