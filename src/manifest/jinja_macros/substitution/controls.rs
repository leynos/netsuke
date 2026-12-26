//! Negative controls that must stay rejected by the spike's verdicts.
//!
//! NC1 replaces only the globals; NC2 imports the bare stand-in; NC3 wraps a
//! target that calls its own public name. Each is a deliberately defective
//! variant kept as a permanent test, so the observation assertions cannot pass
//! vacuously if the real mechanism is bypassed.

use std::collections::BTreeMap;

use minijinja::Environment;

use super::install::{
    checked_records, compile_stand_ins, mode_for, register_observer, require_stand_in,
};
use super::kernel::{rebind, render_prelude};
use super::wrapper::{MacroSite, capture_target, initialize_target, wrapper_source};
use super::{DOUBLE_PREFIX, DoubleInstallation, DoubleMode, MacroDoubleError, MacroObserver};
use crate::manifest::budget::ManifestBudget;
use crate::manifest::jinja_macros::{
    MACRO_IMPORTS_GLOBAL, MacroTemplateRequest, compile_macro_template, make_macro_fn,
};

/// Install stand-ins by replacing only the public globals.
///
/// This is negative control NC1: a direct template call resolves the prelude
/// import, so the replaced global is never reached and nothing is observed.
///
/// # Errors
///
/// Returns the first [`MacroDoubleError`] the installation rejects.
pub(crate) fn install_globals_only(
    env: &mut Environment<'static>,
    installation: &DoubleInstallation<'_>,
) -> Result<(), MacroDoubleError> {
    let records = checked_records(env, installation.manifest_macros)?;
    let mut candidate = env.clone();
    let stand_ins = compile_stand_ins(&mut candidate, installation)?;
    for double in installation.doubles {
        match &double.mode {
            DoubleMode::Substitute { .. } => {
                let target = require_stand_in(&stand_ins, &double.public_name)?;
                candidate.add_function(
                    double.public_name.clone(),
                    make_macro_fn(
                        target.template,
                        target.macro_name,
                        installation.budget.clone(),
                    ),
                );
            }
            DoubleMode::Spy => {
                let last_template = records
                    .iter()
                    .rev()
                    .find(|record| record.name == double.public_name)
                    .map(|record| record.template.clone());
                if let Some(spy_template) = last_template {
                    candidate.add_function(
                        double.public_name.clone(),
                        make_macro_fn(
                            spy_template,
                            double.public_name.clone(),
                            installation.budget.clone(),
                        ),
                    );
                }
            }
        }
    }
    *env = candidate;
    Ok(())
}

/// Install stand-ins by importing the bare stand-in in the prelude.
///
/// This is negative control NC2: it renders the stand-in but journals nothing.
/// The bare template renames the stand-in's macro to the public name, so a
/// stand-in that recurses by its own name is not supported here.
///
/// # Errors
///
/// Returns the first [`MacroDoubleError`] the installation rejects.
pub(crate) fn install_bare_stand_in(
    env: &mut Environment<'static>,
    installation: &DoubleInstallation<'_>,
) -> Result<(), MacroDoubleError> {
    let records = checked_records(env, installation.manifest_macros)?;
    let mut candidate = env.clone();
    let stand_ins = compile_stand_ins(&mut candidate, installation)?;
    let mut replacements = BTreeMap::new();
    let mut last = BTreeMap::new();
    for (position, record) in records.iter().enumerate() {
        let Some(DoubleMode::Substitute { stand_in }) =
            mode_for(installation.doubles, &record.name)
        else {
            continue;
        };
        let target = require_stand_in(&stand_ins, &record.name)?;
        let template = bare_template(position, &record.name);
        let source = format!(
            "{{% macro {}({}) %}}{}{{% endmacro %}}",
            record.name,
            target.arguments.join(", "),
            stand_in.body
        );
        compile_macro_template(
            &mut candidate,
            MacroTemplateRequest {
                template_name: &template,
                source,
                macro_name: &record.name,
                declaration: None,
            },
            installation.budget,
        )
        .map_err(|error| MacroDoubleError::StandInCompile {
            name: record.name.clone(),
            detail: format!("{error:#}"),
        })?;
        replacements.insert(position, template.clone());
        last.insert(record.name.clone(), template);
    }
    let rebound = rebind(&records, &replacements, &[]);
    candidate.add_global(MACRO_IMPORTS_GLOBAL, render_prelude(&rebound));
    for (name, template) in last {
        candidate.add_function(
            name.clone(),
            make_macro_fn(template, name, installation.budget.clone()),
        );
    }
    *env = candidate;
    Ok(())
}

/// Install a wrapper whose target calls the public name.
///
/// This is negative control NC3. The target macro must have a different name:
/// a macro *named* the public name self-binds when it is built (MJ-8), so its
/// recursive call never leaves its own state. A differently named body keeps
/// the public name free, so it binds the wrapper global and each hop starts a
/// fresh state. Only an observer-enforced ceiling can stop that loop.
///
/// # Errors
///
/// Returns the first [`MacroDoubleError`] the installation rejects.
pub(crate) fn install_self_calling_loop(
    env: &mut Environment<'static>,
    public_name: &str,
    observer: MacroObserver,
    budget: &ManifestBudget,
) -> Result<(), MacroDoubleError> {
    let mut candidate = env.clone();
    register_observer(&mut candidate, observer);
    let target_template = format!("{DOUBLE_PREFIX}recursive_{public_name}");
    let target_macro = format!("{DOUBLE_PREFIX}recursive_body");
    compile_macro_template(
        &mut candidate,
        MacroTemplateRequest {
            template_name: &target_template,
            source: format!(
                "{{% macro {target_macro}() %}}{{{{ {public_name}() }}}}{{% endmacro %}}"
            ),
            macro_name: &target_macro,
            declaration: None,
        },
        budget,
    )
    .map_err(|error| MacroDoubleError::StandInCompile {
        name: public_name.to_owned(),
        detail: format!("{error:#}"),
    })?;
    let site = MacroSite {
        template: &target_template,
        macro_name: &target_macro,
    };
    let value = initialize_target(&mut candidate, site, budget)?;
    let target = capture_target(site, &value)?;
    let wrapper = format!("{DOUBLE_PREFIX}loop_wrapper_{public_name}");
    // The global is installed before the wrapper compiles so the target's
    // build-time capture of the public name resolves to this wrapper.
    candidate.add_function(
        public_name.to_owned(),
        make_macro_fn(wrapper.clone(), public_name.to_owned(), budget.clone()),
    );
    compile_macro_template(
        &mut candidate,
        MacroTemplateRequest {
            template_name: &wrapper,
            source: wrapper_source(public_name, &target),
            macro_name: public_name,
            declaration: None,
        },
        budget,
    )
    .map_err(|error| MacroDoubleError::WrapperCompile {
        name: public_name.to_owned(),
        detail: format!("{error:#}"),
    })?;
    *env = candidate;
    Ok(())
}

/// Return the template name for a bare stand-in at `position`.
fn bare_template(position: usize, name: &str) -> String {
    format!("{DOUBLE_PREFIX}bare_{position}_{name}")
}
