//! Execute the documented ADR serial sweep against offline Git fixtures.
//!
//! The documentation style guide publishes one POSIX `sh` example that decides
//! whether two branches hold the same ADR serial. Running that exact fence
//! keeps the documented path shape, ref selection, ordering, and output format
//! tied to a test rather than to a sweep someone remembers to copy.

use super::*;
use std::process::{Command, Stdio};
use tempfile::{TempDir, tempdir};

/// The stable identifier of the sweep fence in the documentation style guide.
const SWEEP_ID: &str = "adr-serial-sweep";

/// Apply an isolated Git environment to `command`.
///
/// A fixture must not inherit the host's Git configuration, object directory,
/// or identity. The environment is set on the child process only, which keeps
/// the isolation within the subprocess exemption for environment mutation.
fn isolate_git(command: &mut Command) {
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_CONFIG")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
}

/// Run `git` in `repository` with a fixed identity and no host configuration.
fn git(repository: &Path, arguments: &[&str]) -> Result<()> {
    let mut command = Command::new("git");
    command.current_dir(repository).args(arguments);
    isolate_git(&mut command);
    let output = command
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
fn initialise(repository: &Path) -> Result<()> {
    git(repository, &["init", "--quiet"])?;
    git(repository, &["symbolic-ref", "HEAD", "refs/heads/main"])?;
    test_fs::create_dir_all(repository.join("docs/adrs")).context("create docs/adrs")
}

/// Write an ADR-shaped file under `docs/adrs/`.
fn write_adr(repository: &Path, filename: &str, title: &str) -> Result<()> {
    let contents =
        format!("# Architectural decision record (ADR) nnnn: {title}\n\n## Status\n\nProposed.\n");
    test_fs::write(repository.join("docs/adrs").join(filename), contents)
        .with_context(|| format!("write {filename}"))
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
    write_adr(root, "adr-0009-foundation.md", "Foundation")?;
    write_adr(root, "adr-0085-shared.md", "Shared")?;
    test_fs::write(root.join("docs/adr-083-old.md"), "# Old path shape\n")
        .context("write the old-path decoy")?;
    commit(root, "seed")?;
    point_at_head(root, "refs/remotes/origin/main")?;

    git(root, &["switch", "--quiet", "-c", "branch-a", "main"])?;
    write_adr(root, "adr-0084-alpha.md", "Alpha")?;
    commit(root, "alpha")?;
    point_at_head(root, "refs/remotes/origin/branch-a")?;

    git(root, &["switch", "--quiet", "main"])?;
    git(root, &["switch", "--quiet", "-c", "branch-b", "main"])?;
    write_adr(root, "adr-0084-beta.md", "Beta")?;
    commit(root, "beta")?;
    point_at_head(root, "refs/remotes/adr-reservation/branch-b")?;
    git(root, &["switch", "--quiet", "main"])?;
    git(root, &["branch", "--quiet", "-D", "branch-b"])?;

    git(root, &["switch", "--quiet", "-c", "release-0100", "main"])?;
    write_adr(root, "adr-0100-later.md", "Later")?;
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
    write_adr(root, "adr-0042-one.md", "One")?;
    write_adr(root, "adr-0043-two.md", "Two")?;
    commit(root, "seed")?;
    point_at_head(root, "refs/remotes/origin/main")?;
    Ok(workspace)
}

/// Run the published sweep and return its standard output.
fn sweep_stdout(repository: &Path) -> Result<String> {
    let example = documented_example(SWEEP_ID)?;
    ensure!(
        example.language == "sh",
        "the ADR serial sweep should be a POSIX sh fence"
    );
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(&example.body)
        .current_dir(repository)
        .env("LC_ALL", "C")
        .env_remove("BASH_ENV")
        .env_remove("ENV")
        .stdin(Stdio::null());
    isolate_git(&mut command);
    let output = command
        .output()
        .context("run the documented ADR serial sweep")?;
    ensure!(
        output.status.success(),
        "the documented sweep should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).context("the sweep output should be UTF-8")
}

/// Return the grouped rows: lines that begin with a serial.
fn serial_rows(stdout: &str) -> Vec<&str> {
    stdout
        .lines()
        .filter(|line| line.chars().next().is_some_and(|ch| ch.is_ascii_digit()))
        .collect()
}

/// Return the collision rows in the order they were printed.
fn collision_rows(stdout: &str) -> Vec<&str> {
    stdout
        .lines()
        .filter(|line| line.starts_with("collision\t"))
        .collect()
}

/// Return the one grouped row for `serial` and `path`.
fn grouped_row<'a>(stdout: &'a str, serial: &str, path: &str) -> Result<&'a str> {
    let prefix = format!("{serial}\t{path}\t");
    let mut matches = stdout
        .lines()
        .filter(|line| line.starts_with(prefix.as_str()));
    let row = matches
        .next()
        .with_context(|| format!("missing grouped row for {serial} {path} in:\n{stdout}"))?;
    ensure!(
        matches.next().is_none(),
        "expected one grouped row for {serial} {path}, found duplicates"
    );
    Ok(row)
}

/// Assert that a grouped row names exactly `expected` holder refs.
fn assert_holders(row: &str, expected: &[&str]) -> Result<()> {
    let mut fields = row.split('\t');
    let serial = fields.next().context("row should name its serial")?;
    let path = fields.next().context("row should name its path")?;
    let refs = fields.next().context("row should name its holders")?;
    ensure!(
        fields.next().is_none(),
        "grouped row should have three fields: {row}"
    );
    let mut holders: Vec<&str> = refs.split(' ').collect();
    holders.sort_unstable();
    let mut sorted_expected = expected.to_vec();
    sorted_expected.sort_unstable();
    ensure!(
        holders == sorted_expected,
        "{serial} {path} holders should be {sorted_expected:?}, got {holders:?}"
    );
    Ok(())
}

/// Return the position of the row starting with `prefix`.
fn row_position(rows: &[&str], prefix: &str) -> Result<usize> {
    rows.iter()
        .position(|row| row.starts_with(prefix))
        .with_context(|| format!("missing row starting with {prefix:?}"))
}

/// Assert that the colliding fixture's rows name exactly their holders.
fn assert_colliding_holders(stdout: &str) -> Result<()> {
    assert_holders(
        grouped_row(stdout, "0084", "docs/adrs/adr-0084-alpha.md")?,
        &["refs/heads/branch-a", "refs/remotes/origin/branch-a"],
    )?;
    assert_holders(
        grouped_row(stdout, "0084", "docs/adrs/adr-0084-beta.md")?,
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
    for (serial, path) in [
        ("0009", "docs/adrs/adr-0009-foundation.md"),
        ("0085", "docs/adrs/adr-0085-shared.md"),
    ] {
        assert_holders(grouped_row(stdout, serial, path)?, &shared_holders)?;
    }
    assert_holders(
        grouped_row(stdout, "0100", "docs/adrs/adr-0100-later.md")?,
        &["refs/heads/release-0100"],
    )
}

/// Assert that serial 0084 is the only collision.
fn assert_only_0084_collides(stdout: &str) -> Result<()> {
    let collisions = collision_rows(stdout);
    ensure!(
        collisions
            == ["collision\t0084\tdocs/adrs/adr-0084-alpha.md \
                 docs/adrs/adr-0084-beta.md"],
        "only serial 0084 should collide, got {collisions:?}"
    );
    Ok(())
}

/// Assert the row order and the highest visible serial.
fn assert_sweep_order(stdout: &str) -> Result<()> {
    let rows = serial_rows(stdout);
    let ordered = [
        row_position(&rows, "0009\t")?,
        row_position(&rows, "0084\tdocs/adrs/adr-0084-alpha.md")?,
        row_position(&rows, "0084\tdocs/adrs/adr-0084-beta.md")?,
        row_position(&rows, "0085\t")?,
        row_position(&rows, "0100\t")?,
    ];
    ensure!(
        ordered
            .windows(2)
            .all(|pair| matches!(pair, [earlier, later] if earlier < later)),
        "rows should be ordered numerically by serial, then by path:\n{stdout}"
    );
    ensure!(
        stdout.contains("highest-visible\t0100\n"),
        "the highest visible serial should be 0100:\n{stdout}"
    );
    Ok(())
}

/// The documented sweep reports both 0084 paths and only then a collision.
#[test]
fn documented_sweep_reports_collisions() -> Result<()> {
    let workspace = colliding_fixture()?;
    let stdout = sweep_stdout(workspace.path())?;

    ensure!(
        !stdout.contains("refs/remotes/origin/HEAD"),
        "the sweep must skip symbolic refs:\n{stdout}"
    );
    ensure!(
        !stdout.contains("docs/adr-083-old.md"),
        "the sweep must ignore the retired path shape:\n{stdout}"
    );
    assert_colliding_holders(&stdout)?;
    assert_only_0084_collides(&stdout)?;
    assert_sweep_order(&stdout)
}

/// The documented sweep reports no collision when every serial is unique.
#[test]
fn documented_sweep_reports_no_collisions_for_unique_serials() -> Result<()> {
    let workspace = unique_fixture()?;
    let stdout = sweep_stdout(workspace.path())?;

    ensure!(
        collision_rows(&stdout).is_empty(),
        "unique serials should produce no collision rows:\n{stdout}"
    );
    ensure!(
        serial_rows(&stdout).len() == 2,
        "the unique fixture should group two rows:\n{stdout}"
    );
    ensure!(
        stdout.contains("highest-visible\t0043\n"),
        "the highest visible serial should be 0043:\n{stdout}"
    );
    Ok(())
}
