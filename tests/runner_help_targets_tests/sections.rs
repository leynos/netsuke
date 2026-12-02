//! Single-section catalogue scenarios for the `netsuke help targets` command.
//!
//! A manifest that declares only actions or only targets renders one section.
//! Two sections are separated by exactly one blank line, so a single section
//! must not gain that line at either edge. These end-to-end cases pin the
//! complete stdout, which the substring assertions in the catalogue suite
//! cannot distinguish from a separated rendering.

use super::*;

/// Write one manifest into a capability-scoped temporary workspace.
fn write_sections_manifest(workspace: &Dir, manifest: &str) -> Result<()> {
    workspace
        .write("Netsukefile", manifest)
        .context("write single-section help-targets manifest")
}

/// Run `help targets` against one manifest and require exact stdout.
fn assert_single_section_stdout(manifest: &str, expected: &str) -> Result<()> {
    let temp = tempfile::tempdir().context("create single-section help-targets workspace")?;
    let temp_path = Utf8Path::from_path(temp.path()).context("temporary path should be UTF-8")?;
    let workspace = Dir::open_ambient_dir(temp_path, ambient_authority())
        .context("open single-section help-targets fixture directory")?;
    write_sections_manifest(&workspace, manifest)?;
    let manifest_path = temp_path.join("Netsukefile");

    let output = super::bounds::help_targets_command(temp_path, &manifest_path)
        .output()
        .context("run help targets for a single-section catalogue")?;
    ensure!(
        output.status.success(),
        "help targets should succeed; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).context("stdout should be valid UTF-8")?;
    let normalized = normalize_fluent_isolates(&stdout);
    ensure!(
        normalized == expected,
        "catalogue stdout should be exactly {expected:?}, got {normalized:?}; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

/// A targets-only and an actions-only catalogue each render no separator.
#[rstest]
#[case::targets_only(
    "netsuke_version: \"1.0.0\"\ntargets:\n  - name: hello\n    command: \"echo hi\"\n",
    "Targets:\n  hello\n"
)]
#[case::actions_only(
    "netsuke_version: \"1.0.0\"\nactions:\n  - name: hello\n    command: \"echo hi\"\ntargets: []\n",
    "Actions:\n  hello\n"
)]
fn single_section_catalogue_has_no_extra_separator(
    #[case] manifest: &str,
    #[case] expected: &str,
) -> Result<()> {
    assert_single_section_stdout(manifest, expected)
}
