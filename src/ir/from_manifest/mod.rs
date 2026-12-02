//! Manifest-to-IR conversion helpers.
//!
//! Implements [`BuildGraph::from_manifest`], which lowers a parsed
//! [`crate::ast::NetsukeManifest`] into a [`BuildGraph`].  Delegates
//! template rendering to [`crate::manifest::render`], command interpolation
//! to [`super::cmd_interpolate`], and cycle/missing-dependency detection to
//! [`super::cycle`].

use std::sync::Arc;

use camino::Utf8PathBuf;

use crate::ast::{NetsukeManifest, Recipe, Rule, Target};
use crate::localization::{self, keys};
use crate::manifest::ManifestBudgetLimits;
use crate::recipe_shell::RecipeShell;

use super::{
    cmd_interpolate::RecipeExpansionBudget,
    cycle::{self, CycleDetectionReport},
    graph::{BuildEdge, BuildGraph, DependencyOrder, EdgeOutputVisibility, IrGenError, IrHashMap},
};

mod support;

#[cfg(kani)]
use support::find_duplicates;
use support::{
    ActionBindings, duplicate_output_error, get_target_display_name, insert_edge_for_outputs,
    register_action, resolve_rule, to_paths,
};

/// Name the recipe data resolved for one target before edge insertion.
struct TargetRecipe {
    /// Recipe template resolved for the target.
    recipe: Recipe,
    /// Rule template when the target is rule-backed.
    rule_template: Option<Arc<Rule>>,
    /// Edge-local progress label for inline recipes.
    progress_label: Option<String>,
}

/// Groups the stable inputs required while lowering manifest targets.
struct TargetLoweringContext<'a> {
    /// Rules available to rule-backed targets.
    rule_map: &'a IrHashMap<String, Arc<Rule>>,
    /// Interpreter that will receive completed legacy recipe text.
    shell: RecipeShell,
    /// Shared ceiling for delayed path-placeholder expansion in this pass.
    expansion_budget: &'a mut RecipeExpansionBudget,
}

impl BuildGraph {
    /// Transform a manifest into a [`BuildGraph`].
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError`] when a referenced rule is missing, multiple rules
    /// are specified for a single target, no rule is provided, or a directly
    /// deserialized manifest violates the recipe contract.
    pub fn from_manifest(manifest: &NetsukeManifest) -> Result<Self, IrGenError> {
        Self::from_manifest_for_shell(manifest, RecipeShell::host_default())
    }

    /// Transform a manifest into a graph for one legacy recipe interpreter.
    ///
    /// Path placeholders are lowered at this boundary, so their quoting must
    /// match the interpreter that later receives the completed recipe text.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError`] when a referenced rule is missing, multiple rules
    /// are specified for a single target, no rule is provided, or a directly
    /// deserialized manifest violates the recipe contract.
    #[doc(hidden)]
    pub fn from_manifest_for_shell(
        manifest: &NetsukeManifest,
        shell: RecipeShell,
    ) -> Result<Self, IrGenError> {
        Self::from_manifest_for_shell_with_limits(manifest, shell, &ManifestBudgetLimits::default())
    }

    /// Transform a manifest into a graph with explicit rendering ceilings.
    ///
    /// `{{ ins }}` and `{{ outs }}` bindings are expanded after manifest
    /// rendering, so the same byte ceiling that bounds rendered output also
    /// bounds their aggregate delayed expansion. The budget spans every target
    /// and action in this call; splitting an expansion across recipes cannot
    /// reset it.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError`] when a referenced rule is missing, multiple rules
    /// are specified for a single target, no rule is provided, a directly
    /// deserialized manifest violates the recipe contract, or delayed binding
    /// expansion exceeds `limits.rendered_manifest_bytes`.
    #[doc(hidden)]
    pub fn from_manifest_for_shell_with_limits(
        manifest: &NetsukeManifest,
        shell: RecipeShell,
        limits: &ManifestBudgetLimits,
    ) -> Result<Self, IrGenError> {
        manifest
            .validate_recipes()
            .map_err(|message| IrGenError::InvalidManifest { message })?;
        let mut graph = Self::default();
        let mut rule_map = IrHashMap::<String, Arc<Rule>>::default();
        let mut expansion_budget = RecipeExpansionBudget::new(limits.rendered_manifest_bytes);

        Self::process_rules(manifest, &mut rule_map);
        Self::process_targets(
            manifest,
            &mut graph,
            TargetLoweringContext {
                rule_map: &rule_map,
                shell,
                expansion_budget: &mut expansion_budget,
            },
        )?;
        Self::process_defaults(manifest, &mut graph.default_targets);

        graph.detect_cycles()?;

        Ok(graph)
    }

    /// Collect rule templates without deduplicating them.
    ///
    /// Rules are stored verbatim and expanded later when targets reference
    /// them. This allows each target's input and output paths to be embedded in
    /// the resulting command, meaning identical rule definitions may yield
    /// distinct actions once interpolated.
    fn process_rules(manifest: &NetsukeManifest, rule_map: &mut IrHashMap<String, Arc<Rule>>) {
        for rule in &manifest.rules {
            rule_map.insert(rule.name.clone(), Arc::new(rule.clone()));
        }
    }

    /// Build an action and edge for every manifest target.
    ///
    /// Rule-backed targets resolve a single template first; command and script
    /// targets interpolate their command directly. Each resolved action is
    /// registered once under its content hash, and the resulting edge is
    /// stored once and indexed by every explicit output.
    /// Target descriptions remain discovery metadata; named-rule descriptions
    /// control progress. Inline recipes carry an edge-local label so Ninja
    /// avoids its generated-command fallback.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError`] when a target writes an output already claimed by
    /// an earlier target or by a sibling output in the same target, when a
    /// rule selector does not resolve to exactly one rule, or when command
    /// interpolation fails.
    fn process_targets(
        manifest: &NetsukeManifest,
        graph: &mut Self,
        context: TargetLoweringContext<'_>,
    ) -> Result<(), IrGenError> {
        let TargetLoweringContext {
            rule_map,
            shell,
            expansion_budget,
        } = context;
        for target in manifest.actions.iter().chain(&manifest.targets) {
            let outputs = to_paths(&target.name);
            let inputs = to_paths(&target.sources);
            let implicit_deps = to_paths(&target.deps);
            tracing::debug!(
                implicit_deps_count = implicit_deps.len(),
                "populating implicit dependencies for target",
            );
            if let Some(error) = duplicate_output_error(&outputs, graph) {
                return Err(error);
            }

            let TargetRecipe {
                recipe,
                rule_template,
                progress_label,
            } = Self::resolve_target_recipe(target, &outputs, rule_map)?;
            let description = rule_template
                .as_ref()
                .and_then(|template| template.description.as_deref());
            let action_id = register_action(
                &mut graph.actions,
                recipe,
                description,
                ActionBindings {
                    inputs: &inputs,
                    outputs: &outputs,
                    shell,
                    budget: &mut *expansion_budget,
                },
            )?;

            let edge = BuildEdge {
                action_id,
                progress_label,
                inputs,
                implicit_deps,
                dependency_order: target.dependency_order.into(),
                explicit_outputs: outputs,
                implicit_outputs: Vec::new(),
                order_only_deps: to_paths(&target.order_only_deps),
                phony: target.phony,
                always: target.always,
                output_visibility: if target.console {
                    EdgeOutputVisibility::Immediate
                } else {
                    EdgeOutputVisibility::Buffered
                },
            };

            #[cfg(not(kani))]
            insert_edge_for_outputs(graph, edge)?;
            #[cfg(kani)]
            insert_edge_for_outputs(graph, edge);
        }
        Ok(())
    }

    /// Resolve one target's recipe template, progress label, and rule template.
    ///
    /// Target descriptions remain discovery metadata. Named rule descriptions
    /// stay authoritative; inline edges carry their own edge-local progress
    /// label.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError`] when a rule-backed target's selector does not
    /// resolve to exactly one rule.
    fn resolve_target_recipe(
        target: &Target,
        outputs: &[Utf8PathBuf],
        rule_map: &IrHashMap<String, Arc<Rule>>,
    ) -> Result<TargetRecipe, IrGenError> {
        match &target.recipe {
            Recipe::Rule { rule } => {
                let target_name = get_target_display_name(outputs);
                let tmpl = resolve_rule(rule, rule_map, &target_name)?;
                Ok(TargetRecipe {
                    recipe: tmpl.recipe.clone(),
                    rule_template: Some(tmpl),
                    progress_label: None,
                })
            }
            Recipe::Command { .. } | Recipe::Script { .. } => {
                let progress_label = (!target.recipe.is_dependency_only())
                    .then(|| get_target_display_name(outputs))
                    .filter(|name| !name.is_empty());
                Ok(TargetRecipe {
                    recipe: target.recipe.clone(),
                    rule_template: None,
                    progress_label,
                })
            }
        }
    }

    /// Append the manifest's default targets to `defaults`.
    fn process_defaults(manifest: &NetsukeManifest, defaults: &mut Vec<Utf8PathBuf>) {
        defaults.extend(manifest.defaults.iter().map(Utf8PathBuf::from));
    }

    /// Detect dependency cycles and unresolved dependencies in the built graph.
    ///
    /// Unresolved dependencies are counted and treated as external files; a
    /// detected cycle fails the whole lowering.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError::CircularDependency`] when the target graph
    /// contains a dependency cycle.
    fn detect_cycles(&self) -> Result<(), IrGenError> {
        let CycleDetectionReport {
            cycle,
            missing_dependencies,
            truncated,
        } = cycle::analyse(self);

        if let Some(detected_cycle) = cycle {
            let message = localization::message(keys::IR_CIRCULAR_DEPENDENCY)
                .with_arg("cycle", format!("{detected_cycle:?}"));
            return Err(IrGenError::CircularDependency {
                cycle: detected_cycle,
                missing_dependencies,
                message,
            });
        }

        tracing::info!(
            retained = missing_dependencies.len(),
            truncated,
            "cycle detection complete; unresolved dependencies treated as external files",
        );
        Ok(())
    }
}

#[cfg(kani)]
mod verification;

impl From<crate::ast::DependencyOrder> for DependencyOrder {
    fn from(order: crate::ast::DependencyOrder) -> Self {
        match order {
            crate::ast::DependencyOrder::Parallel => Self::Parallel,
            crate::ast::DependencyOrder::Serial => Self::Serial,
        }
    }
}
