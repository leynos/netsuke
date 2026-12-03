//! Admit trusted search-path components and record the skipped ones.
//!
//! Admission maps a captured `PATH` value to the subsequence of admissible
//! components, in order, together with the ascending indexes and kinds of the
//! skipped ones. The environment value is declared here because admission is
//! its only production reader; the capture adapter constructs it through the
//! crate-private constructor below.

pub(crate) mod pathext;

use crate::shell_selection::HostFamily;
use std::ffi::{OsStr, OsString};
use std::fmt;

/// Index one component of a captured `PATH` value, counted from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EntryIndex(usize);

impl EntryIndex {
    /// Number this component from zero, matching `shells[0]` and `which`.
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Borrow the zero-based position.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3 probe: read by tests until 11.3.1 renders it"
        )
    )]
    pub(crate) const fn get(self) -> usize {
        self.0
    }
}

/// Classify why one `PATH` component was skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SkipReason {
    /// The component is not valid Unicode.
    NotUnicode,
    /// The component contains a NUL byte.
    Nul,
    /// The component is empty.
    Empty,
    /// The component contains a double quote, on Windows.
    Quoted,
    /// The component names a device or verbatim namespace, on Windows.
    DeviceNamespace,
    /// The component is not absolute for the host family.
    NotAbsolute,
}

/// Hold one directory admission accepted; there is no other constructor.
///
/// The retained text is read by the derived trait implementations, which is
/// why this type carries no `dead_code` expectation of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::trusted_shell) struct AdmittedDirectory(String);

impl AdmittedDirectory {
    /// Admit `component` when it is absolute text with no NUL on `host`.
    pub(in crate::trusted_shell) fn admit(component: &str, host: HostFamily) -> Option<Self> {
        if component.is_empty() || component.contains('\0') || !is_absolute(component, host) {
            None
        } else {
            Some(Self(component.to_owned()))
        }
    }
}

/// Report the first admission rule `component` breaks, if any.
fn skip_reason(component: &str, host: HostFamily) -> Option<SkipReason> {
    if component.contains('\0') {
        Some(SkipReason::Nul)
    } else if component.is_empty() {
        Some(SkipReason::Empty)
    } else if host == HostFamily::Windows && component.contains('"') {
        Some(SkipReason::Quoted)
    } else if host == HostFamily::Windows && names_windows_namespace(component) {
        Some(SkipReason::DeviceNamespace)
    } else if !is_absolute(component, host) {
        Some(SkipReason::NotAbsolute)
    } else {
        None
    }
}

/// Report whether `component` begins with `\\.\` or `\\?\` in any spelling.
fn names_windows_namespace(component: &str) -> bool {
    let mut characters = component.chars();
    let lead = [characters.next(), characters.next(), characters.next()];
    matches!(
        lead,
        [Some(first), Some(second), Some(third)]
            if matches!(first, '/' | '\\')
                && matches!(second, '/' | '\\')
                && matches!(third, '.' | '?')
    )
}

/// Report whether `component` is an absolute path on `host`.
fn is_absolute(component: &str, host: HostFamily) -> bool {
    match host {
        HostFamily::UnixLike => component.starts_with('/'),
        HostFamily::Windows => {
            let mut characters = component.chars();
            let prefix = [characters.next(), characters.next(), characters.next()];
            matches!(
                prefix,
                [Some(drive), Some(':'), Some(separator)]
                    if drive.is_ascii_alphabetic() && matches!(separator, '/' | '\\')
            ) || names_unc_share(component)
        }
    }
}

/// Report whether `component` names a complete UNC share.
fn names_unc_share(component: &str) -> bool {
    component
        .strip_prefix(['/', '\\'])
        .and_then(|rest| rest.strip_prefix(['/', '\\']))
        .is_some_and(|remainder| {
            let mut parts = remainder.split(['/', '\\']);
            parts.next().is_some_and(|server| !server.is_empty())
                && parts.next().is_some_and(|share| !share.is_empty())
        })
}

/// Hold the raw host values one resolution reads, captured once.
pub(crate) struct TrustedEnvironment {
    /// The host family this capture is interpreted against.
    host: HostFamily,
    /// The raw `PATH` value, when one was present.
    path: Option<OsString>,
    /// The raw `PATHEXT` value, present only for a Windows host.
    pathext: Option<OsString>,
}

impl TrustedEnvironment {
    /// Retain the captured values; visible only inside `trusted_shell`.
    pub(in crate::trusted_shell) const fn new(
        host: HostFamily,
        path: Option<OsString>,
        pathext: Option<OsString>,
    ) -> Self {
        Self {
            host,
            path,
            pathext,
        }
    }

    /// Report the host family this environment is interpreted against.
    pub(crate) const fn host(&self) -> HostFamily {
        self.host
    }

    /// Borrow the raw `PATH` value, when one was captured.
    pub(crate) fn raw_path(&self) -> Option<&OsStr> {
        self.path.as_deref()
    }

    /// Borrow the raw `PATHEXT` value, when one was captured.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3 probe: read by tests until the resolver \
                      parses it in EP-M3a"
        )
    )]
    pub(crate) fn raw_pathext(&self) -> Option<&OsStr> {
        self.pathext.as_deref()
    }
}

/// Report presence only: the raw values may be arbitrarily large and must
/// never appear in a log line.
impl fmt::Debug for TrustedEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrustedEnvironment")
            .field("host", &self.host)
            .field("path_present", &self.path.is_some())
            .field("pathext_present", &self.pathext.is_some())
            .finish()
    }
}

/// Hold the admissible directories in order and every skipped component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SearchPath {
    /// Admissible directories, in `PATH` order.
    kept: Vec<AdmittedDirectory>,
    /// Every skipped component, by ascending index, with its reason.
    skipped: Vec<(EntryIndex, SkipReason)>,
}

impl SearchPath {
    /// Admit every component of the captured `PATH`.
    ///
    /// An unset `PATH` yields no directories and no skipped entries; a present
    /// empty value is one empty component, matching the split of one empty
    /// field.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3 probe: the resolver calls admission only \
                      from EP-M3a"
        )
    )]
    pub(crate) fn admit(environment: &TrustedEnvironment) -> Self {
        let mut kept = Vec::new();
        let mut skipped = Vec::new();
        if let Some(raw) = environment.raw_path() {
            let host = environment.host();
            for (index, bytes) in split_components(raw, host).into_iter().enumerate() {
                match classify(bytes, host) {
                    Ok(directory) => kept.push(directory),
                    Err(reason) => skipped.push((EntryIndex::new(index), reason)),
                }
            }
        }
        Self { kept, skipped }
    }

    /// Borrow the admissible directories in `PATH` order.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3 probe: read by tests until the resolver \
                      searches the directories in EP-M3a"
        )
    )]
    pub(crate) fn kept(&self) -> &[AdmittedDirectory] {
        &self.kept
    }

    /// Borrow every skipped component with its index and reason.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "roadmap 11.2.3 probe: read by tests until 11.3.1 \
                      reports the skipped entries"
        )
    )]
    pub(crate) fn skipped(&self) -> &[(EntryIndex, SkipReason)] {
        &self.skipped
    }
}

/// Split raw `PATH` bytes on the host family's separator.
fn split_components(raw: &OsStr, host: HostFamily) -> Vec<&[u8]> {
    let separator = match host {
        HostFamily::UnixLike => b':',
        HostFamily::Windows => b';',
    };
    raw.as_encoded_bytes()
        .split(|byte| *byte == separator)
        .collect()
}

/// Classify one component as an admitted directory or a skip reason.
fn classify(bytes: &[u8], host: HostFamily) -> Result<AdmittedDirectory, SkipReason> {
    let component = std::str::from_utf8(bytes).map_err(|_| SkipReason::NotUnicode)?;
    skip_reason(component, host).map_or_else(
        || AdmittedDirectory::admit(component, host).ok_or(SkipReason::NotAbsolute),
        Err,
    )
}
