//! Capture the trusted host environment once, before any command overlay.
//!
//! The adapter reads `PATH` always and `PATHEXT` only for a Windows host
//! family, which is the modelled family rather than the compiling host, so
//! both families' capture rules run on either build host. One snapshot keeps
//! every command in a run reading the same values.

use crate::shell_selection::HostFamily;
use crate::trusted_shell::search_path::TrustedEnvironment;
use mockable::Env;

#[cfg(test)]
mod tests;

/// Read the trusted variables into one immutable snapshot.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "roadmap 11.2.3: the composition root captures the environment \
                  only from 11.3.1"
    )
)]
pub(crate) fn capture(host: HostFamily, env: &impl Env) -> TrustedEnvironment {
    let path = env.os_string("PATH");
    let pathext = match host {
        HostFamily::UnixLike => None,
        HostFamily::Windows => env.os_string("PATHEXT"),
    };
    TrustedEnvironment::new(host, path, pathext)
}
