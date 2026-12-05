//! A10: the substitution installer through the real load pipeline.
//!
//! Expansion and rendering are separate boundaries: `when` conditions and
//! string `foreach` expressions take the expression path, rendered fields take
//! the template path, and the template fallback for `when` takes the template
//! path during expansion. One manifest exercises all four.

use anyhow::{Context as _, Result as AnyResult, ensure};
use rstest::rstest;

use super::support::{RecordingObserver, install_ok, observer, spy};
use super::{Probe, counting_probe, definition};
use crate::ast::{NetsukeManifest, Recipe};
use crate::manifest::budget::ManifestBudget;
use crate::manifest::{
    ManifestValue, expand::expand_foreach_with_budget, render::render_manifest_with_budget,
};

/// The manifest that exercises every dispatch route.
const PIPELINE_MANIFEST: &str = r#"
netsuke_version: "1.0.0"
macros:
  - signature: "compile_cmd(src, flags='')"
    body: "{% do probe('compile_cmd') %}{{ src }}:{{ flags }}"
  - signature: "truthy()"
    body: "{% do probe('truthy') %}true"
  - signature: "pick(src)"
    body: "{% do probe('pick') %}{{ src }}"
  - signature: "decorate(prefix)"
    body: "{% do probe('decorate') %}{{ prefix }}{{ caller() }}"
targets:
  - name: "rendered-{{ item }}"
    foreach: "[pick('a'), pick('b')]"
    command: "{{ compile_cmd(item) }}"
  - name: compiled-when
    when: "compile_cmd('x') == 'x:'"
    command: echo compiled
  - name: template-when
    when: "{{ truthy() }}"
    command: echo template
  - name: call-block
    command: "{% call decorate('Hi ') %}W{% endcall %}"
"#;

/// Return the rendered command of `target`.
fn command_of(target: &crate::ast::Target) -> AnyResult<&str> {
    match &target.recipe {
        Recipe::Command { command, .. } => command
            .as_single()
            .context("the probe command must render to one string"),
        other => anyhow::bail!("the probe target is not a command: {other:?}"),
    }
}

/// Expand, deserialize, and render the pipeline manifest.
fn render_pipeline(
    env: &minijinja::Environment<'static>,
    budget: &ManifestBudget,
) -> AnyResult<NetsukeManifest> {
    let mut doc: ManifestValue = serde_saphyr::from_str(PIPELINE_MANIFEST)?;
    expand_foreach_with_budget(&mut doc, env, budget, false)?;
    let manifest: NetsukeManifest = serde_json::from_value(doc)?;
    render_manifest_with_budget(manifest, env, budget)
}

/// Assert the expanded target names and their rendered commands.
fn assert_rendered_targets(rendered: &NetsukeManifest) -> AnyResult<()> {
    let names: Vec<String> = rendered
        .targets
        .iter()
        .flat_map(|target| target.name.to_string_vec())
        .collect();
    ensure!(
        names
            == [
                "rendered-a",
                "rendered-b",
                "compiled-when",
                "template-when",
                "call-block"
            ],
        "the pipeline should expand and render every target: {names:?}"
    );
    let commands: AnyResult<Vec<&str>> = rendered.targets.iter().map(command_of).collect();
    ensure!(
        commands? == ["a:", "b:", "echo compiled", "echo template", "Hi W"],
        "the rendered commands should use the spied macros"
    );
    Ok(())
}

/// Assert the probe and observation counts for every dispatch route.
fn assert_dispatch_counts(counting_probe: &Probe, observer: &RecordingObserver) -> AnyResult<()> {
    ensure!(
        counting_probe.count("compile_cmd") == 3,
        "compile_cmd should run for one condition and two foreach items: {:?}",
        counting_probe.calls()
    );
    ensure!(
        counting_probe.count("pick") == 2,
        "the string foreach expression should call pick twice: {:?}",
        counting_probe.calls()
    );
    ensure!(
        counting_probe.count("decorate") == 1,
        "decorate should run once for the rendered call block: {:?}",
        counting_probe.calls()
    );
    ensure!(
        observer.names()
            == [
                "pick",
                "pick",
                "compile_cmd",
                "truthy",
                "compile_cmd",
                "compile_cmd",
                "decorate"
            ],
        "the foreach expression, conditions, commands, then the call block: {:?}",
        observer.names()
    );
    Ok(())
}

/// The full expansion and render pipeline observes every route exactly once.
#[rstest]
fn expansion_and_rendering_dispatch_through_the_wrappers(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition(
            "compile_cmd(src, flags='')",
            "{% do probe('compile_cmd') %}{{ src }}:{{ flags }}",
        ),
        definition("truthy()", "{% do probe('truthy') %}true"),
        definition("pick(src)", "{% do probe('pick') %}{{ src }}"),
        definition(
            "decorate(prefix)",
            "{% do probe('decorate') %}{{ prefix }}{{ caller() }}",
        ),
    ];
    let installed = install_ok(
        &definitions,
        &[
            spy("compile_cmd"),
            spy("truthy"),
            spy("pick"),
            spy("decorate"),
        ],
        &observer,
        &counting_probe,
    )?;
    let budget = ManifestBudget::default();
    let rendered = render_pipeline(&installed.installed, &budget)?;

    assert_rendered_targets(&rendered)?;
    assert_dispatch_counts(&counting_probe, &observer)
}
