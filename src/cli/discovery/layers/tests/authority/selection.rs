//! Written cases for classifying an explicit selector root before it loads.
//!
//! Explicit selection must decide the selected root's authority before reading
//! the chain, exactly as automatic discovery does. These cases pin that a
//! selector which does not spell the project path but resolves to it is project
//! scope, one that resolves elsewhere is operator scope, and one that cannot be
//! resolved is untrusted so a later target change cannot promote it.

use super::super::super::{ProjectIdentity, ProjectKey, RootProvenance};
use crate::cli::discovery::paths::{FailingPathNormalizer, FsPathNormalizer};
use anyhow::{Context, Result, ensure};
use std::path::PathBuf;
use tempfile::{TempDir, tempdir};

/// A temporary project root holding a project configuration file.
struct SelectionFixture {
    /// Project root directory.
    root: TempDir,
}

impl SelectionFixture {
    /// Create a project root and write its project configuration file.
    fn new() -> Result<Self> {
        let root = tempdir().context("create project dir")?;
        test_support::fs::write(root.path().join(".netsuke.toml"), "jobs = 3\n")
            .context("write project config")?;
        Ok(Self { root })
    }

    /// Borrow the project root.
    fn path(&self) -> &std::path::Path {
        self.root.path()
    }

    /// Return the path the project configuration file occupies.
    fn file(&self) -> PathBuf {
        self.path().join(".netsuke.toml")
    }

    /// Classify the project configuration file into a comparison key.
    fn key(&self) -> ProjectKey {
        ProjectKey::classify(&FsPathNormalizer, &self.file())
    }

    /// Write a configuration file that is not the project configuration.
    fn write_other(&self) -> Result<PathBuf> {
        let other = self.path().join("other.toml");
        test_support::fs::write(&other, "jobs = 5\n").context("write the other config")?;
        Ok(other)
    }
}

#[test]
fn classify_root_decides_authority_before_load() -> Result<()> {
    let project = SelectionFixture::new()?;
    let key = project.key();
    let identity = ProjectIdentity::new(&FsPathNormalizer, Some(&key));
    let other = project.write_other()?;

    ensure!(
        identity.classify_root(&project.file()) == RootProvenance::Project,
        "a selector spelling the project path must be project scope"
    );
    ensure!(
        identity.classify_root(&other) == RootProvenance::Operator,
        "a selector that resolves to another file must be operator scope"
    );
    let failing = ProjectIdentity::new(&FailingPathNormalizer, Some(&key));
    ensure!(
        failing.classify_root(&other) == RootProvenance::Untrusted,
        "a selector that cannot be resolved must be untrusted"
    );
    Ok(())
}
