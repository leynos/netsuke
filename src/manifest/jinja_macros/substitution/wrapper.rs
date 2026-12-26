//! Capture of delegation targets and generation of journalling wrappers.
//!
//! A wrapper macro observes one dispatched call and then delegates to a target
//! template captured before rebinding. The wrapper is generated from the
//! target's own `arguments` and `caller` attributes rather than by parsing its
//! signature, so defaults, keyword validation, and call blocks keep the
//! target's semantics.

use minijinja::Environment;
use minijinja::value::Value;

use super::{DOUBLE_PREFIX, MacroDoubleError, OBSERVER_GLOBAL};
use crate::manifest::budget::ManifestBudget;
use crate::manifest::jinja_macros::invocation::initialize_macro_within_budget;

/// Expression recorded in place of a declared `caller` parameter.
///
/// A defined caller is always a macro value, which must never be stored; an
/// omitted caller stays undefined so the journal preserves the omitted/passed
/// distinction in both `caller` styles.
const CALLER_EXPRESSION: &str = "('<caller>' if caller is defined else caller)";

/// How a captured macro accepts a call block.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CallerStyle {
    /// The macro neither declares nor references `caller`.
    None,
    /// The body references `caller` without declaring it.
    Referenced,
    /// `caller` is a declared parameter.
    Declared,
}

impl CallerStyle {
    /// Return whether the wrapper must forward a call block to its target.
    const fn forwards_caller(self) -> bool {
        matches!(self, Self::Referenced)
    }

    /// Return whether the observation can report a supplied call block.
    const fn observes_caller(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// A macro captured so a generated wrapper can delegate to it.
#[derive(Clone, Debug)]
pub(crate) struct CapturedMacro {
    /// Template that exports the target macro.
    pub(crate) template: String,
    /// Macro exported by `template`.
    pub(crate) macro_name: String,
    /// Parameter names in declaration order.
    pub(crate) arguments: Vec<String>,
    /// How the target accepts a call block.
    pub(crate) caller: CallerStyle,
}

/// A template and the macro it exports.
#[derive(Clone, Copy)]
pub(crate) struct MacroSite<'a> {
    /// Template that exports the macro.
    pub(crate) template: &'a str,
    /// Macro exported by the template.
    pub(crate) macro_name: &'a str,
}

impl MacroSite<'_> {
    /// Describe why the macro at this site cannot be captured.
    fn capture_error(self, detail: String) -> MacroDoubleError {
        MacroDoubleError::Capture {
            template: self.template.to_owned(),
            name: self.macro_name.to_owned(),
            detail,
        }
    }
}

/// Charge `budget` to initialize the macro `site` names and return its value.
///
/// # Errors
///
/// Returns [`MacroDoubleError::Capture`] when the budget is exhausted or the
/// template or macro cannot be loaded.
pub(crate) fn initialize_target(
    env: &mut Environment<'_>,
    site: MacroSite<'_>,
    budget: &ManifestBudget,
) -> Result<Value, MacroDoubleError> {
    initialize_macro_within_budget(env, site.template, site.macro_name, budget)
        .map_err(|error| site.capture_error(error.to_string()))
}

/// Read how to delegate to an initialized macro, without evaluating anything.
///
/// # Errors
///
/// Returns [`MacroDoubleError::Capture`] when the macro's attributes cannot be
/// read.
pub(crate) fn capture_target(
    site: MacroSite<'_>,
    value: &Value,
) -> Result<CapturedMacro, MacroDoubleError> {
    let arguments = macro_arguments(value).map_err(|detail| site.capture_error(detail))?;
    let caller = caller_style(value, &arguments).map_err(|detail| site.capture_error(detail))?;
    Ok(CapturedMacro {
        template: site.template.to_owned(),
        macro_name: site.macro_name.to_owned(),
        arguments,
        caller,
    })
}

/// Read a macro value's parameter names in declaration order.
fn macro_arguments(value: &Value) -> Result<Vec<String>, String> {
    let arguments = value
        .get_attr("arguments")
        .map_err(|error| format!("cannot read the `arguments` attribute: {error}"))?;
    let items = arguments
        .try_iter()
        .map_err(|error| format!("the `arguments` attribute does not iterate: {error}"))?;
    items
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| "a macro parameter name is not a string".to_owned())
        })
        .collect()
}

/// Classify how a macro value accepts call blocks.
fn caller_style(value: &Value, arguments: &[String]) -> Result<CallerStyle, String> {
    let caller_attribute = value
        .get_attr("caller")
        .map_err(|error| format!("cannot read the `caller` attribute: {error}"))?;
    let referenced = bool::try_from(caller_attribute)
        .map_err(|_error| "the `caller` attribute is not a boolean".to_owned())?;
    Ok(if referenced {
        CallerStyle::Referenced
    } else if arguments.iter().any(|argument| argument == "caller") {
        CallerStyle::Declared
    } else {
        CallerStyle::None
    })
}

/// Generate a wrapper macro that observes one call and delegates to `target`.
///
/// The observation happens before delegation, so a target failure still leaves
/// exactly one record. Whitespace control keeps the wrapper's output equal to
/// the target's: nothing but the target's rendered text escapes the macro.
pub(crate) fn wrapper_source(public_name: &str, target: &CapturedMacro) -> String {
    let parameters = target.arguments.join(", ");
    let observed = target
        .arguments
        .iter()
        .map(|argument| {
            if argument == "caller" && target.caller == CallerStyle::Declared {
                CALLER_EXPRESSION.to_owned()
            } else {
                argument.clone()
            }
        })
        .collect::<Vec<String>>()
        .join(", ");
    let caller_flag = if target.caller.observes_caller() {
        "caller is defined"
    } else {
        "false"
    };
    let forwarded = forwarding_arguments(target, &parameters);
    // The alias carries the reserved prefix, so it can never equal the public
    // name: a wrapper whose macro name equalled its target alias would
    // overwrite the target in its own closure and recurse.
    let alias = format!("{DOUBLE_PREFIX}target_{public_name}");
    format!(
        concat!(
            "{{% from '{template}' import {macro} as {alias} %}}\n",
            "{{% macro {public_name}({parameters}) %}}\n",
            "{{%- do {observer}('{public_name}', [{observed}], {caller_flag}) -%}}\n",
            "{{{{ {alias}({forwarded}) }}}}\n",
            "{{%- endmacro %}}"
        ),
        template = target.template,
        macro = target.macro_name,
        alias = alias,
        observer = OBSERVER_GLOBAL,
        public_name = public_name,
        parameters = parameters,
        observed = observed,
        caller_flag = caller_flag,
        forwarded = forwarded,
    )
}

/// Render the target call's argument list, forwarding a call block if needed.
fn forwarding_arguments(target: &CapturedMacro, parameters: &str) -> String {
    match (target.caller.forwards_caller(), parameters.is_empty()) {
        (true, true) => "caller=caller".to_owned(),
        (true, false) => format!("{parameters}, caller=caller"),
        (false, _) => parameters.to_owned(),
    }
}
