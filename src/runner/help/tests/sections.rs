//! Section-presence regressions for the streamed text help catalogue.
//!
//! The renderer omits an empty section and writes exactly one blank line
//! between "Actions:" and "Targets:" when both are present. These tests pin
//! the complete output for every combination, so a separator condition that
//! also fires for a single-section catalogue is rejected: actions-only must
//! not gain a trailing blank line, and targets-only must not gain a leading
//! one.

use super::bounds::manifest_with_targets;
use super::*;
use anyhow::ensure;
use rstest::rstest;

/// Build a manifest with the requested catalogue sections present.
fn manifest_with_sections(has_actions: bool, has_targets: bool) -> NetsukeManifest {
    let targets = has_targets
        .then(|| catalogue_target(vec!["build".to_owned()], None, false, false))
        .into_iter()
        .collect();
    let mut manifest = manifest_with_targets(targets);
    if has_actions {
        manifest
            .actions
            .push(catalogue_target(vec!["lint".to_owned()], None, true, false));
    }
    manifest
}

/// Render the catalogue under en-US and return its isolate-normalized bytes.
fn render_sections_catalogue(manifest: &NetsukeManifest) -> Result<String> {
    render_catalogue_with_locale("en-US", manifest, |parsed_manifest| {
        let prefs = theme_prefs(ThemePreference::Unicode);
        let rendered = render_text_string(&build_catalogue(parsed_manifest), prefs)?;
        Ok(normalize_fluent_isolates(&rendered))
    })
}

/// Every section-presence combination renders its exact, complete output.
#[rstest]
#[case::neither(false, false, "")]
#[case::actions_only(true, false, "Actions:\n  lint\n")]
#[case::targets_only(false, true, "Targets:\n  build\n")]
#[case::both(true, true, "Actions:\n  lint\n\nTargets:\n  build\n")]
fn text_catalogue_renders_exact_section_boundaries(
    #[case] has_actions: bool,
    #[case] has_targets: bool,
    #[case] expected: &str,
) -> Result<()> {
    let rendered = render_sections_catalogue(&manifest_with_sections(has_actions, has_targets))?;

    ensure!(
        rendered == expected,
        "actions={has_actions}, targets={has_targets}: catalogue should be {expected:?}, got {rendered:?}"
    );
    if expected.is_empty() {
        return Ok(());
    }
    ensure!(
        !rendered.starts_with('\n'),
        "catalogue output must not start with a blank separator: {rendered:?}"
    );
    ensure!(
        rendered.ends_with('\n') && !rendered.ends_with("\n\n"),
        "catalogue output must end with exactly one newline: {rendered:?}"
    );
    let expected_separators = usize::from(has_actions && has_targets);
    ensure!(
        rendered.matches("\n\n").count() == expected_separators,
        "catalogue should contain {expected_separators} blank separator(s), got {rendered:?}"
    );
    Ok(())
}
