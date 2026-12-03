//! Properties tying the domain registry rules to the configuration schema.
//!
//! The configuration schema owns the operator-facing spelling rules and the
//! composition rules. The domain restates both so no CLI type enters it, and
//! these properties require the two statements to agree over generated input,
//! so a change to either side alone fails here. Importing the configuration
//! types is permitted because this module lives under `tests/`.

use crate::cli::config::shells::{
    ShellArguments, ShellDefinition, ShellExecutable, validate_composition,
};
use crate::shell_selection::{HostFamily, ShellName};
use crate::trusted_shell::registry::{ConfiguredShell, ExecutableReference};
use crate::trusted_shell::resolver::ShellResolver;
use crate::trusted_shell::search_path::TrustedEnvironment;
use proptest::prelude::*;
use std::ffi::OsString;

/// Names an operator could legally declare, weighted towards unreserved ones.
const UNRESERVED_NAMES: [&str; 6] = ["dash", "fish", "nu", "xonsh", "elvish", "zsh"];
/// Built-in names, which the composition rules reserve.
const BUILT_IN_NAMES: [&str; 4] = ["sh", "bash", "pwsh", "powershell"];

/// Draw one shell name, favouring unreserved spellings.
fn name_strategy() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        3 => prop::sample::select(UNRESERVED_NAMES.as_slice()),
        1 => prop::sample::select(BUILT_IN_NAMES.as_slice()),
    ]
}

/// Characters a hostile executable spelling may use.
const SPELLING_PARTS: &[&str] = &[
    "a", "Z", "0", "/", "\\", ":", ".", " ", "~", "é", "\0", "-", "$", "?", "\t",
];

/// Draw an arbitrary executable spelling from a hostile alphabet.
fn text_strategy() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(SPELLING_PARTS), 0..=10)
        .prop_map(|parts| parts.concat())
}

/// Build the configuration definition for `name`.
fn definition(name: &str) -> ShellDefinition {
    ShellDefinition {
        name: ShellName::parse(name).expect("the name pool is valid"),
        executable: ShellExecutable::parse("dash", HostFamily::UnixLike)
            .expect("the fixture executable is valid"),
        args: ShellArguments::parse(&["-c".to_owned()]).expect("the fixture arguments are valid"),
    }
}

/// Build the domain entry for `name`.
fn configured(name: &str) -> ConfiguredShell {
    ConfiguredShell {
        name: ShellName::parse(name).expect("the name pool is valid"),
        executable: "dash".to_owned(),
        args: vec!["-c".to_owned()],
    }
}

proptest! {
    /// The domain accepts exactly the spellings the schema accepts.
    #[test]
    fn the_domain_accepts_exactly_the_schema_spelling(
        text in text_strategy(),
        is_windows in any::<bool>(),
    ) {
        let host = if is_windows { HostFamily::Windows } else { HostFamily::UnixLike };
        prop_assert_eq!(
            ExecutableReference::parse(&text, host).is_ok(),
            ShellExecutable::parse(&text, host).is_ok(),
            "text {:?} on {:?}",
            text,
            host
        );
    }

    /// The domain's collision verdict equals the schema's composition verdict.
    #[test]
    fn the_domain_collision_verdict_matches_the_schema(
        names in prop::collection::vec(name_strategy(), 0..=6),
    ) {
        let environment = TrustedEnvironment::new(
            HostFamily::UnixLike,
            Some(OsString::from("/opt")),
            None,
        );
        let domain = ShellResolver::new(
            environment,
            names.iter().copied().map(configured).collect(),
        );
        let definitions: Vec<ShellDefinition> =
            names.iter().copied().map(definition).collect();
        prop_assert_eq!(
            domain.is_ok(),
            validate_composition(&definitions).is_ok(),
            "names {:?}",
            names
        );
    }
}
