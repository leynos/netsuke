//! Budget accounting for capturing the macro a wrapper delegates to.
//!
//! Initializing a target evaluates its template, so it draws on the shared
//! fuel. Reading the initialized macro evaluates nothing and must stay free.

use anyhow::{Result as AnyResult, bail, ensure};
use minijinja::Environment;
use rstest::rstest;
use test_support::{EnLocalizer, en_localizer, fluent::normalize_fluent_isolates};

use super::support::{RecordingObserver, observer, spy};
use super::{definition, macro_document, strict_env};
use crate::ast::MacroDefinition;
use crate::manifest::ManifestBudgetLimits;
use crate::manifest::budget::{ManifestBudget, ManifestBudgetStage};
use crate::manifest::jinja_macros::{
    DoubleInstallation, MacroDoubleError, MacroSite, capture_target, initialize_target,
    install_macro_doubles, rebuild_records, register_manifest_macros_with_budget,
};

/// Register one `greet` macro under a budget that a single reservation empties.
fn registered_greet() -> AnyResult<(Environment<'static>, ManifestBudget, [MacroDefinition; 1])> {
    let mut env = strict_env();
    let budget = ManifestBudget::new(ManifestBudgetLimits {
        manifest_fuel: 1_000,
        ..ManifestBudgetLimits::default()
    })?;
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    register_manifest_macros_with_budget(&macro_document(&definitions)?, &mut env, &budget)?;
    Ok((env, budget, definitions))
}

/// Require a capture failure that reports exhausted macro fuel.
fn ensure_macro_fuel_exhausted(error: &MacroDoubleError) -> AnyResult<()> {
    let MacroDoubleError::Capture { detail, .. } = error else {
        bail!("the refusal should come from target capture: {error:?}");
    };
    let normalized = normalize_fluent_isolates(detail);
    ensure!(
        normalized.contains("resource budget exhausted") && normalized.contains("during macro"),
        "the refusal should report exhausted macro fuel: {normalized}"
    );
    Ok(())
}

/// Installing a spy initializes its target's template, so it needs fuel too.
#[rstest]
fn capturing_a_target_draws_on_the_shared_fuel(
    en_localizer: EnLocalizer,
    observer: RecordingObserver,
) -> AnyResult<()> {
    let _en = en_localizer;
    let (mut env, budget, definitions) = registered_greet()?;
    budget.reserve_fuel(ManifestBudgetStage::Macro)?;

    let error = install_macro_doubles(
        &mut env,
        &DoubleInstallation {
            manifest_macros: &definitions,
            doubles: &[spy("greet")],
            observer: observer.observer(),
            budget: &budget,
        },
    )
    .expect_err("an exhausted manifest cannot capture another target");
    ensure_macro_fuel_exhausted(&error)
}

/// Only the initialization command spends fuel: once a target is initialized,
/// reading it succeeds even when no fuel is left to initialize it again.
#[rstest]
fn reading_an_initialized_target_needs_no_fuel(en_localizer: EnLocalizer) -> AnyResult<()> {
    let _en = en_localizer;
    let (mut env, budget, definitions) = registered_greet()?;
    let records = rebuild_records(&definitions)?;
    let [record] = records.as_slice() else {
        bail!("one definition should give one record: {records:?}");
    };
    let site = MacroSite {
        template: &record.template,
        macro_name: &record.name,
    };
    let before = budget.reserve_fuel(ManifestBudgetStage::Macro)?;
    budget.refund_unused_fuel(before);
    let value = initialize_target(&mut env, site, &budget)?;
    let after = budget.reserve_fuel(ManifestBudgetStage::Macro)?;
    ensure!(
        after < before,
        "initialization should spend fuel: {before} before, {after} after"
    );

    let captured = capture_target(site, &value)?;
    ensure!(
        captured.arguments == ["name"],
        "the initialized macro should be readable: {captured:?}"
    );
    let error = initialize_target(&mut env, site, &budget)
        .expect_err("initialization must need fuel that the read did not");
    ensure_macro_fuel_exhausted(&error)
}
