//! Capture the trusted host environment once, before any command overlay.
//!
//! The adapter reads `PATH` always and `PATHEXT` only for a Windows host
//! family, which is the modelled family rather than the compiling host. That
//! keeps both families' capture rules executable on either build host, and it
//! keeps every later step reading one snapshot instead of the ambient process
//! environment.

use crate::shell_selection::HostFamily;
use crate::trusted_shell::search_path::TrustedEnvironment;
use mockable::Env;

/// Read the trusted variables into one immutable snapshot.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "roadmap 11.2.3 probe: the composition root captures the \
                  environment only from 11.3.1"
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
