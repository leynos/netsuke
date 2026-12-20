//! Check that one Cargo update root covers every tracked manifest.

use super::{
    dependabot_config, dependabot_dir_from_relative, repo_dir, repo_root_path, update_for,
};
use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use serde::Deserialize;
use std::{collections::BTreeSet, io::Write};

#[derive(Deserialize)]
struct Manifest {
    workspace: Workspace,
}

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

#[test]
fn cargo_update_directories_match_manifests() -> Result<()> {
    let config = dependabot_config()?;
    let cargo_update = update_for(&config, "cargo")?;
    ensure!(
        cargo_update.directory.as_deref() == Some("/") && cargo_update.directories.is_none(),
        "grouped Cargo updates must visit the workspace root exactly once"
    );
    let repo_root = repo_root_path();
    let expected_directories = match tracked_cargo_manifest_dirs(&repo_root)? {
        TrackedManifests::Dirs(dirs) => dirs,
        TrackedManifests::NotAGitCheckout => {
            // cargo-mutants builds without `.git`; tracked-manifest hygiene is meaningless.
            writeln!(
                std::io::stderr().lock(),
                concat!(
                    "skipping: source tree is not a git checkout; ",
                    "operation=enumerate tracked Cargo manifests; repository={}"
                ),
                repo_root
            )?;
            return Ok(());
        }
    };
    let manifest: Manifest = toml::from_str(&repo_dir()?.read_to_string("Cargo.toml")?)?;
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
    Ok(())
}
