//! Verify that one Dependabot root update covers every workspace manifest.
//!
//! Dependabot updates Cargo from `/` only, so it reaches the root manifest and
//! the manifests of its workspace members. A tracked `Cargo.toml` outside that
//! set would silently stop receiving updates.
//!
//! The check lists tracked manifests with `git ls-files` and compares their
//! directories with `/` plus each literal `workspace.members` entry. Duplicate
//! members and any `workspace.exclude` entry are refused. Member globs are not
//! expanded, so they fail the comparison. A source tree without Git metadata
//! is reported as such, because it has no tracked files to compare.
//!
//! This module is part of the `dependabot_config_tests` binary, which holds the
//! rest of the Dependabot policy. `manifest_discovery` tests the manifest
//! listing on its own and supplies the temporary-repository helpers used by the
//! comparison tests here.

use super::{
    dependabot_config, dependabot_dir_from_relative,
    manifest_discovery::{run_git, temp_root, write_fixture},
    repo_root_path, update_for,
};
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use serde::Deserialize;
use std::{collections::BTreeSet, io::Write};
use tempfile::TempDir;

/// The part of the root manifest that the comparison reads.
#[derive(Deserialize)]
struct Manifest {
    workspace: Workspace,
}

/// Membership lists from the root manifest's `[workspace]` table.
#[derive(Deserialize)]
struct Workspace {
    members: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
}

/// Result of enumerating tracked Cargo manifests via git.
pub(super) enum TrackedManifests {
    /// Dependabot directory names for every tracked `Cargo.toml`.
    Dirs(BTreeSet<String>),
    /// The source tree is not a git checkout, so tracked files cannot be enumerated.
    NotAGitCheckout,
}

/// Outcome of comparing workspace membership with tracked manifests.
#[derive(Debug, PartialEq, Eq)]
enum Coverage {
    /// The root and its members are exactly the tracked manifests.
    Complete,
    /// The source tree is not a git checkout, so nothing was compared.
    NotAGitCheckout,
}

/// Return tracked Cargo manifest directories that Dependabot can update.
///
/// Use `git ls-files` rather than a file-system walk so untracked content cannot
/// perturb the comparison. Exact pathspecs cover root and nested manifests
/// without matching files whose basenames merely end in `Cargo.toml`.
pub(super) fn tracked_cargo_manifest_dirs(root: &Utf8Path) -> Result<TrackedManifests> {
    let work_tree_probe = std::process::Command::new("git")
        .args(["-C", root.as_str(), "rev-parse", "--is-inside-work-tree"])
        .output()
        .context("probe whether the source tree is a Git work tree")?;
    if !work_tree_probe.status.success() {
        if work_tree_probe.status.code() == Some(128) {
            // cargo-mutants copies omit `.git`, for which Git returns 128.
            return Ok(TrackedManifests::NotAGitCheckout);
        }
        anyhow::bail!(
            "git rev-parse --is-inside-work-tree failed ({})",
            work_tree_probe.status
        );
    }
    match String::from_utf8(work_tree_probe.stdout)
        .context("decode git work-tree probe output")?
        .trim()
    {
        "true" => {}
        "false" => return Ok(TrackedManifests::NotAGitCheckout),
        output => anyhow::bail!("unexpected git work-tree probe output: {output:?}"),
    }

    let output = std::process::Command::new("git")
        .args([
            "-C",
            root.as_str(),
            "ls-files",
            "-z",
            "--",
            "Cargo.toml",
            "**/Cargo.toml",
        ])
        .output()
        .context("run git ls-files to enumerate tracked Cargo manifests")?;
    if !output.status.success() {
        anyhow::bail!("git ls-files failed ({})", output.status);
    }
    let stdout = String::from_utf8(output.stdout).context("decode git ls-files output")?;
    let manifest_dirs = stdout
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(|path| {
            let parent = Utf8Path::new(path)
                .parent()
                .with_context(|| format!("tracked manifest {path} should have a parent"))?;
            Ok(dependabot_dir_from_relative(parent))
        })
        .collect::<Result<BTreeSet<String>>>()?;
    ensure!(
        !manifest_dirs.is_empty(),
        "git ls-files should report at least the workspace root Cargo.toml"
    );
    Ok(TrackedManifests::Dirs(manifest_dirs))
}

/// Compare the workspace under `root` with its tracked Cargo manifests.
///
/// # Errors
///
/// Fails if the root manifest cannot be read, excludes a path or repeats a
/// member, or if its coverage differs from the tracked manifests.
fn verify_workspace_coverage(root: &Utf8Path) -> Result<Coverage> {
    let TrackedManifests::Dirs(expected_directories) = tracked_cargo_manifest_dirs(root)? else {
        return Ok(Coverage::NotAGitCheckout);
    };
    let contents = Dir::open_ambient_dir(root, ambient_authority())
        .with_context(|| format!("open workspace root {root}"))?
        .read_to_string("Cargo.toml")
        .with_context(|| format!("read workspace manifest under {root}"))?;
    let manifest: Manifest = toml::from_str(&contents).context("parse workspace manifest")?;
    ensure!(
        manifest.workspace.exclude.is_empty(),
        "review excluded manifests separately"
    );
    let mut covered = BTreeSet::from([String::from("/")]);
    for member in manifest.workspace.members {
        let directory = dependabot_dir_from_relative(Utf8Path::new(&member));
        ensure!(
            covered.insert(directory),
            "duplicate Cargo workspace member {member}"
        );
    }
    ensure!(
        covered == expected_directories,
        "workspace coverage {covered:?} must match tracked Cargo manifests {expected_directories:?}"
    );
    Ok(Coverage::Complete)
}

#[test]
fn cargo_update_directories_match_manifests() -> Result<()> {
    let config = dependabot_config()?;
    let cargo_update = update_for(&config, "cargo")?;
    ensure!(
        cargo_update.directory.as_deref() == Some("/") && cargo_update.directories.is_none(),
        "grouped Cargo updates must visit the workspace root exactly once"
    );
    let repo_root = repo_root_path();
    if verify_workspace_coverage(&repo_root)? == Coverage::NotAGitCheckout {
        // cargo-mutants builds without `.git`; tracked-manifest hygiene is meaningless.
        writeln!(
            std::io::stderr().lock(),
            concat!(
                "skipping: source tree is not a git checkout; ",
                "operation=enumerate tracked Cargo manifests; repository={}"
            ),
            repo_root
        )?;
    }
    Ok(())
}

/// Build a git repository that tracks a root manifest with the given
/// `[workspace]` body and one package manifest in each of `tracked`.
fn workspace_repository(
    fixture: Result<(TempDir, Utf8PathBuf, Dir)>,
    workspace: &str,
    tracked: &[&str],
) -> Result<(TempDir, Utf8PathBuf, Dir)> {
    let (directory, root, root_dir) = fixture?;
    run_git(&root, &["init"])?;
    root_dir
        .write("Cargo.toml", format!("[workspace]\n{workspace}\n"))
        .context("write fixture workspace manifest")?;
    run_git(&root, &["add", "Cargo.toml"])?;
    for member in tracked {
        let manifest = Utf8Path::new(member).join("Cargo.toml");
        write_fixture(&root_dir, &manifest)?;
        run_git(&root, &["add", manifest.as_str()])?;
    }
    Ok((directory, root, root_dir))
}

/// A workspace whose members, including a nested one, are exactly the tracked
/// packages is completely covered.
#[rstest]
fn accepts_members_matching_tracked_manifests(
    temp_root: Result<(TempDir, Utf8PathBuf, Dir)>,
) -> Result<()> {
    let (_directory, root, _root_dir) = workspace_repository(
        temp_root,
        r#"members = ["alpha", "nested/beta"]"#,
        &["alpha", "nested/beta"],
    )?;

    let coverage = verify_workspace_coverage(&root)?;
    ensure!(
        coverage == Coverage::Complete,
        "matching workspace should be completely covered, got {coverage:?}"
    );
    Ok(())
}

/// Each way the root update could miss or misstate a manifest is refused, for
/// its own reason. `alpha` always has a package manifest on disk and in git.
#[rstest]
#[case::duplicate_member(
    r#"members = ["alpha", "alpha"]"#,
    &["alpha"],
    "duplicate Cargo workspace member alpha"
)]
#[case::unlisted_manifest(
    r#"members = ["alpha"]"#,
    &["alpha", "independent"],
    "must match tracked Cargo manifests"
)]
#[case::member_without_manifest(
    r#"members = ["alpha", "ghost"]"#,
    &["alpha"],
    "must match tracked Cargo manifests"
)]
#[case::excluded_path(
    "members = [\"alpha\"]\nexclude = [\"independent\"]",
    &["alpha"],
    "review excluded manifests separately"
)]
fn refuses_incomplete_workspace_coverage(
    temp_root: Result<(TempDir, Utf8PathBuf, Dir)>,
    #[case] workspace: &str,
    #[case] tracked: &[&str],
    #[case] reason: &str,
) -> Result<()> {
    let (_directory, root, _root_dir) = workspace_repository(temp_root, workspace, tracked)?;

    let outcome = verify_workspace_coverage(&root);
    ensure!(
        matches!(&outcome, Err(error) if error.to_string().contains(reason)),
        "expected refusal containing {reason:?}, got {outcome:?}"
    );
    Ok(())
}
