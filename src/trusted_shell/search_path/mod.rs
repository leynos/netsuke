//! Admit trusted search-path components and hold the captured environment.
//!
//! Admission maps a captured `PATH` value to the subsequence of admissible
//! components, in order, together with the ascending indexes and kinds of the
//! skipped ones. A skipped component is never made absolute, never inspected,
//! and never replaced by another directory.
//!
//! The `TrustedEnvironment` value is declared here because admission is its
//! only production reader; the environment adapter constructs it through the
//! crate-private constructor below. `AdmittedDirectory` has no other
//! constructor, so a directory that admission rejected cannot reach the
//! search.

pub(crate) mod pathext;

mod path;

#[cfg(test)]
mod join_property_tests;
#[cfg(test)]
mod tests;

use crate::shell_selection::HostFamily;
use camino::Utf8PathBuf;
use std::ffi::{OsStr, OsString};
use std::fmt;

/// Index one component of a captured `PATH` value, counted from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EntryIndex(usize);

impl EntryIndex {
    /// Number this component from zero, matching `shells[0]`.
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Borrow the zero-based position.
    pub(crate) const fn get(self) -> usize {
        self.0
    }
}

/// Classify why one `PATH` component was skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

/// Hold one directory that admission accepted, with its `PATH` position.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::trusted_shell) struct AdmittedDirectory {
    /// Zero-based position of the component in the captured value.
    index: EntryIndex,
    /// The component exactly as the operator spelled it.
    text: String,
}

impl AdmittedDirectory {
    /// Admit `component` at `index` under the host family's rules.
    ///
    /// This is the only constructor, so confinement is structural.
    pub(in crate::trusted_shell) fn admit(
        index: EntryIndex,
        component: &str,
        host: HostFamily,
    ) -> Option<Self> {
        let windows = host == HostFamily::Windows;
        let quoted = windows && component.contains('"');
        let namespace = windows && names_windows_namespace(component);
        let admissible = !component.is_empty()
            && !component.contains('\0')
            && !quoted
            && !namespace
            && host.is_absolute_path(component);
        admissible.then(|| Self {
            index,
            text: component.to_owned(),
        })
    }

    /// Report the component's zero-based position.
    pub(crate) const fn index(&self) -> EntryIndex {
        self.index
    }

    /// Borrow the directory exactly as the operator spelled it.
    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }
}

/// Render one admitted directory without echoing its text (`INV-BOUND`).
impl fmt::Debug for AdmittedDirectory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmittedDirectory")
            .field("index", &self.index.get())
            .finish_non_exhaustive()
    }
}

/// Report whether `component` begins with `\\.\` or `\\?\` in any spelling.
pub(super) fn names_windows_namespace(component: &str) -> bool {
    let mut characters = component.chars();
    matches!(
        (characters.next(), characters.next(), characters.next()),
        (Some(first), Some(second), Some(third))
            if is_namespace_prefix(first, second, third)
    )
}

/// Report whether the first three characters open a Windows namespace.
const fn is_namespace_prefix(first: char, second: char, third: char) -> bool {
    is_separator_pair(first, second) && matches!(third, '.' | '?')
}

/// Report whether both characters are Windows path separators.
const fn is_separator_pair(first: char, second: char) -> bool {
    is_windows_separator(first) && is_windows_separator(second)
}

/// Report whether `character` separates Windows path components.
const fn is_windows_separator(character: char) -> bool {
    matches!(character, '/' | '\\')
}

/// Hold the raw host values one resolution reads, captured once.
pub(crate) struct TrustedEnvironment {
    /// The host family this capture is interpreted against.
    host: HostFamily,
    /// The raw `PATH` value, when one was present.
    path: Option<OsString>,
    /// The raw `PATHEXT` value; present only for a Windows host.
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
    pub(crate) fn raw_pathext(&self) -> Option<&OsStr> {
        self.pathext.as_deref()
    }
}

/// Report presence only: the raw values must never appear in a log line.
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
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SearchPath {
    /// Admissible directories, in `PATH` order.
    kept: Vec<AdmittedDirectory>,
    /// Every skipped component, by ascending index, with its reason.
    skipped: Vec<(EntryIndex, SkipReason)>,
}

/// Render the admission's positions without echoing component text.
impl fmt::Debug for SearchPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kept: Vec<usize> = self
            .kept
            .iter()
            .map(|directory| directory.index.get())
            .collect();
        f.debug_struct("SearchPath")
            .field("kept", &kept)
            .field("skipped", &self.skipped)
            .finish()
    }
}

impl SearchPath {
    /// Admit every component of the captured `PATH`.
    ///
    /// An unset `PATH` yields no directories and no skipped entries; a present
    /// empty value is one empty component, matching a one-field split.
    pub(crate) fn admit(environment: &TrustedEnvironment) -> Self {
        let (kept, skipped) = path::admit(environment.raw_path(), environment.host());
        Self { kept, skipped }
    }

    /// Borrow the admissible directories in `PATH` order.
    pub(crate) fn kept(&self) -> &[AdmittedDirectory] {
        &self.kept
    }

    /// Borrow every skipped component with its index and reason.
    pub(crate) fn skipped(&self) -> &[(EntryIndex, SkipReason)] {
        &self.skipped
    }
}

/// Join one candidate path textually under the host family's separator.
///
/// The join adds a separator only when the directory does not already end in
/// one, so `/` and `C:\` produce `/tool` and `C:\tool`. Keeping it here is
/// what lets the join invariant be tested beside admission (`INV-JOIN`).
pub(in crate::trusted_shell) fn join_candidate(
    directory: &AdmittedDirectory,
    reference: &str,
    suffix: &str,
    host: HostFamily,
) -> Utf8PathBuf {
    let mut text = directory.as_str().to_owned();
    let separated = match host {
        HostFamily::UnixLike => text.ends_with('/'),
        HostFamily::Windows => text.ends_with(['/', '\\']),
    };
    if !separated {
        text.push(match host {
            HostFamily::UnixLike => '/',
            HostFamily::Windows => '\\',
        });
    }
    text.push_str(reference);
    text.push_str(suffix);
    Utf8PathBuf::from(text)
}
