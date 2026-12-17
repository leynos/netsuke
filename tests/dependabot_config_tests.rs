//! Validate Dependabot coverage for repository dependency manifests.

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use serde::Deserialize;
use std::{collections::BTreeSet, io::Write};
#[path = "dependabot_test_support/group_policy.rs"]
mod group_policy;
#[path = "dependabot_test_support/manifest_discovery.rs"]
mod manifest_discovery;
use group_policy::{DependabotGroup, LockstepGroup, assert_group_policy};
use indexmap::IndexMap;
/// Parsed Dependabot configuration root.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct DependabotConfig {
    version: u64,
    updates: Vec<DependabotUpdate>,
}
/// Parsed Dependabot update entry for one package ecosystem.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct DependabotUpdate {
    package_ecosystem: String,
    directory: Option<String>,
    directories: Option<Vec<String>>,
    open_pull_requests_limit: u64,
    labels: Vec<String>,
    schedule: DependabotSchedule,
    #[serde(default)]
    groups: IndexMap<String, DependabotGroup>,
}
/// Parsed Dependabot schedule block.
#[derive(Debug, Deserialize)]
struct DependabotSchedule {
    interval: String,
    day: Option<String>,
    time: Option<String>,
    timezone: Option<String>,
}
/// GitHub Actions groups that precede the catch-all. A bump of a
/// `leynos/shared-actions` pin moves one commit SHA to another and has no
/// semver level, so the typed catch-all never takes it; this group does.
const GITHUB_ACTIONS_LOCKSTEP_GROUPS: &[LockstepGroup<'static>] = &[LockstepGroup {
    name: "shared-actions",
    patterns: &["leynos/shared-actions*"],
}];
/// Cargo families whose members share breaking changes, so their majors move
/// as one pull request. Patterns mirror `.github/dependabot.yml` exactly.
const CARGO_LOCKSTEP_GROUPS: &[LockstepGroup<'static>] = &[
    LockstepGroup {
        name: "rustcrypto",
        patterns: &[
            "digest",
            "sha1",
            "sha2",
            "sha3",
            "md-5",
            "hmac",
            "hkdf",
            "pbkdf2",
            "block-buffer",
            "crypto-common",
            "hybrid-array",
        ],
    },
    LockstepGroup {
        name: "rstest-bdd",
        patterns: &["rstest-bdd*"],
    },
    LockstepGroup {
        name: "ortho-config-fluent",
        patterns: &["ortho_config", "fluent-bundle"],
    },
];
/// Return the repository root as a UTF-8 Camino path.
fn repo_root_path() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
/// Open the repository root as a capability-scoped UTF-8 directory.
fn repo_dir() -> Result<Dir> {
    let root = repo_root_path();
    Dir::open_ambient_dir(&root, ambient_authority())
        .with_context(|| format!("open repository root {root}"))
}
/// Load and parse the repository Dependabot configuration.
fn dependabot_config() -> Result<DependabotConfig> {
    let path = Utf8Path::new(".github").join("dependabot.yml");
    let contents = repo_dir()?
        .read_to_string(&path)
        .with_context(|| format!("read Dependabot config from {path}"))?;
    serde_yaml::from_str(&contents).context("parse Dependabot config")
}
/// Find the single update entry for a package ecosystem.
fn update_for<'a>(config: &'a DependabotConfig, ecosystem: &str) -> Result<&'a DependabotUpdate> {
    let matches = config
        .updates
        .iter()
        .filter(|update| update.package_ecosystem == ecosystem)
        .collect::<Vec<_>>();
    ensure!(
        matches.len() == 1,
        "expected exactly one {ecosystem} update block, found {}",
        matches.len()
    );
    matches
        .into_iter()
        .next()
        .with_context(|| format!("{ecosystem} update block should exist"))
}
/// Return a normalized set of configured directories for one update block.
fn update_directories(update: &DependabotUpdate) -> Result<BTreeSet<&str>> {
    match (&update.directory, &update.directories) {
        (Some(directory), None) => Ok(BTreeSet::from([directory.as_str()])),
        (None, Some(directories)) => Ok(directories.iter().map(String::as_str).collect()),
        (None, None) => Err(anyhow::anyhow!(
            "{} should define directory or directories",
            update.package_ecosystem
        )),
        (Some(_), Some(_)) => Err(anyhow::anyhow!(
            "{} should not define both directory and directories",
            update.package_ecosystem
        )),
    }
}
/// Assert the shared Dependabot policy fields for one update block.
fn assert_update_policy(
    update: &DependabotUpdate,
    interval: &str,
    labels: &[&str],
    open_pull_requests_limit: u64,
) {
    assert_eq!(
        update.schedule.interval, interval,
        "{} schedule interval should be {interval}",
        update.package_ecosystem
    );
    assert_eq!(
        update.open_pull_requests_limit, open_pull_requests_limit,
        "{} open pull request limit should be {open_pull_requests_limit}",
        update.package_ecosystem
    );
    assert_eq!(
        update.labels,
        labels
            .iter()
            .map(|label| String::from(*label))
            .collect::<Vec<_>>(),
        "{} labels should match repository policy",
        update.package_ecosystem
    );
}
/// Convert a relative repository path to the POSIX directory form Dependabot uses.
fn dependabot_dir_from_relative(relative: &Utf8Path) -> String {
    let components = relative
        .components()
        .filter_map(|component| {
            let component_text = component.as_str();
            (component_text != ".").then_some(component_text)
        })
        .collect::<Vec<_>>();
    if components.is_empty() {
        return String::from("/");
    }
    format!("/{}", components.join("/"))
}
/// Return whether a repository traversal should skip a directory name.
fn should_skip_dir(name: &str) -> bool {
    matches!(name, ".git" | "target")
}
/// Collect Dependabot directory names containing a file with the given name.
fn collect_dirs_containing_file(
    root: &Dir,
    current: &Utf8Path,
    file_name: &str,
    dirs: &mut BTreeSet<String>,
) -> Result<()> {
    let mut search = DirectorySearch {
        root,
        file_name,
        dirs,
    };
    for dir_entry in root
        .read_dir(current)
        .with_context(|| format!("read directory {current}"))?
    {
        handle_dir_entry(&mut search, current, dir_entry)?;
    }
    Ok(())
}
/// Shared traversal state for a manifest-discovery pass.
struct DirectorySearch<'a> {
    root: &'a Dir,
    file_name: &'a str,
    dirs: &'a mut BTreeSet<String>,
}
/// Handle one directory entry during manifest discovery.
fn handle_dir_entry(
    search: &mut DirectorySearch<'_>,
    current: &Utf8Path,
    dir_entry: std::io::Result<cap_std::fs_utf8::DirEntry>,
) -> Result<()> {
    let entry = dir_entry.with_context(|| format!("read entry under {current}"))?;
    let entry_name = entry
        .file_name()
        .with_context(|| format!("read entry name under {current}"))?;
    let file_type = entry
        .file_type()
        .with_context(|| format!("read file type for {current}/{entry_name}"))?;
    if file_type.is_dir() {
        if !should_skip_dir(&entry_name) {
            collect_dirs_containing_file(
                search.root,
                &current.join(&entry_name),
                search.file_name,
                search.dirs,
            )?;
        }
        return Ok(());
    }
    if file_type.is_file() && entry_name == search.file_name {
        search.dirs.insert(dependabot_dir_from_relative(current));
    }
    Ok(())
}
/// Result of enumerating tracked Cargo manifests via git.
enum TrackedManifests {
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
fn tracked_cargo_manifest_dirs(root: &Utf8Path) -> Result<TrackedManifests> {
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

/// Return whether the repository has at least one workflow YAML file.
fn workflow_files_exist(root: &Dir) -> Result<bool> {
    let workflows_dir = Utf8Path::new(".github").join("workflows");
    for dir_entry in root
        .read_dir(&workflows_dir)
        .with_context(|| format!("read directory {workflows_dir}"))?
    {
        let entry = dir_entry.with_context(|| format!("read entry under {workflows_dir}"))?;
        let file_type = entry
            .file_type()
            .with_context(|| format!("read file type under {workflows_dir}"))?;
        let entry_name = entry
            .file_name()
            .with_context(|| format!("read entry name under {workflows_dir}"))?;
        if file_type.is_file()
            && matches!(Utf8Path::new(&entry_name).extension(), Some("yml" | "yaml"))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Return local composite action directories that contain action manifests.
fn local_action_manifest_dirs(root: &Dir) -> Result<BTreeSet<String>> {
    let mut action_dirs = BTreeSet::new();
    let actions_dir = Utf8Path::new(".github").join("actions");
    collect_dirs_containing_file(root, &actions_dir, "action.yml", &mut action_dirs)?;
    collect_dirs_containing_file(root, &actions_dir, "action.yaml", &mut action_dirs)?;
    Ok(action_dirs)
}

/// Return whether a Dependabot directory pattern covers a concrete directory.
fn directory_pattern_matches(pattern: &str, directory: &str) -> bool {
    let Some(prefix) = pattern.strip_suffix("/*") else {
        return pattern == directory;
    };
    let Some(rest) = directory.strip_prefix(prefix) else {
        return false;
    };
    rest.strip_prefix('/')
        .is_some_and(|suffix| !suffix.is_empty() && !suffix.contains('/'))
}

/// Return whether any configured directory covers a concrete directory.
fn covered_by_any_directory(directory: &str, configured_directories: &BTreeSet<&str>) -> bool {
    configured_directories
        .iter()
        .any(|pattern| directory_pattern_matches(pattern, directory))
}

#[test]
fn dependabot_updates_have_expected_policy() -> Result<()> {
    let config = dependabot_config()?;
    ensure!(config.version == 2, "Dependabot config version should be 2");
    ensure!(
        config.updates.len() == 3,
        "Dependabot config should define GitHub Actions, Cargo, and rust-toolchain updates"
    );

    let github_actions_update = update_for(&config, "github-actions")?;
    assert_update_policy(
        github_actions_update,
        "daily",
        &["dependencies", "github-actions"],
        5,
    );
    assert_group_policy(
        "github-actions",
        &github_actions_update.groups,
        GITHUB_ACTIONS_LOCKSTEP_GROUPS,
    )?;
    let cargo_update = update_for(&config, "cargo")?;
    assert_update_policy(cargo_update, "daily", &["dependencies", "cargo"], 5);
    assert_group_policy("cargo", &cargo_update.groups, CARGO_LOCKSTEP_GROUPS)?;
    let rust_toolchain_update = update_for(&config, "rust-toolchain")?;
    // The estate moves nightly pins only to Thursday-dated nightlies. The
    // Thursday nightly is published by about 01:15 UTC, so a run before 02:00
    // UTC could pick up Wednesday's. Start times are spread across repositories,
    // so the exact time is not pinned.
    assert_update_policy(
        rust_toolchain_update,
        "weekly",
        &["dependencies", "rust-toolchain"],
        5,
    );
    let schedule = &rust_toolchain_update.schedule;
    ensure!(
        schedule.day.as_deref() == Some("thursday")
            && schedule.time.as_deref().is_some_and(|time| time >= "02:00")
            && schedule.timezone.as_deref() == Some("Etc/UTC"),
        "rust-toolchain updates should run on Thursday at 02:00 UTC or later"
    );
    assert_group_policy("rust-toolchain", &rust_toolchain_update.groups, &[])?;
    ensure!(
        rust_toolchain_update.directory.as_deref() == Some("/"),
        "rust-toolchain updates should target the repository root"
    );
    Ok(())
}

#[test]
fn cargo_update_directories_match_manifests() -> Result<()> {
    let config = dependabot_config()?;
    let cargo_update = update_for(&config, "cargo")?;
    let configured_directory_refs = update_directories(cargo_update)?;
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
    let configured_directories = configured_directory_refs
        .into_iter()
        .map(String::from)
        .collect::<BTreeSet<_>>();

    ensure!(
        configured_directories == expected_directories,
        "Cargo Dependabot directories should match checked-in Cargo manifest directories: configured={configured_directories:?}, expected={expected_directories:?}"
    );
    Ok(())
}

#[test]
fn github_actions_update_directories_cover_workflows_and_local_actions() -> Result<()> {
    let root = repo_dir()?;
    let config = dependabot_config()?;
    let github_actions_update = update_for(&config, "github-actions")?;
    let configured_directories = update_directories(github_actions_update)?;

    ensure!(
        configured_directories.contains("/"),
        "GitHub Actions Dependabot config should include / for workflow files"
    );
    ensure!(
        workflow_files_exist(&root)?,
        "repository should contain GitHub workflow files covered by /"
    );

    let action_manifest_dirs = local_action_manifest_dirs(&root)?;
    ensure!(
        !action_manifest_dirs.is_empty(),
        "repository should contain at least one local action manifest"
    );
    for action_dir in &action_manifest_dirs {
        ensure!(
            covered_by_any_directory(action_dir, &configured_directories),
            "local action manifest directory {action_dir} should be covered by Dependabot"
        );
    }

    for configured_dir in configured_directories
        .iter()
        .filter(|directory| directory.starts_with("/.github/actions"))
    {
        ensure!(
            action_manifest_dirs
                .iter()
                .any(|action_dir| directory_pattern_matches(configured_dir, action_dir)),
            "configured GitHub Actions directory {configured_dir} should match a local action manifest"
        );
    }
    Ok(())
}
