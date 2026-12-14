//! A7: every installation shape the installer must reject.
//!
//! The cases cover the typed rejections and the scanner's recursion guard, so a
//! stand-in cannot hide a public-name call in its body, its raw blocks, or its
//! signature defaults.

use anyhow::{Result as AnyResult, ensure};
use rstest::rstest;

use super::support::{RecordingObserver, install_error, prepare, spy, substitute};
use super::{Probe, definition};
use crate::manifest::jinja_macros::{
    DoubleInstallation, MacroDoubleError, install_macro_doubles, macro_imports_global_name,
};

/// The observer global name the installer reserves.
const OBSERVER_GLOBAL: &str = "__netsuke_double_observe";

/// One installation shape that the installer must reject.
#[derive(Clone, Copy)]
enum Rejection {
    /// Two doubles naming one macro.
    DuplicateDouble,
    /// A spy with no prelude record.
    MissingSpyTarget,
    /// A global already named like the observer.
    ExistingObserverGlobal,
    /// A stand-in parameter using a generated prefix.
    GeneratedPrefixParameter,
    /// A substitute whose public name is the observer global, with no record.
    UnboundObserverName,
    /// A substitute whose public name is the macro-prelude global.
    UnboundPreludeName,
}

impl Rejection {
    /// Return the rejection's label for failure messages.
    const fn label(self) -> &'static str {
        match self {
            Self::DuplicateDouble => "duplicate double",
            Self::MissingSpyTarget => "missing spy target",
            Self::ExistingObserverGlobal => "existing observer global",
            Self::GeneratedPrefixParameter => "generated-prefix parameter",
            Self::UnboundObserverName => "unbound observer name",
            Self::UnboundPreludeName => "unbound prelude name",
        }
    }

    /// Run the installation that this rejection describes.
    fn install(
        self,
        observer: &RecordingObserver,
        counting_probe: &Probe,
    ) -> AnyResult<MacroDoubleError> {
        let definitions = [definition("greet(name)", "Hello {{ name }}")];
        match self {
            Self::DuplicateDouble => install_error(
                &definitions,
                &[spy("greet"), spy("greet")],
                observer,
                counting_probe,
            ),
            Self::MissingSpyTarget => {
                install_error(&definitions, &[spy("absent")], observer, counting_probe)
            }
            Self::GeneratedPrefixParameter => install_error(
                &definitions,
                &[substitute("greet", "stub(__netsuke_double_target_x)", "S")],
                observer,
                counting_probe,
            ),
            Self::UnboundObserverName => install_error(
                &definitions,
                &[substitute(OBSERVER_GLOBAL, "stub()", "S")],
                observer,
                counting_probe,
            ),
            Self::UnboundPreludeName => install_error(
                &definitions,
                &[substitute(macro_imports_global_name(), "stub()", "S")],
                observer,
                counting_probe,
            ),
            Self::ExistingObserverGlobal => {
                let (mut env, budget) = prepare(&definitions, counting_probe)?;
                env.add_global(OBSERVER_GLOBAL, "taken");
                install_macro_doubles(
                    &mut env,
                    &DoubleInstallation {
                        manifest_macros: &definitions,
                        doubles: &[spy("greet")],
                        observer: observer.observer(),
                        budget: &budget,
                    },
                )
                .map_or_else(Ok, |()| anyhow::bail!("installation should fail"))
            }
        }
    }

    /// Return whether `error` is the variant this rejection expects.
    fn matches(self, error: &MacroDoubleError) -> bool {
        match self {
            Self::DuplicateDouble => matches!(error, MacroDoubleError::DuplicateDouble { .. }),
            Self::MissingSpyTarget => matches!(error, MacroDoubleError::MissingSpyTarget { .. }),
            Self::ExistingObserverGlobal
            | Self::GeneratedPrefixParameter
            | Self::UnboundObserverName
            | Self::UnboundPreludeName => matches!(error, MacroDoubleError::ReservedName { .. }),
        }
    }
}

/// Every invalid installation returns its typed rejection.
#[test]
fn invalid_installations_are_rejected() -> AnyResult<()> {
    let rejections = [
        Rejection::DuplicateDouble,
        Rejection::MissingSpyTarget,
        Rejection::ExistingObserverGlobal,
        Rejection::GeneratedPrefixParameter,
        Rejection::UnboundObserverName,
        Rejection::UnboundPreludeName,
    ];
    for rejection in rejections {
        let observer = RecordingObserver::new();
        let counting_probe = Probe::default();
        let error = rejection.install(&observer, &counting_probe)?;
        ensure!(
            rejection.matches(&error),
            "{}: expected its own rejection, got {error}",
            rejection.label()
        );
    }
    Ok(())
}

/// Scanner bypasses cannot hide a recursive stand-in call.
#[rstest]
#[case::nested_map("{{ {'x': {}} and greet() }}")]
#[case::raw_block("{% raw %}{{ '{% endraw %}{{ greet() }}")]
#[case::embedded_statement("{% raw %}{% ignored {% endraw %}{{ greet() }}{{ \"{% endraw %}\" }}")]
#[case::control_marker_spacing("{% raw %}{% endraw + %}{{ '{% endraw %}{{ greet() }}")]
#[case::leading_marker_minus("{%- raw %}{{ '{% endraw %}{{ greet() }}")]
#[case::leading_marker_plus("{%+ raw %}{{ '{% endraw %}{{ greet() }}")]
fn stand_in_scanner_cannot_be_bypassed(#[case] body: &'static str) -> AnyResult<()> {
    reject_recursive_stand_in("stub()", body)
}

/// A rejected stand-in must not run its body during the validating render.
///
/// Installation shares the caller's observer, so a side effect recorded while
/// validating a candidate that is then discarded would outlive the failure.
#[rstest]
fn a_rejected_stand_in_records_no_observation() -> AnyResult<()> {
    let definitions = [definition("greet(name)", "Hello {{ name }}")];
    let body = concat!(
        "{% endmacro %}{% do __netsuke_double_observe('greet', [], false) %}",
        "{% macro unused() %}"
    );
    let doubles = [substitute("greet", "stub()", body)];
    let observer = RecordingObserver::new();
    let counting_probe = Probe::default();
    let error = install_error(&definitions, &doubles, &observer, &counting_probe)?;
    ensure!(
        matches!(error, MacroDoubleError::ReservedName { .. }),
        "the reserved observer reference should be rejected, got {error}"
    );
    ensure!(
        observer.observations().is_empty(),
        "the discarded candidate must not record an observation, got {:?}",
        observer.names()
    );
    Ok(())
}

/// A call to the public name hidden in a stand-in default is rejected.
#[rstest]
fn a_stand_in_default_cannot_call_the_public_name() -> AnyResult<()> {
    reject_recursive_stand_in("stub(x=greet())", "{{ x }}")
}

/// A default runs before its own parameter is assigned, so it cannot call it.
#[rstest]
fn a_stand_in_default_cannot_reference_its_own_parameter() -> AnyResult<()> {
    reject_recursive_stand_in("stub(greet=greet())", "ok")
}

/// Install a stand-in that should be rejected for calling the public name.
fn reject_recursive_stand_in(signature: &str, body: &str) -> AnyResult<()> {
    let definitions = [definition("greet(name)", "Hello {{ name }}")];
    let doubles = [substitute("greet", signature, body)];
    let observer = RecordingObserver::new();
    let counting_probe = Probe::default();
    let error = install_error(&definitions, &doubles, &observer, &counting_probe)?;
    ensure!(
        matches!(error, MacroDoubleError::StandInRecurses { .. }),
        "the stand-in should be rejected, got {error}"
    );
    Ok(())
}
