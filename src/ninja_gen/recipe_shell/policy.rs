//! The per-call policy that selects how a recipe is rendered.
//!
//! A rule renders with fail-fast PowerShell and Ninja's `$rspfile` reference.
//! Two variants exist: an isolated list keeps native stderr informational, and
//! an edge-level command override must spell its response file because Ninja
//! evaluates edge bindings in file scope. Grouping the two choices keeps the
//! renderer to one policy parameter instead of four.

/// Select how an isolated PowerShell process treats native stderr.
#[derive(Clone, Copy)]
pub(super) enum PowerShellErrorAction {
    /// Stop on PowerShell non-terminating errors.
    Stop,
    /// Pass native stderr through while cmdlet defaults and exit checks fail fast.
    ContinueNativeStderr,
}

impl PowerShellErrorAction {
    /// Return the preference assigned before the generated recipe runs.
    pub(super) const fn preference(self) -> &'static str {
        match self {
            Self::Stop => "Stop",
            Self::ContinueNativeStderr => "Continue",
        }
    }
}

/// The non-default choices one renderer call makes.
///
/// A rule renders with fail-fast PowerShell and Ninja's `$rspfile` reference.
/// The two variations — the isolated list's native-stderr policy, and an
/// edge-level override that must spell its response file — are selected here so
/// the renderer itself takes one policy parameter rather than four.
#[derive(Clone, Copy)]
pub(super) struct RenderPolicy<'a> {
    /// PowerShell error policy applied before the recipe runs.
    pub(super) error_action: PowerShellErrorAction,
    /// Literal response-file path, or `None` to reference `$rspfile`.
    pub(super) response_file: Option<&'a str>,
}

impl<'a> RenderPolicy<'a> {
    /// A rule's rendering: fail-fast PowerShell and the `$rspfile` reference.
    pub(super) const RULE: Self = Self {
        error_action: PowerShellErrorAction::Stop,
        response_file: None,
    };
    /// An isolated PowerShell list, which keeps native stderr informational.
    pub(super) const ISOLATED: Self = Self {
        error_action: PowerShellErrorAction::ContinueNativeStderr,
        response_file: None,
    };

    /// A rule's fail-fast rendering that spells `path` as its response file.
    pub(super) const fn literal_response_file(path: &'a str) -> Self {
        Self {
            error_action: PowerShellErrorAction::Stop,
            response_file: Some(path),
        }
    }

    /// An isolated list whose response file is spelled as `path`.
    pub(super) const fn isolated_literal_response_file(path: &'a str) -> Self {
        Self {
            error_action: PowerShellErrorAction::ContinueNativeStderr,
            response_file: Some(path),
        }
    }
}
