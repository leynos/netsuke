//! Execute the documented ADR serial sweep against offline Git fixtures.
//!
//! The documentation style guide publishes one POSIX `sh` example that decides
//! whether two branches hold the same ADR serial. Running that exact fence
//! keeps the documented path shape, ref selection, ordering, and output format
//! tied to a test rather than to a sweep someone remembers to copy.

use super::adr_serial_sweep_output::{
    ALPHA, ALPHA_FILE, AdrFile, BETA, BETA_FILE, FOUNDATION, FOUNDATION_FILE, GroupedRow, LATER,
    LATER_FILE, ONE_FILE, SHARED, SHARED_FILE, SerialPath, SweepOutput, TWO_FILE,
};
use super::*;
use std::process::{Command, Output, Stdio};
use tempfile::{TempDir, tempdir};

/// The stable identifier of the sweep fence in the documentation style guide.
const SWEEP_ID: &str = "adr-serial-sweep";

/// Build a child command with only the environment a fixture needs.
///
/// The child starts from an empty environment, so host Git configuration,
/// template hooks, object-store overrides, and shell shims cannot reach it.
/// Only the fixed `PATH`, the fixture `HOME`, and the locale and identity
/// values below are set.
pub(super) fn isolated_command(program: &str, repository: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(repository)
        .env_clear()
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .env("HOME", repository)
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env("GIT_TERMINAL_PROMPT", "0");
    command
}

/// Run `git` in `repository` with a fixed identity and no host configuration.
pub(super) fn git(repository: &Path, arguments: &[&str]) -> Result<()> {
    let output = isolated_command("git", repository)
        .args(arguments)
        .output()
        .with_context(|| format!("run git {arguments:?}"))?;
    ensure!(
        output.status.success(),
        "git {arguments:?} should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

/// Create a repository whose initial branch is deterministically `main`.
pub(super) fn initialise(repository: &Path) -> Result<()> {
    git(repository, &["init", "--quiet"])?;
    git(repository, &["symbolic-ref", "HEAD", "refs/heads/main"])?;
    test_fs::create_dir_all(repository.join("docs/adrs")).context("create docs/adrs")
}

/// Write an ADR-shaped file under `docs/adrs/`.
fn write_adr(repository: &Path, adr: AdrFile<'_>) -> Result<()> {
    let contents = format!(
        "# Architectural decision record (ADR) nnnn: {}\n\n## Status\n\nProposed.\n",
        adr.title
    );
    test_fs::write(repository.join("docs/adrs").join(adr.filename), contents)
        .with_context(|| format!("write {}", adr.filename))
}

/// Commit every worktree change.
fn commit(repository: &Path, message: &str) -> Result<()> {
    git(repository, &["add", "-A"])?;
    git(repository, &["commit", "--quiet", "--message", message])?;
    Ok(())
}

/// Point `reference` at the current `HEAD`.
fn point_at_head(repository: &Path, reference: &str) -> Result<()> {
    git(repository, &["update-ref", reference, "HEAD"])?;
    Ok(())
}

/// Build a fixture where serial 0084 is held by two distinct paths.
///
/// `refs/remotes/origin/HEAD` is symbolic, the decoy has the retired
/// `docs/adr-083-old.md` shape, and the two 0084 paths live on different
/// remotes so a sweep of `origin` alone would miss one.
fn colliding_fixture() -> Result<TempDir> {
    let workspace = tempdir().context("create colliding sweep fixture")?;
    let root = workspace.path();
    initialise(root)?;
    write_adr(root, FOUNDATION_FILE)?;
    write_adr(root, SHARED_FILE)?;
    test_fs::write(root.join("docs/adr-083-old.md"), "# Old path shape\n")
        .context("write the old-path decoy")?;
    commit(root, "seed")?;
    point_at_head(root, "refs/remotes/origin/main")?;

    git(root, &["switch", "--quiet", "-c", "branch-a", "main"])?;
    write_adr(root, ALPHA_FILE)?;
    commit(root, "alpha")?;
    point_at_head(root, "refs/remotes/origin/branch-a")?;

    git(root, &["switch", "--quiet", "main"])?;
    git(root, &["switch", "--quiet", "-c", "branch-b", "main"])?;
    write_adr(root, BETA_FILE)?;
    commit(root, "beta")?;
    point_at_head(root, "refs/remotes/adr-reservation/branch-b")?;
    git(root, &["switch", "--quiet", "main"])?;
    git(root, &["branch", "--quiet", "-D", "branch-b"])?;

    git(root, &["switch", "--quiet", "-c", "release-0100", "main"])?;
    write_adr(root, LATER_FILE)?;
    commit(root, "later")?;
    git(root, &["switch", "--quiet", "main"])?;
    git(
        root,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    )?;
    Ok(workspace)
}

/// Build a fixture whose serials are unique across every ref.
fn unique_fixture() -> Result<TempDir> {
    let workspace = tempdir().context("create unique sweep fixture")?;
    let root = workspace.path();
    initialise(root)?;
    write_adr(root, ONE_FILE)?;
    write_adr(root, TWO_FILE)?;
    commit(root, "seed")?;
    point_at_head(root, "refs/remotes/origin/main")?;
    Ok(workspace)
}

/// Build a fixture whose repository contains no ADR files.
fn empty_fixture() -> Result<TempDir> {
    let workspace = tempdir().context("create empty sweep fixture")?;
    let root = workspace.path();
    initialise(root)?;
    test_fs::write(root.join("README.md"), "no ADRs here\n")
        .context("write empty fixture README")?;
    commit(root, "seed")?;
    point_at_head(root, "refs/remotes/origin/main")?;
    Ok(workspace)
}

/// Run the published sweep and return its raw process output.
fn run_sweep(repository: &Path) -> Result<Output> {
    let example = documented_example(SWEEP_ID)?;
    ensure!(
        example.language == "sh",
        "the ADR serial sweep should be a POSIX sh fence"
    );
    isolated_command("/bin/sh", repository)
        .arg("-c")
        .arg(&example.body)
        .stdin(Stdio::null())
        .output()
        .context("run the documented ADR serial sweep")
}

/// Run the published sweep and return its standard output.
fn sweep_stdout(repository: &Path) -> Result<String> {
    let output = run_sweep(repository)?;
    ensure!(
        output.status.success(),
        "the documented sweep should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).context("the sweep output should be UTF-8")
}

/// Assert that a grouped row names exactly `expected` holder refs.
fn assert_holders(row: GroupedRow<'_>, expected: &[&str]) -> Result<()> {
    let holders = row.holders();
    let mut sorted_expected = expected.to_vec();
    sorted_expected.sort_unstable();
    ensure!(
        holders == sorted_expected,
        "{} {} holders should be {sorted_expected:?}, got {holders:?}",
        row.serial,
        row.path
    );
    Ok(())
}

/// Return the position of `pair` in `rows`.
fn row_position(rows: &[GroupedRow<'_>], pair: SerialPath<'_>) -> Result<usize> {
    rows.iter()
        .position(|row| row.pair() == pair)
        .with_context(|| format!("missing row for {} {}", pair.serial, pair.path))
}

/// Assert that the colliding fixture's rows name exactly their holders.
fn assert_colliding_holders(output: &SweepOutput<'_>) -> Result<()> {
    assert_holders(
        output.row(ALPHA)?,
        &["refs/heads/branch-a", "refs/remotes/origin/branch-a"],
    )?;
    assert_holders(
        output.row(BETA)?,
        &["refs/remotes/adr-reservation/branch-b"],
    )?;
    let shared_holders = [
        "refs/heads/branch-a",
        "refs/heads/main",
        "refs/heads/release-0100",
        "refs/remotes/adr-reservation/branch-b",
        "refs/remotes/origin/branch-a",
        "refs/remotes/origin/main",
    ];
    for pair in [FOUNDATION, SHARED] {
        assert_holders(output.row(pair)?, &shared_holders)?;
    }
    assert_holders(output.row(LATER)?, &["refs/heads/release-0100"])
}

/// Assert that serial 0084 is the only collision.
fn assert_only_0084_collides(output: &SweepOutput<'_>) -> Result<()> {
    let collisions = output.collisions();
    ensure!(
        collisions
            == ["collision\t0084\tdocs/adrs/adr-0084-alpha.md \
                 docs/adrs/adr-0084-beta.md"],
        "only serial 0084 should collide, got {collisions:?}"
    );
    Ok(())
}

/// Assert the row order and the highest visible serial.
fn assert_sweep_order(output: &SweepOutput<'_>) -> Result<()> {
    let rows = output.rows()?;
    let ordered = [
        row_position(&rows, FOUNDATION)?,
        row_position(&rows, ALPHA)?,
        row_position(&rows, BETA)?,
        row_position(&rows, SHARED)?,
        row_position(&rows, LATER)?,
    ];
    ensure!(
        ordered
            .windows(2)
            .all(|pair| matches!(pair, [earlier, later] if earlier < later)),
        "rows should be ordered numerically by serial, then by path:\n{}",
        output.text()
    );
    ensure!(
        output.text().contains("highest-visible\t0100\n"),
        "the highest visible serial should be 0100:\n{}",
        output.text()
    );
    Ok(())
}

/// The documented sweep reports both 0084 paths and only then a collision.
#[test]
fn documented_sweep_reports_collisions() -> Result<()> {
    let workspace = colliding_fixture()?;
    let stdout = sweep_stdout(workspace.path())?;
    let output = SweepOutput::new(&stdout);

    ensure!(
        !output.text().contains("refs/remotes/origin/HEAD"),
        "the sweep must skip symbolic refs:\n{}",
        output.text()
    );
    ensure!(
        !output.text().contains("docs/adr-083-old.md"),
        "the sweep must ignore the retired path shape:\n{}",
        output.text()
    );
    assert_colliding_holders(&output)?;
    assert_only_0084_collides(&output)?;
    assert_sweep_order(&output)
}

/// The documented sweep reports no collision when every serial is unique.
#[test]
fn documented_sweep_reports_no_collisions_for_unique_serials() -> Result<()> {
    let workspace = unique_fixture()?;
    let stdout = sweep_stdout(workspace.path())?;
    let output = SweepOutput::new(&stdout);

    ensure!(
        output.collisions().is_empty(),
        "unique serials should produce no collision rows:\n{}",
        output.text()
    );
    ensure!(
        output.rows()?.len() == 2,
        "the unique fixture should group two rows:\n{}",
        output.text()
    );
    ensure!(
        output.text().contains("highest-visible\t0043\n"),
        "the highest visible serial should be 0043:\n{}",
        output.text()
    );
    Ok(())
}

/// The documented sweep reports no serials when the namespace is empty.
#[test]
fn documented_sweep_reports_an_empty_namespace() -> Result<()> {
    let workspace = empty_fixture()?;
    let stdout = sweep_stdout(workspace.path())?;
    let output = SweepOutput::new(&stdout);

    ensure!(
        output.rows()?.is_empty(),
        "the empty fixture should have no grouped rows:\n{stdout}"
    );
    ensure!(
        output.text() == "highest-visible\tnone\n",
        "the empty fixture should report no highest serial:\n{stdout}"
    );
    Ok(())
}

/// The documented sweep tolerates `set -e` with an empty namespace.
#[test]
fn documented_sweep_tolerates_errexit_with_an_empty_namespace() -> Result<()> {
    let workspace = empty_fixture()?;
    let example = documented_example(SWEEP_ID)?;
    let script = format!("set -e\n{}", example.body);
    let output = isolated_command("/bin/sh", workspace.path())
        .arg("-c")
        .arg(&script)
        .output()
        .context("run the sweep under set -e")?;
    ensure!(
        output.status.success(),
        "the sweep should tolerate set -e: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        stdout.contains("highest-visible\tnone"),
        "the sweep should report an empty namespace under set -e: {stdout}"
    );
    Ok(())
}

/// A failing Git command aborts the sweep without allocation evidence.
#[test]
fn documented_sweep_fails_when_a_ref_cannot_be_listed() -> Result<()> {
    let workspace = unique_fixture()?;
    let root = workspace.path();
    let broken_ref = root.join(".git/refs/remotes/origin/broken");
    test_fs::create_dir_all(
        broken_ref
            .parent()
            .context("broken ref should have a parent directory")?,
    )
    .context("create broken ref directory")?;
    test_fs::write(&broken_ref, "0123456789012345678901234567890123456789\n")
        .context("write broken ref")?;

    let output = run_sweep(root)?;
    ensure!(
        !output.status.success(),
        "a sweep over an unlistable ref should fail"
    );
    ensure!(
        output.stdout.is_empty(),
        "a failed sweep must not print allocation evidence: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    ensure!(
        String::from_utf8_lossy(&output.stderr).contains("adr sweep: cannot list"),
        "the sweep should name the failing Git command: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
