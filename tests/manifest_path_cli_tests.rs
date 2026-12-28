//! Verify manifest path presentation after automatic project discovery.
#![cfg(unix)]

use anyhow::{Result, ensure};
use test_support::fs;

#[test]
fn manifest_metadata_error_escapes_project_path() -> Result<()> {
    let workspace = tempfile::tempdir()?;
    fs::write(workspace.path().join("line\nbreak"), "")?;
    fs::write(
        workspace.path().join(".netsuke.toml"),
        r#"file = "line\nbreak/file""#,
    )?;
    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(workspace.path())
        .env_clear()
        .args(["--verbose", "--color", "never", "build"])
        .output()?;
    let stderr = String::from_utf8(output.stderr)?;
    ensure!(!output.status.success(), "the parent is a regular file");
    ensure!(
        stderr.contains("inspect manifest metadata"),
        "unexpected failure: {stderr:?}"
    );
    ensure!(
        !stderr.contains("line\nbreak"),
        "raw path reached stderr: {stderr:?}"
    );
    ensure!(
        stderr.contains(r"line\nbreak/file"),
        "missing escaped path: {stderr:?}"
    );
    Ok(())
}
