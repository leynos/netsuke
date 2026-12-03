//! Drive the production configuration merge through the domain adapter.
//!
//! The domain constructor is already covered directly. This test starts from
//! the configuration schema, merges a real file layer, translates it through
//! the adapter, and resolves the merged definition, so a merge that dropped or
//! reordered `shells` fails here. Importing the configuration types is
//! permitted because this module lives under `tests/`.

use crate::cli::CliConfig;
use crate::shell_selection::{HostFamily, ShellName, ShellSelection};
use crate::trusted_shell::config::configured_shells;
use crate::trusted_shell::error::Inspection;
use crate::trusted_shell::resolved::ResolvedSelection;
use crate::trusted_shell::resolver::{HostLookups, ShellResolver};
use crate::trusted_shell::search_path::TrustedEnvironment;
use anyhow::{Context, Result, anyhow, bail, ensure};
use camino::Utf8Path;
use ortho_config::{MergeComposer, sanitize_value};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::rc::Rc;

/// Merge one operator layer declaring the given shells.
fn merged(definitions: &serde_json::Value) -> Result<CliConfig> {
    let defaults = sanitize_value(&CliConfig::default())
        .map_err(|error| anyhow!("the default configuration should serialize: {error}"))?;
    let mut composer = MergeComposer::with_capacity(2);
    composer.push_defaults(defaults);
    composer.push_file(json!({ "shells": definitions }), None);
    CliConfig::merge_from_layers(composer.layers())
        .map_err(|error| anyhow!("the fixture configuration should merge: {error}"))
}

/// Resolve the merged definition and return it with the inspected paths.
fn resolve_merged(config: &CliConfig) -> Result<(ResolvedSelection, Vec<String>)> {
    let configured = configured_shells(&config.shells);
    let environment =
        TrustedEnvironment::new(HostFamily::UnixLike, Some(OsString::from("/opt")), None);
    let resolver = ShellResolver::new(environment, configured)
        .map_err(|error| anyhow!("the merged registry should be admissible: {error}"))?;
    let outcomes: BTreeMap<String, Inspection> =
        BTreeMap::from([("/opt/dash".to_owned(), Inspection::Executable)]);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let recorder = Rc::clone(&seen);
    let inspect = move |path: &Utf8Path| {
        let text = path.as_str().to_owned();
        recorder.borrow_mut().push(text.clone());
        outcomes.get(&text).copied().map_or_else(
            || Err(io::Error::other(format!("unexpected inspection of {text}"))),
            Ok,
        )
    };
    let lookups = HostLookups {
        inspect,
        locate_power_shell: || {
            Err(crate::trusted_shell::error::SystemLocationFault {
                expected: None,
                cause: crate::trusted_shell::error::SystemLocationCause::DirectoryUnusable,
            })
        },
    };
    let selection = ShellSelection::Named(ShellName::parse("dash").context("valid name")?);
    let outcome = resolver
        .resolve(&selection, &lookups)
        .map_err(|error| anyhow!("the merged definition should resolve: {error}"))?;
    let observed = seen.borrow().clone();
    Ok((outcome, observed))
}

/// A merged definition survives translation and resolves through the domain.
#[test]
fn a_merged_definition_resolves_through_the_domain() -> Result<()> {
    let config = merged(&json!([{
        "name": "dash",
        "executable": "/opt/dash",
        "args": ["-c"]
    }]))?;
    ensure!(
        config.shells.len() == 1,
        "the merged configuration should hold one definition"
    );
    let (result, seen) = resolve_merged(&config)?;
    match result {
        ResolvedSelection::Shell(shell) => {
            ensure!(
                shell.executable().as_str() == "/opt/dash",
                "the merged definition should resolve to its executable"
            );
            ensure!(
                shell.args().iter().map(String::as_str).collect::<Vec<_>>() == vec!["-c"],
                "the merged definition should keep its arguments"
            );
        }
        ResolvedSelection::Direct => bail!("the merged definition should resolve a shell"),
    }
    ensure!(
        seen == ["/opt/dash".to_owned()],
        "the absolute executable should be inspected exactly once"
    );
    Ok(())
}

/// The merge rejects a duplicate before the domain sees it.
#[test]
fn a_duplicate_definition_fails_during_the_merge() -> Result<()> {
    let definitions = json!([
        {"name": "dash", "executable": "/opt/dash", "args": ["-c"]},
        {"name": "dash", "executable": "/opt/dash", "args": ["-c"]}
    ]);
    ensure!(
        merged(&definitions).is_err(),
        "the configuration schema should reject the duplicate before translation"
    );
    Ok(())
}
