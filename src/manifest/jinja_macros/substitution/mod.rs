//! Test-only macro substitution doubles for the 7.1.3 spike.
//!
//! A double either replaces one manifest macro with a stand-in
//! ([`DoubleMode::Substitute`]) or observes it and passes through
//! ([`DoubleMode::Spy`]). Both are implemented by rebinding the macro-import
//! prelude, in place and per record, to generated journalling wrappers: the
//! literal "import the stand-in" design journals nothing on the template path,
//! and dropping the import loses call blocks.
//!
//! The whole module is `#[cfg(test)]`. It has no production caller until
//! roadmap 7.3.3 wires it through `TemplateOverlays`, and AGENTS.md forbids
//! dead-code expectations. Installation works on a clone and assigns it only on
//! success, so a rejected installation leaves the environment unchanged; the
//! budget charges it made are not refunded, matching a failed manifest load.

mod controls;
mod install;
mod kernel;
mod raw;
mod scan;
mod signature;
mod wrapper;

/// The stand-in source scanner, re-exported so the parent `jinja_macros`
/// module can surface it to the A9 property suite.
#[cfg(test)]
pub(crate) use scan::check_stand_in_source;
/// The signature splitter's name accessor, re-exported for the A9 suite.
#[cfg(test)]
pub(crate) use signature::parameter_names;

pub(crate) use controls::{install_bare_stand_in, install_globals_only, install_self_calling_loop};
pub(crate) use install::install_macro_doubles;
pub(crate) use kernel::{ImportRecord, rebind, rebuild_records, render_prelude};
pub(crate) use wrapper::{
    CallerStyle, CapturedMacro, MacroSite, capture_target, initialize_target, wrapper_source,
};

use std::fmt;
use std::sync::Arc;

use minijinja::Error;
use minijinja::value::Value;

use crate::ast::MacroDefinition;
use crate::manifest::budget::ManifestBudget;

/// Prefix the installer reserves for every name it generates.
pub(super) const DOUBLE_PREFIX: &str = "__netsuke_double_";

/// Observer global the generated wrapper calls.
pub(super) const OBSERVER_GLOBAL: &str = "__netsuke_double_observe";

/// What a double does to the macro it names.
pub(crate) enum DoubleMode {
    /// Answer with a compiled stand-in instead of the original macro.
    Substitute {
        /// The stand-in's manifest-style signature and body.
        stand_in: MacroDefinition,
    },
    /// Observe each call and delegate to the original macro.
    Spy,
}

/// One macro name a test replaces or observes.
pub(crate) struct MacroDouble {
    /// Manifest macro name the double applies to.
    pub(crate) public_name: String,
    /// What the double does with each call.
    pub(crate) mode: DoubleMode,
}

/// One call the generated wrapper dispatched.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MacroObservation {
    /// Public macro name that was called.
    pub(crate) name: String,
    /// Bound parameters in declaration order, with omitted arguments
    /// represented as undefined.
    pub(crate) args: Vec<Value>,
    /// Whether the caller supplied a call block in either `caller` style.
    pub(crate) has_caller: bool,
}

/// Observer called once per dispatched wrapper invocation.
pub(crate) type MacroObserver = Arc<dyn Fn(&MacroObservation) -> Result<(), Error> + Send + Sync>;

/// Everything one installation needs from the loader.
pub(crate) struct DoubleInstallation<'a> {
    /// The manifest's macro definitions, in registration order.
    pub(crate) manifest_macros: &'a [MacroDefinition],
    /// The doubles to install, in caller order.
    pub(crate) doubles: &'a [MacroDouble],
    /// The observer each wrapper reports to.
    pub(crate) observer: MacroObserver,
    /// Shared manifest accounting charged for generated source.
    pub(crate) budget: &'a ManifestBudget,
}

/// Reasons an installation rejected its doubles.
#[derive(Debug, thiserror::Error)]
pub(crate) enum MacroDoubleError {
    /// Two doubles name the same manifest macro.
    #[error("macro double `{name}` was installed twice")]
    DuplicateDouble {
        /// The duplicated public name.
        name: String,
    },
    /// A spy named a macro the manifest does not define.
    #[error("no manifest macro is named `{name}` to spy on")]
    MissingSpyTarget {
        /// The spy's public name.
        name: String,
    },
    /// A generated name would be shadowed by caller-controlled source.
    #[error("the reserved name `{name}` collides with {kind}")]
    ReservedName {
        /// The colliding name.
        name: String,
        /// What the name collides with.
        kind: ReservedNameKind,
    },
    /// A stand-in did not compile.
    #[error("stand-in for `{name}` failed to compile: {detail}")]
    StandInCompile {
        /// The double's public name.
        name: String,
        /// The localized compile failure.
        detail: String,
    },
    /// A stand-in would recurse through the public global.
    #[error("stand-in for `{name}` calls its public name and would recurse")]
    StandInRecurses {
        /// The double's public name.
        name: String,
    },
    /// A generated wrapper did not compile.
    #[error("wrapper for `{name}` failed to compile: {detail}")]
    WrapperCompile {
        /// The double's public name.
        name: String,
        /// The localized compile failure.
        detail: String,
    },
    /// The live prelude and the rebuilt records disagree.
    #[error("the macro prelude does not match the manifest: {detail}")]
    PreludeDrift {
        /// What disagreed.
        detail: String,
    },
    /// A target macro could not be captured.
    #[error("macro `{name}` could not be captured from `{template}`: {detail}")]
    Capture {
        /// Template that should export the macro.
        template: String,
        /// Macro that should be exported.
        name: String,
        /// The engine failure.
        detail: String,
    },
}

/// What a reserved name collides with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReservedNameKind {
    /// A name the installer generates.
    Generated,
    /// An existing global, including a manifest variable or macro.
    ExistingGlobal,
}

impl fmt::Display for ReservedNameKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Generated => "the installer's generated namespace",
            Self::ExistingGlobal => "an existing global",
        })
    }
}
