//! Connect the domain to the sanctioned probe and the trusted locator.
//!
//! Inspection reuses the executable probe inside `stdlib::which`, whose
//! `std::fs` access is the repository's bounded exemption, and classifies what
//! it reports: absence and a non-directory continue the search, an unusable
//! candidate continues it with a remembered reason, and any other error stops
//! it. The locator adapter maps the trusted Windows PowerShell locator's typed
//! failure into the domain's own vocabulary, so no locator type reaches the
//! resolver.

use crate::power_shell_location::{
    KnownFolderSystemDirectory, SystemDirectory, WindowsPowerShellLocationError,
    locate_windows_power_shell,
};
use crate::stdlib::probe_executable;
use crate::trusted_shell::error::{
    Inspection, SystemLocationCause, SystemLocationFault, UnusableReason,
};
use camino::{Utf8Path, Utf8PathBuf};
use std::io;

#[cfg(test)]
mod tests;

/// Inspect one candidate path with the sanctioned executable probe.
///
/// # Errors
///
/// Returns the probe's error for any failure that neither means absence nor
/// means the process may not reach the candidate.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "roadmap 11.2.3: the resolver receives this adapter only from \
                  11.3.1"
    )
)]
pub(crate) fn inspect(path: &Utf8Path) -> io::Result<Inspection> {
    match probe_executable(path) {
        Ok(true) => Ok(Inspection::Executable),
        Ok(false) => Ok(Inspection::Unusable(UnusableReason::NotRegularOrExecutable)),
        Err(source)
            if matches!(
                source.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(Inspection::Missing)
        }
        Err(source) if source.kind() == io::ErrorKind::PermissionDenied => {
            Ok(Inspection::Unusable(UnusableReason::PermissionDenied))
        }
        Err(source) => Err(source),
    }
}

/// Locate the trusted Windows PowerShell executable for production.
///
/// # Errors
///
/// Returns the locator's failure in the domain's own vocabulary.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "roadmap 11.2.3: the resolver receives this adapter only from \
                  11.3.1"
    )
)]
pub(crate) fn locate_power_shell() -> Result<Utf8PathBuf, SystemLocationFault> {
    locate_power_shell_with(&KnownFolderSystemDirectory)
}

/// Locate the trusted Windows PowerShell executable through an injected
/// system-directory provider.
///
/// # Errors
///
/// Returns the locator's failure in the domain's own vocabulary.
pub(crate) fn locate_power_shell_with(
    provider: &impl SystemDirectory,
) -> Result<Utf8PathBuf, SystemLocationFault> {
    locate_windows_power_shell(provider)
        .map(|executable| executable.as_path().to_path_buf())
        .map_err(map_fault)
}

/// Translate one locator failure into the domain's vocabulary.
///
/// A relative, non-Unicode, or absent system directory, and a path the locator
/// cannot bind as an executable, all mean the location itself is unusable; a
/// missing file and a non-regular file keep their own causes, and an
/// inspection failure keeps its error so the diagnostic can expose it as a
/// source.
fn map_fault(error: WindowsPowerShellLocationError) -> SystemLocationFault {
    let expected = error.expected_path().map(Utf8Path::to_path_buf);
    let cause = match error {
        WindowsPowerShellLocationError::SystemDirectoryUnavailable
        | WindowsPowerShellLocationError::NonUtf8SystemDirectory { .. }
        | WindowsPowerShellLocationError::RelativeSystemDirectory { .. }
        | WindowsPowerShellLocationError::InvalidExecutablePath { .. } => {
            SystemLocationCause::DirectoryUnusable
        }
        WindowsPowerShellLocationError::Missing { .. } => SystemLocationCause::Missing,
        WindowsPowerShellLocationError::NotRegularFile { .. } => {
            SystemLocationCause::NotRegularFile
        }
        WindowsPowerShellLocationError::Inspect { source, .. } => {
            SystemLocationCause::Inspection(source)
        }
    };
    SystemLocationFault { expected, cause }
}
