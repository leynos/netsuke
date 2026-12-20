//! CLI coverage that Ninja runs in the workspace the reservation judged.
//!
//! Both command paths resolve a `Workspace` once, judge the reserved-state
//! refusal against it, publish through its handle, and then start Ninja. The
//! child process must start in that same canonical directory rather than in a
//! second reading of the `-C` spelling: a link retargeted between the refusal
//! and the spawn would otherwise move Ninja to a tree no judgment saw. A fake
//! Ninja records its own working directory, which proves the binding at the
//! process boundary both for `build` and for the `clean` tool path.

#![cfg(unix)]

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::fs::PermissionsExt;
use cap_std::{ambient_authority, fs_utf8::Dir};
use tempfile::TempDir;

/// Manifest with a serial aggregate, so publication materializes a sidecar.
///
/// The sidecar proves the command published into the verified workspace; the
/// fake Ninja then records the directory it was started in.
const MANIFEST: &str = concat!(
    "netsuke_version: '1.0.0'\n",
    "targets:\n",
    "  - name: first\n",
    "    command: touch first\n",
    "  - name: second\n",
    "    command: touch second\n",
    "  - name: all\n",
    "    command: touch all\n",
    "    dependency_order: serial\n",
    "    deps: [first, second]\n",
    "defaults: [all]\n",
);

/// Fake Ninja that records its working directory and fails on demand.
///
/// The build path runs the program as `ninja -f <build>`, and the clean path
/// appends `-t clean`. Recording the final argument's presence keeps the two
/// distinguishable while one script serves both cases.
const FAKE_NINJA: &str = concat!(
    "#!/bin/sh\n",
    "set -eu\n",
    "pwd -P > \"$NETSUKE_BINDING_LOG\"\n",
    "for arg in \"$@\"; do\n",
    "  if [ \"$arg\" = clean ]; then printf 'tool\\n' >> \"$NETSUKE_BINDING_LOG\"; fi\n",
    "done\n",
    "exit 0\n",
);

/// One CLI workspace: a real directory, a relative symlink alias, and the
/// fake Ninja program that records where it runs.
struct Fixture {
    /// Owns every path for the test's lifetime.
    _directory: TempDir,
    /// Root holding the workspace and the alias.
    root: Utf8PathBuf,
    /// Capability handle at [`Self::root`], used to read the stub's report.
    dir: Dir,
}

/// Resolve the real path of a symlink'd directory the way a canonicalizer does.
fn resolved(path: &Utf8Path) -> Result<Utf8PathBuf> {
    path.canonicalize_utf8()
        .with_context(|| format!("canonicalize {path}"))
}

/// Create the workspace, its relative alias, and the recording Ninja.
fn fixture() -> Result<Fixture> {
    let directory = tempfile::tempdir().context("create the binding workspace")?;
    let root_path = Utf8Path::from_path(directory.path())
        .context("the temporary workspace path must be UTF-8")?;
    let root = resolved(root_path)?;
    let real = root.join("real");
    let holder = Dir::open_ambient_dir(&root, ambient_authority()).context("open the root")?;
    holder.create_dir("real").context("create the workspace")?;
    Dir::open_ambient_dir(&real, ambient_authority())
        .context("open the workspace")?
        .write("Netsukefile", MANIFEST)
        .context("write the manifest")?;
    holder
        .symlink("real", "alias")
        .context("link the alias to the workspace")?;
    holder
        .write("fake-ninja", FAKE_NINJA)
        .context("write the fake Ninja script")?;
    let mut permissions = holder
        .metadata("fake-ninja")
        .context("read the script metadata")?
        .permissions();
    permissions.set_mode(0o755);
    holder
        .set_permissions("fake-ninja", permissions)
        .context("make the fake Ninja executable")?;
    Ok(Fixture {
        _directory: directory,
        root: root.clone(),
        dir: holder,
    })
}

/// Run `netsuke -C alias <arguments>` with the recording Ninja.
fn invoke(fixture: &Fixture, arguments: &[&str]) -> Result<std::process::Output> {
    let log = fixture.root.join("binding.log");
    // Clear the developer's environment so a stray `NETSUKE_*` setting cannot
    // redirect manifest discovery away from the fixture.
    assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(fixture.root.as_std_path())
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", fixture.root.as_str())
        .env("NETSUKE_NINJA", fixture.root.join("fake-ninja"))
        .env("NETSUKE_BINDING_LOG", &log)
        .arg("-C")
        .arg("alias")
        .args(arguments)
        .output()
        .context("run netsuke with the recording Ninja")
}

/// Collect the recording after a command that should start Ninja.
fn run(fixture: &Fixture, arguments: &[&str]) -> Result<(std::process::Output, Vec<String>)> {
    let output = invoke(fixture, arguments)?;
    let recorded = fixture
        .dir
        .read_to_string("binding.log")
        .context("read the binding log")?
        .lines()
        .map(str::to_owned)
        .collect();
    Ok((output, recorded))
}

/// Require publication to have materialized sidecars in `workspace`.
fn ensure_published(workspace: &Utf8Path) -> Result<()> {
    let dyndep = workspace.join(".netsuke/dyndep");
    let handle = Dir::open_ambient_dir(&dyndep, ambient_authority())
        .with_context(|| format!("publication must create {dyndep}"))?;
    let sidecars = handle
        .entries()
        .context("enumerate the published sidecars")?
        .count();
    ensure!(
        sidecars > 0,
        "publication must write a sidecar beneath {dyndep}",
    );
    Ok(())
}

/// `build` must start Ninja in the workspace the refusal judged.
#[test]
fn build_runs_ninja_in_the_verified_workspace() -> Result<()> {
    let fixture = fixture()?;
    let expected = resolved(&fixture.root.join("real"))?;
    let (output, recorded) = run(&fixture, &["build"])?;

    ensure!(
        output.status.success(),
        "the build must succeed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    ensure_published(&expected)?;
    ensure!(
        recorded == [expected.as_str()],
        "Ninja must run in the canonical workspace {expected}, recorded {recorded:?}",
    );
    Ok(())
}

/// `clean` must start Ninja in the workspace the refusal judged.
#[test]
fn clean_runs_ninja_in_the_verified_workspace() -> Result<()> {
    let fixture = fixture()?;
    let expected = resolved(&fixture.root.join("real"))?;
    let (output, recorded) = run(&fixture, &["clean"])?;

    ensure!(
        output.status.success(),
        "the clean must succeed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    ensure_published(&expected)?;
    ensure!(
        recorded == [expected.as_str(), "tool"],
        "the clean tool must run in the canonical workspace {expected}, recorded {recorded:?}",
    );
    Ok(())
}

#[rstest::rstest]
#[case(&["build"])]
#[case(&["--verbose", "build"])]
#[case(&["--json", "build"])]
fn retention_failure_keeps_the_entry_on_one_line(#[case] args: &[&str]) -> Result<()> {
    let fixture = fixture()?;
    let path = "real/.netsuke/dyndep/line\nname.tmp";
    fixture.dir.create_dir_all(path)?;
    let output = invoke(&fixture, args)?;
    let stderr = String::from_utf8(output.stderr)?;
    ensure!(!output.status.success(), "directory removal should fail");
    ensure!(
        fixture.dir.metadata(path)?.is_dir(),
        "the original directory must remain"
    );
    ensure!(!fixture.dir.exists("binding.log"), "Ninja must not start");
    let message = if args.contains(&"--json") {
        let report: serde_json::Value = serde_json::from_str(&stderr)?;
        let diagnostic = report
            .pointer("/diagnostics/0")
            .context("expected runner diagnostic")?;
        let causes = diagnostic
            .get("causes")
            .and_then(serde_json::Value::as_array);
        diagnostic
            .get("message")
            .into_iter()
            .chain(causes.into_iter().flatten())
            .filter_map(serde_json::Value::as_str)
            .find(|text| text.contains("name.tmp"))
            .with_context(|| format!("missing retention error in {report}"))?
            .to_owned()
    } else {
        stderr
    };
    ensure!(
        message.contains(r"line\nname.tmp") && !message.contains("line\nname.tmp"),
        "unexpected diagnostic {message:?}"
    );
    Ok(())
}
