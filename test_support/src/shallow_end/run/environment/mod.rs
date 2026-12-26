//! Build the environment one shallow-end run receives.
//!
//! Nothing is inherited from the test process: the child starts from
//! `env_clear` and receives only the values assembled here. That is what makes
//! "no configuration file" and "no ambient `PATH`" facts rather than assumptions
//! about the host, and it is why the configuration discovery variables need no
//! explicit clearing — they are never set in the first place.
//!
//! The one deliberate exception is the coverage profile file. Cargo's coverage
//! lane sets `LLVM_PROFILE_FILE` for the test process, and the child must keep
//! it or the child's coverage would be lost.

use super::super::WITNESS_VALUE;
use super::super::recording_ninja::WITNESS_VARIABLE;
use super::super::tripwire::ProxyTripwire;
use super::layout::Layout;
use mockable::{DefaultEnv, Env};

/// The variable Netsuke reads to select its Ninja executable.
const NINJA_OVERRIDE_VARIABLE: &str = "NETSUKE_NINJA";

/// The variable Netsuke reads to select its locale.
const LOCALE_VARIABLE: &str = "NETSUKE_LOCALE";

/// The locale the shallow-end runs select, so English diagnostics are stable.
///
/// This is a deliberate, recorded deviation from a pure default: without it an
/// English assertion would fail on a non-English host, and `--locale` would
/// change the argument vector the acceptance tests pin.
const LOCALE: &str = "en-GB";

/// The variable Cargo's coverage instrumentation reads.
const PROFILE_VARIABLE: &str = "LLVM_PROFILE_FILE";

/// One run's child environment.
#[derive(Debug, Clone)]
pub struct RunEnvironment {
    /// Ordered environment name/value pairs handed to the child.
    pairs: Vec<(String, String)>,
}

impl RunEnvironment {
    /// Assemble the environment for a run staged in `layout`.
    ///
    /// `ninja` names the executable `NETSUKE_NINJA` points at: the recording
    /// shim for the portable tier, or the real Ninja for the trace tier.
    #[must_use]
    pub fn build(layout: &Layout, tripwire: &ProxyTripwire, ninja: &str) -> Self {
        let mut pairs: Vec<(String, String)> = vec![
            ("PATH".to_owned(), layout.bin.as_str().to_owned()),
            ("HOME".to_owned(), layout.home.as_str().to_owned()),
            (
                "XDG_CONFIG_HOME".to_owned(),
                layout.xdg.config.as_str().to_owned(),
            ),
            (
                "XDG_CACHE_HOME".to_owned(),
                layout.xdg.cache.as_str().to_owned(),
            ),
            (
                "XDG_DATA_HOME".to_owned(),
                layout.xdg.data.as_str().to_owned(),
            ),
            (
                "XDG_STATE_HOME".to_owned(),
                layout.xdg.state.as_str().to_owned(),
            ),
            ("TMPDIR".to_owned(), layout.tmp.as_str().to_owned()),
            (LOCALE_VARIABLE.to_owned(), LOCALE.to_owned()),
            (WITNESS_VARIABLE.to_owned(), WITNESS_VALUE.to_owned()),
            (NINJA_OVERRIDE_VARIABLE.to_owned(), ninja.to_owned()),
        ];
        for (name, value) in tripwire.proxy_env() {
            pairs.push((name.to_owned(), value));
        }
        pairs.push(("NO_PROXY".to_owned(), String::new()));
        if let Some(profile) = forwarded_profile_file() {
            pairs.push((PROFILE_VARIABLE.to_owned(), profile));
        }
        Self { pairs }
    }

    /// Return the environment as the name/value pairs a command consumes.
    #[must_use]
    pub fn as_pairs(&self) -> Vec<(String, String)> {
        self.pairs.clone()
    }
}

/// Return the forwarded coverage profile file, when the test process has one.
///
/// The value is forwarded verbatim, including LLVM's `%p`/`%m` patterns:
/// `cargo llvm-cov` supplies an absolute path under the target directory, so
/// the child expands the pattern there, outside every observed tree, and its
/// coverage is still collected.
fn forwarded_profile_file() -> Option<String> {
    DefaultEnv
        .os_string(PROFILE_VARIABLE)
        .map(|value| value.to_string_lossy().into_owned())
}

/// Report the configuration discovery selectors no run carries.
///
/// Recorded so the environment's own test can assert none of them appears,
/// without reading the whole environment: no configuration file can be
/// discovered because none of these names is ever set. Gated to tests because
/// only the test uses it; a non-test export would be dead code in the crate.
#[cfg(test)]
#[must_use]
pub const fn cleared_configuration_variables() -> &'static [&'static str] {
    &[
        "NETSUKE_CONFIG",
        "NETSUKE_CONFIG_PATH",
        "USERPROFILE",
        "XDG_CONFIG_DIRS",
        "APPDATA",
        "LOCALAPPDATA",
    ]
}

#[cfg(test)]
mod tests;
