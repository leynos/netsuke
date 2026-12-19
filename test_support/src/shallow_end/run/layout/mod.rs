//! Stage the directories and executables one shallow-end run needs.
//!
//! A run needs a workspace, a private `HOME`, four XDG base directories, a
//! private `TMPDIR`, a log directory outside every observed tree, and a `PATH`
//! directory holding the recording shim and an allowlist of host utilities.
//! Staging them in one place keeps the run's environment construction reading a
//! layout rather than recomputing paths, and keeps the harness's policy about
//! *where* things live in a single module.

use crate::fs as test_fs;
use crate::ninja::ninja_integration_workspace;
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use mockable::{DefaultEnv, Env};

/// The name of a corpus fixture staged under `tests/data/shallow_end/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FixtureName(String);

impl FixtureName {
    /// Wrap a fixture directory name.
    pub(super) fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// Return the name as it appears under the corpus directory.
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The name of a host utility exposed on the run's `PATH` allowlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct UtilityName(String);

impl UtilityName {
    /// Wrap a host utility name.
    pub(super) fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// Return the utility's executable name.
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The four XDG base directories a run isolates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XdgDirectory {
    /// `XDG_CONFIG_HOME`.
    pub config: Utf8PathBuf,
    /// `XDG_CACHE_HOME`.
    pub cache: Utf8PathBuf,
    /// `XDG_DATA_HOME`.
    pub data: Utf8PathBuf,
    /// `XDG_STATE_HOME`.
    pub state: Utf8PathBuf,
}

/// The directories a shallow-end run is staged into.
#[derive(Debug, Clone)]
pub struct Layout {
    /// The directory the run builds in.
    pub workspace: Utf8PathBuf,
    /// The private `HOME`.
    pub home: Utf8PathBuf,
    /// The four XDG base directories.
    pub xdg: XdgDirectory,
    /// The private `TMPDIR`.
    pub tmp: Utf8PathBuf,
    /// The directory the shim and trace logs write into.
    pub log: Utf8PathBuf,
    /// The `PATH` directory holding the shim and utility allowlist.
    pub bin: Utf8PathBuf,
}

impl Layout {
    /// Stage every directory under `root` and copy in the fixture's manifest.
    ///
    /// # Errors
    ///
    /// Returns an error when a directory cannot be created, the fixture manifest
    /// cannot be copied, or an allowlisted utility cannot be linked.
    pub(super) fn stage(
        root: &tempfile::TempDir,
        fixture: &FixtureName,
        utilities: &[UtilityName],
    ) -> Result<Self> {
        let root_path = Utf8PathBuf::from_path_buf(root.path().to_path_buf())
            .map_err(|path| anyhow::anyhow!("shallow-end root {} is not UTF-8", path.display()))?;
        let layout = Self {
            workspace: root_path.join("workspace"),
            home: root_path.join("home"),
            xdg: XdgDirectory {
                config: root_path.join("xdg/config"),
                cache: root_path.join("xdg/cache"),
                data: root_path.join("xdg/data"),
                state: root_path.join("xdg/state"),
            },
            tmp: root_path.join("tmp"),
            log: root_path.join("log"),
            bin: root_path.join("bin"),
        };
        layout.create_directories()?;
        copy_fixture_manifest(fixture, &layout.workspace)?;
        install_utilities(&layout.bin, utilities)?;
        Ok(layout)
    }

    /// Replace every path with its canonical form.
    ///
    /// A child process reports its working directory physically, resolving
    /// symbolic links such as macOS's `/var` alias, so the harness compares
    /// against canonical paths rather than the temporary root's lexical ones.
    ///
    /// # Errors
    ///
    /// Returns an error when any staged directory cannot be canonicalized.
    pub fn canonicalize(&mut self) -> Result<()> {
        self.workspace = canonicalize_dir(&self.workspace)?;
        self.home = canonicalize_dir(&self.home)?;
        self.xdg.config = canonicalize_dir(&self.xdg.config)?;
        self.xdg.cache = canonicalize_dir(&self.xdg.cache)?;
        self.xdg.data = canonicalize_dir(&self.xdg.data)?;
        self.xdg.state = canonicalize_dir(&self.xdg.state)?;
        self.tmp = canonicalize_dir(&self.tmp)?;
        self.log = canonicalize_dir(&self.log)?;
        self.bin = canonicalize_dir(&self.bin)?;
        Ok(())
    }

    /// Create every directory the layout names.
    fn create_directories(&self) -> Result<()> {
        let directories = [
            &self.workspace,
            &self.home,
            &self.xdg.config,
            &self.xdg.cache,
            &self.xdg.data,
            &self.xdg.state,
            &self.tmp,
            &self.log,
            &self.bin,
        ];
        for directory in directories {
            test_fs::create_dir_all(directory.as_std_path())
                .with_context(|| format!("create shallow-end directory {directory}"))?;
        }
        Ok(())
    }
}

/// Resolve one staged directory to its canonical path.
fn canonicalize_dir(path: &Utf8Path) -> Result<Utf8PathBuf> {
    test_fs::canonicalize(path).with_context(|| format!("canonicalize staged directory {path}"))
}

/// Copy the fixture's `Netsukefile` into `workspace`.
fn copy_fixture_manifest(fixture: &FixtureName, workspace: &Utf8Path) -> Result<()> {
    let source = fixture_directory(fixture)?.join("Netsukefile");
    let destination = workspace.join("Netsukefile");
    test_fs::copy(&source, &destination)
        .with_context(|| format!("copy {source} to {destination}"))?;
    Ok(())
}

/// Return the corpus directory for `fixture`, resolved from the test crate.
///
/// The corpus is committed under the workspace's `tests/data/shallow_end/`, and
/// `CARGO_MANIFEST_DIR` for `test_support` is the crate directory, so its parent
/// is the workspace root from which the corpus resolves.
fn fixture_directory(fixture: &FixtureName) -> Result<Utf8PathBuf> {
    let crate_root = Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = crate_root
        .parent()
        .context("the test_support crate should have a parent workspace root")?;
    let directory = workspace_root
        .join("tests/data/shallow_end")
        .join(fixture.as_str());
    ensure!(
        test_fs::exists(&directory),
        "shallow-end fixture {} should exist at {directory}",
        fixture.as_str()
    );
    Ok(directory)
}

/// Populate `bin` with symlinks to the allowlisted host utilities.
#[cfg(unix)]
fn install_utilities(bin: &Utf8Path, utilities: &[UtilityName]) -> Result<()> {
    for utility in utilities {
        let host = locate_host_utility(utility.as_str())?;
        let link = bin.join(utility.as_str());
        test_fs::symlink(&host, &link)
            .with_context(|| format!("link {} into the PATH allowlist", utility.as_str()))?;
    }
    Ok(())
}

/// Refuse a utility allowlist where no symbolic-link alias can be created.
#[cfg(not(unix))]
fn install_utilities(_bin: &Utf8Path, utilities: &[UtilityName]) -> Result<()> {
    ensure!(
        utilities.is_empty(),
        "the utility allowlist needs symbolic links, which are unavailable here"
    );
    Ok(())
}

/// Locate a host utility on the test process's `PATH`.
///
/// The test process's own environment is read through `mockable::Env`, the
/// crate's one permitted ambient read; the child's environment is built after
/// `env_clear` from values the harness supplies, never inherited.
///
/// # Errors
///
/// Returns an error when no `PATH` entry holds an executable with that name.
pub fn locate_host_utility(utility: &str) -> Result<Utf8PathBuf> {
    for directory in ambient_path_entries() {
        let candidate = directory.join(utility);
        if candidate_is_executable(&candidate) {
            return Ok(candidate);
        }
    }
    anyhow::bail!("host utility {utility} should be on the test process PATH")
}

/// Return whether `candidate` is an executable file on this platform.
#[cfg(unix)]
fn candidate_is_executable(candidate: &Utf8Path) -> bool {
    test_fs::is_executable_file(candidate)
}

/// Return whether `candidate` names a file where executability is not a bit.
///
/// Non-Unix hosts have no execute permission bit; the shallow-end suites are
/// Unix-only, and this keeps the lookup compiling for the crate's unit builds.
#[cfg(not(unix))]
fn candidate_is_executable(candidate: &Utf8Path) -> bool {
    test_fs::try_is_file(candidate.as_std_path()).unwrap_or(false)
}

/// Return the test process's `PATH` entries.
fn ambient_path_entries() -> Vec<Utf8PathBuf> {
    DefaultEnv.os_string("PATH").map_or_else(Vec::new, |value| {
        std::env::split_paths(&value)
            .filter_map(|entry| Utf8PathBuf::from_path_buf(entry).ok())
            .collect()
    })
}

/// Locate the real Ninja binary, honouring `NETSUKE_REQUIRE_NINJA`.
///
/// # Errors
///
/// Returns an error when Ninja is unavailable and not required, or panics when
/// it is required and unavailable (the shared probe owns that contract).
pub fn real_ninja() -> Result<Utf8PathBuf> {
    ninja_integration_workspace()
        .map(drop)
        .context("real Ninja should be available for a shallow-end run")?;
    locate_host_utility("ninja")
}

/// Locate the built `netsuke` binary.
///
/// # Errors
///
/// Returns an error when the binary cannot be found.
pub fn located_netsuke() -> Result<Utf8PathBuf> {
    crate::netsuke::netsuke_binary()
}

#[cfg(test)]
mod tests;
