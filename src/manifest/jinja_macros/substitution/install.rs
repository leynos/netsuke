//! The substitution installer: validation, compilation, and rebinding.
//!
//! Installation is transactional. Every step runs against a clone, and the
//! caller's environment is replaced only when the whole sequence succeeds. The
//! budget charges made on the way are deliberately not refunded: a failed test
//! load is abandoned, exactly like a failed manifest load.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use minijinja::value::Value;
use minijinja::{Environment, Error};

use super::kernel::{ImportRecord, rebind, rebuild_records, render_prelude};
use super::scan::check_stand_in_source;
use super::wrapper::{CapturedMacro, MacroSite, capture_target, initialize_target, wrapper_source};
use super::{
    DOUBLE_PREFIX, DoubleInstallation, DoubleMode, MacroDouble, MacroDoubleError, MacroObservation,
    MacroObserver, OBSERVER_GLOBAL, ReservedNameKind,
};
use crate::manifest::budget::ManifestBudget;
use crate::manifest::jinja_macros::imports::macro_imports;
use crate::manifest::jinja_macros::{
    MACRO_IMPORTS_GLOBAL, MacroTemplateRequest, compile_macro_template, make_macro_fn,
    parse_macro_name,
};

/// Install `doubles` into `env`, replacing it only when every step succeeds.
///
/// # Errors
///
/// Returns the first [`MacroDoubleError`] the installation rejects.
pub(crate) fn install_macro_doubles(
    env: &mut Environment<'static>,
    installation: &DoubleInstallation<'_>,
) -> Result<(), MacroDoubleError> {
    validate_doubles(env, installation.doubles)?;
    let records = checked_records(env, installation.manifest_macros)?;
    ensure_spy_targets(installation.doubles, &records)?;
    let mut candidate = env.clone();
    // The wrapper encloses the observer when it is built during validation, so
    // the global must exist before any wrapper template is compiled.
    register_observer(&mut candidate, Arc::clone(&installation.observer));
    let stand_ins = compile_stand_ins(&mut candidate, installation)?;
    let plans = plan_wrappers(installation, &records, &stand_ins, &mut candidate)?;
    check_plan_names(&plans)?;
    compile_wrappers(&mut candidate, &plans, installation.budget)?;
    apply_plans(&mut candidate, &records, &plans, installation.budget);
    *env = candidate;
    Ok(())
}

/// Reject duplicate doubles, reserved public names, and observer collisions.
fn validate_doubles(
    env: &Environment<'static>,
    doubles: &[MacroDouble],
) -> Result<(), MacroDoubleError> {
    if env.globals().any(|(name, _value)| name == OBSERVER_GLOBAL) {
        return Err(MacroDoubleError::ReservedName {
            name: OBSERVER_GLOBAL.to_owned(),
            kind: ReservedNameKind::ExistingGlobal,
        });
    }
    let mut seen = BTreeSet::new();
    for double in doubles {
        // The prelude string is itself a global: a double bound to that name
        // would have its callable replace it in `install_globals`, silently
        // dropping every later import.
        if matches!(
            double.public_name.as_str(),
            OBSERVER_GLOBAL | MACRO_IMPORTS_GLOBAL
        ) {
            return Err(MacroDoubleError::ReservedName {
                name: double.public_name.clone(),
                kind: ReservedNameKind::ExistingGlobal,
            });
        }
        if !seen.insert(double.public_name.as_str()) {
            return Err(MacroDoubleError::DuplicateDouble {
                name: double.public_name.clone(),
            });
        }
    }
    Ok(())
}

/// Rebuild the prelude records and prove they match the live global.
pub(super) fn checked_records(
    env: &Environment<'static>,
    definitions: &[crate::ast::MacroDefinition],
) -> Result<Vec<ImportRecord>, MacroDoubleError> {
    let records = rebuild_records(definitions)?;
    let rebuilt = render_prelude(&records);
    let live = macro_imports(env).unwrap_or_default();
    if live == rebuilt {
        Ok(records)
    } else {
        Err(MacroDoubleError::PreludeDrift {
            detail: format!(
                "the live prelude {live:?} does not match the rebuilt prelude {rebuilt:?}"
            ),
        })
    }
}

/// Reject a spy whose public name has no prelude record.
fn ensure_spy_targets(
    doubles: &[MacroDouble],
    records: &[ImportRecord],
) -> Result<(), MacroDoubleError> {
    for double in doubles {
        if matches!(double.mode, DoubleMode::Spy)
            && !records
                .iter()
                .any(|record| record.name == double.public_name)
        {
            return Err(MacroDoubleError::MissingSpyTarget {
                name: double.public_name.clone(),
            });
        }
    }
    Ok(())
}

/// Compile every stand-in and capture the macro each wrapper will delegate to.
pub(super) fn compile_stand_ins(
    env: &mut Environment<'static>,
    installation: &DoubleInstallation<'_>,
) -> Result<BTreeMap<String, CapturedMacro>, MacroDoubleError> {
    let mut targets = BTreeMap::new();
    for (index, double) in installation.doubles.iter().enumerate() {
        let DoubleMode::Substitute { stand_in } = &double.mode else {
            continue;
        };
        let macro_name = parse_macro_name(&stand_in.signature).map_err(|error| {
            MacroDoubleError::StandInCompile {
                name: double.public_name.clone(),
                detail: format!("{error:#}"),
            }
        })?;
        // Reject reserved or recursive references before the validating render
        // below can execute them; installation shares the caller's observer, so
        // a side effect would outlive the discarded candidate.
        check_stand_in_source(&double.public_name, &stand_in.signature, &stand_in.body)?;
        let template = stand_in_template(index, &double.public_name);
        let source = format!(
            "{{% macro {} %}}{}{{% endmacro %}}",
            stand_in.signature, stand_in.body
        );
        compile_macro_template(
            env,
            MacroTemplateRequest {
                template_name: &template,
                source,
                macro_name: &macro_name,
                declaration: Some(stand_in),
            },
            installation.budget,
        )
        .map_err(|error| MacroDoubleError::StandInCompile {
            name: double.public_name.clone(),
            detail: format!("{error:#}"),
        })?;
        let site = MacroSite {
            template: &template,
            macro_name: &macro_name,
        };
        let value = initialize_target(env, site, installation.budget)?;
        let target = capture_target(site, &value)?;
        targets.insert(double.public_name.clone(), target);
    }
    Ok(targets)
}

/// One wrapper to compile and the prelude position it occupies.
pub(super) struct WrapperPlan {
    /// Position in the final prelude.
    pub(super) position: usize,
    /// Public name the wrapper binds.
    pub(super) name: String,
    /// Template the wrapper is compiled under.
    pub(super) template: String,
    /// Macro the wrapper delegates to.
    pub(super) target: CapturedMacro,
}

/// Resolve the target and wrapper template for every selected record.
fn plan_wrappers(
    installation: &DoubleInstallation<'_>,
    records: &[ImportRecord],
    stand_ins: &BTreeMap<String, CapturedMacro>,
    env: &mut Environment<'_>,
) -> Result<Vec<WrapperPlan>, MacroDoubleError> {
    let mut plans = Vec::new();
    for (position, record) in records.iter().enumerate() {
        let Some(mode) = mode_for(installation.doubles, &record.name) else {
            continue;
        };
        let target = match mode {
            DoubleMode::Substitute { .. } => require_stand_in(stand_ins, &record.name)?,
            DoubleMode::Spy => {
                let site = MacroSite {
                    template: &record.template,
                    macro_name: &record.name,
                };
                let value = initialize_target(env, site, installation.budget)?;
                capture_target(site, &value)?
            }
        };
        plans.push(WrapperPlan {
            position,
            name: record.name.clone(),
            template: wrapper_template(position, &record.name),
            target,
        });
    }
    let mut position = records.len();
    for double in installation.doubles {
        if matches!(double.mode, DoubleMode::Substitute { .. })
            && !records
                .iter()
                .any(|record| record.name == double.public_name)
        {
            plans.push(WrapperPlan {
                position,
                name: double.public_name.clone(),
                template: wrapper_template(position, &double.public_name),
                target: require_stand_in(stand_ins, &double.public_name)?,
            });
            position += 1;
        }
    }
    Ok(plans)
}

/// Return the double mode selected for `name`, if any.
pub(super) fn mode_for<'a>(doubles: &'a [MacroDouble], name: &str) -> Option<&'a DoubleMode> {
    doubles
        .iter()
        .find(|double| double.public_name == name)
        .map(|double| &double.mode)
}

/// Return a compiled stand-in, or the capture error that should have fired.
pub(super) fn require_stand_in(
    stand_ins: &BTreeMap<String, CapturedMacro>,
    name: &str,
) -> Result<CapturedMacro, MacroDoubleError> {
    stand_ins
        .get(name)
        .cloned()
        .ok_or_else(|| MacroDoubleError::Capture {
            template: name.to_owned(),
            name: name.to_owned(),
            detail: "the stand-in was not compiled".to_owned(),
        })
}

/// Reject wrapper parameters that would shadow a generated name.
fn check_plan_names(plans: &[WrapperPlan]) -> Result<(), MacroDoubleError> {
    for plan in plans {
        for argument in &plan.target.arguments {
            if argument.starts_with(DOUBLE_PREFIX) || argument == OBSERVER_GLOBAL {
                return Err(MacroDoubleError::ReservedName {
                    name: argument.clone(),
                    kind: ReservedNameKind::Generated,
                });
            }
        }
    }
    Ok(())
}

/// Compile every planned wrapper template.
fn compile_wrappers(
    env: &mut Environment<'static>,
    plans: &[WrapperPlan],
    budget: &ManifestBudget,
) -> Result<(), MacroDoubleError> {
    for plan in plans {
        let source = wrapper_source(&plan.name, &plan.target);
        compile_macro_template(
            env,
            MacroTemplateRequest {
                template_name: &plan.template,
                source,
                macro_name: &plan.name,
                declaration: None,
            },
            budget,
        )
        .map_err(|error| MacroDoubleError::WrapperCompile {
            name: plan.name.clone(),
            detail: format!("{error:#}"),
        })?;
    }
    Ok(())
}

/// Write the rebound prelude and point each selected global at its wrapper.
fn apply_plans(
    env: &mut Environment<'static>,
    records: &[ImportRecord],
    plans: &[WrapperPlan],
    budget: &ManifestBudget,
) {
    let wrappers: BTreeMap<usize, String> = plans
        .iter()
        .map(|plan| (plan.position, plan.template.clone()))
        .collect();
    let appended: Vec<(String, String)> = plans
        .iter()
        .filter(|plan| plan.position >= records.len())
        .map(|plan| (plan.template.clone(), plan.name.clone()))
        .collect();
    let rebound = rebind(records, &wrappers, &appended);
    env.add_global(MACRO_IMPORTS_GLOBAL, render_prelude(&rebound));
    install_globals(env, plans, budget);
}

/// Replace each selected global with the wrapper of its last record.
fn install_globals(env: &mut Environment<'static>, plans: &[WrapperPlan], budget: &ManifestBudget) {
    let mut last: BTreeMap<&str, &WrapperPlan> = BTreeMap::new();
    for plan in plans {
        last.insert(plan.name.as_str(), plan);
    }
    for (name, plan) in last {
        env.add_function(
            name.to_owned(),
            make_macro_fn(plan.template.clone(), name.to_owned(), budget.clone()),
        );
    }
}

/// Register the observer function the generated wrappers call.
pub(super) fn register_observer(env: &mut Environment<'static>, observer: MacroObserver) {
    env.add_function(
        OBSERVER_GLOBAL,
        move |name: String, args: Vec<Value>, has_caller: bool| -> Result<Value, Error> {
            observer(&MacroObservation {
                name,
                args,
                has_caller,
            })?;
            Ok(Value::UNDEFINED)
        },
    );
}

/// Return the template name for the stand-in of `name` at `index`.
fn stand_in_template(index: usize, name: &str) -> String {
    format!("{DOUBLE_PREFIX}stand_in_{index}_{name}")
}

/// Return the template name for the wrapper at prelude position `position`.
fn wrapper_template(position: usize, name: &str) -> String {
    format!("{DOUBLE_PREFIX}wrapper_{position}_{name}")
}
