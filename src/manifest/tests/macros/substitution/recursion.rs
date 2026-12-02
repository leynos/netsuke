//! A8 recursion parity and the measured spy frame shift.
//!
//! The engine's frame limit is the only in-process bound for self-recursive
//! macros. A spy adds exactly one macro call before delegating, so the deepest
//! successful recursion is one level lower than the baseline; the boundary is
//! measured rather than assumed (D23).

use anyhow::{Result as AnyResult, ensure};
use minijinja::ErrorKind;
use rstest::rstest;

use super::support::{RecordingObserver, install_ok, observer, spy};
use super::{Probe, counting_probe, definition, render};
use crate::manifest::ManifestBudgetLimits;
use crate::manifest::budget::ManifestBudget;
use crate::manifest::jinja_macros::render_template_with_budget;

/// A fuel-bounded recursive macro fails the same way when spied.
#[rstest]
fn recursion_parity_under_a_fuel_bound(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition(
        "down(n)",
        "{% if n > 0 %}{{ n }}{{ down(n - 1) }}{% endif %}",
    )];
    let installed = install_ok(&definitions, &[spy("down")], &observer, &counting_probe)?;
    let template = "{{ down(50) }}";
    let limits = ManifestBudgetLimits {
        evaluation_fuel: 100,
        manifest_fuel: 100,
        ..ManifestBudgetLimits::default()
    };

    let baseline_error = render_template_with_budget(
        &installed.baseline,
        template,
        &(),
        &ManifestBudget::new(limits)?,
    )
    .expect_err("the unwrapped recursion should exhaust 100 units of fuel");
    let spied_error = render_template_with_budget(
        &installed.installed,
        template,
        &(),
        &ManifestBudget::new(limits)?,
    )
    .expect_err("the spied recursion should exhaust 100 units of fuel");
    ensure!(
        baseline_error.kind() == spied_error.kind(),
        "recursion parity lost: baseline {:?}, spied {:?}",
        baseline_error.kind(),
        spied_error.kind()
    );
    ensure!(
        spied_error.kind() == ErrorKind::OutOfFuel,
        "the fuel bound should stop the recursion, got {:?}: {spied_error}",
        spied_error.kind()
    );
    Ok(())
}

/// Return the largest recursion depth that renders successfully.
fn max_recursion_depth(env: &minijinja::Environment<'static>) -> usize {
    let mut deepest = 0;
    for depth in 1..=200 {
        let template = format!("{{{{ down({depth}) }}}}");
        if render(env, &template).is_ok() {
            deepest = depth;
        } else {
            break;
        }
    }
    deepest
}

/// A spy consumes exactly one extra macro frame at the engine limit.
#[rstest]
fn spy_consumes_one_extra_recursion_frame(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition(
        "down(n)",
        "{% if n > 0 %}{{ down(n - 1) }}{% endif %}",
    )];
    let installed = install_ok(&definitions, &[spy("down")], &observer, &counting_probe)?;
    let baseline = max_recursion_depth(&installed.baseline);
    let spied = max_recursion_depth(&installed.installed);

    ensure!(
        baseline > spied,
        "the spy should reduce the available depth: baseline {baseline}, spied {spied}"
    );
    ensure!(
        baseline == 82 && spied == 81,
        "the measured boundary should stay 82 unwrapped and 81 spied, got {baseline} and {spied}"
    );
    Ok(())
}

/// A self-recursive macro reaches the engine frame limit when spied too.
#[rstest]
fn recursion_limit_parity(observer: RecordingObserver, counting_probe: Probe) -> AnyResult<()> {
    let definitions = [definition(
        "countdown(n)",
        "{% if n > 0 %}{{ n }}{{ countdown(n - 1) }}{% endif %}",
    )];
    let installed = install_ok(
        &definitions,
        &[spy("countdown")],
        &observer,
        &counting_probe,
    )?;
    let template = "{{ countdown(1000) }}";
    let baseline_error = render(&installed.baseline, template)
        .expect_err("the unwrapped recursion should reach the engine frame limit");
    let spied_error = render(&installed.installed, template)
        .expect_err("the spied recursion should reach the engine frame limit");

    ensure!(
        baseline_error.kind() == spied_error.kind(),
        "recursion parity lost: baseline {:?}, spied {:?}",
        baseline_error.kind(),
        spied_error.kind()
    );
    ensure!(
        spied_error.kind() == ErrorKind::InvalidOperation
            && spied_error.to_string().contains("recursion limit exceeded"),
        "the frame limit should stop the recursion, got {:?}: {spied_error}",
        spied_error.kind()
    );
    Ok(())
}
