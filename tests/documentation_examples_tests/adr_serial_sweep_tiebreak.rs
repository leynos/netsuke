//! Regression for the documented first-addition lookup.
//!
//! The style guide warns against treating either end of the `git log` output as
//! the earliest claimant. This fixture builds two divergent additions of the
//! same ADR path and proves the documented lookup lists both candidates.

use super::adr_serial_sweep::{git, initialise, isolated_command};
use super::*;
use tempfile::{TempDir, tempdir};

/// A commit message and the dates that govern its lookup order.
#[derive(Clone, Copy)]
struct DatedCommit<'a> {
    message: &'a str,
    author_date: &'a str,
    committer_date: &'a str,
}

/// The two divergent additions and the repository that holds them.
struct DivergentFixture {
    workspace: TempDir,
    earlier: String,
    later: String,
}

/// Run `git` and return its standard output.
fn git_stdout(repository: &Path, arguments: &[&str]) -> Result<String> {
    let output = isolated_command("git", repository)
        .args(arguments)
        .output()
        .with_context(|| format!("run git {arguments:?}"))?;
    ensure!(
        output.status.success(),
        "git {arguments:?} should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).context("git output should be UTF-8")
}

/// Commit every change with fixed author and committer dates.
fn commit_at(repository: &Path, commit: DatedCommit<'_>) -> Result<()> {
    git(repository, &["add", "-A"])?;
    let output = isolated_command("git", repository)
        .args(["commit", "--quiet", "--message", commit.message])
        .env("GIT_AUTHOR_DATE", commit.author_date)
        .env("GIT_COMMITTER_DATE", commit.committer_date)
        .output()
        .context("commit with fixed dates")?;
    ensure!(
        output.status.success(),
        "dated commit should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

/// Build two divergent additions of the same ADR path.
fn divergent_fixture() -> Result<DivergentFixture> {
    let workspace = tempdir().context("create divergent first-add fixture")?;
    let root = workspace.path();
    initialise(root)?;
    test_fs::write(root.join("README.md"), "base\n").context("write base file")?;
    commit_at(
        root,
        DatedCommit {
            message: "base",
            author_date: "2026-11-19T00:00:00+01:00",
            committer_date: "2026-11-19T00:00:00+01:00",
        },
    )?;

    git(root, &["switch", "--quiet", "-c", "branch-a"])?;
    test_fs::write(root.join("docs/adrs/adr-0001-shared.md"), "# A\n")
        .context("write first divergent ADR")?;
    commit_at(
        root,
        DatedCommit {
            message: "add A",
            author_date: "2026-11-20T19:06:00+01:00",
            committer_date: "2026-11-23T00:00:00+01:00",
        },
    )?;
    let earlier = git_stdout(root, &["rev-parse", "HEAD"])?.trim().to_owned();

    git(root, &["switch", "--quiet", "main"])?;
    git(root, &["switch", "--quiet", "-c", "branch-b"])?;
    test_fs::create_dir_all(root.join("docs/adrs")).context("recreate docs/adrs on branch-b")?;
    test_fs::write(root.join("docs/adrs/adr-0001-shared.md"), "# B\n")
        .context("write second divergent ADR")?;
    commit_at(
        root,
        DatedCommit {
            message: "add B",
            author_date: "2026-11-24T02:24:00+01:00",
            committer_date: "2026-11-22T00:00:00+01:00",
        },
    )?;
    let later = git_stdout(root, &["rev-parse", "HEAD"])?.trim().to_owned();

    git(root, &["switch", "--quiet", "branch-a"])?;
    let merge = isolated_command("git", root)
        .args(["merge", "--no-ff", "--no-edit", "branch-b"])
        .output()
        .context("start divergent merge")?;
    ensure!(
        !merge.status.success(),
        "the two independent additions should conflict"
    );
    test_fs::write(root.join("docs/adrs/adr-0001-shared.md"), "# A\n")
        .context("resolve the divergent ADR")?;
    git(root, &["add", "docs/adrs/adr-0001-shared.md"])?;
    git(root, &["commit", "--quiet", "--no-edit"])?;

    Ok(DivergentFixture {
        workspace,
        earlier,
        later,
    })
}

/// The lookup must list divergent additions, not rely on its last line.
#[test]
fn documented_first_addition_lookup_lists_divergent_additions() -> Result<()> {
    let fixture = divergent_fixture()?;
    let lookup = git_stdout(
        fixture.workspace.path(),
        &[
            "log",
            "--full-history",
            "-m",
            "--diff-filter=A",
            "--no-renames",
            "--format=%H %aI",
            "HEAD",
            "--",
            "docs/adrs/adr-0001-shared.md",
        ],
    )?;
    ensure!(
        lookup.contains(&fixture.earlier) && lookup.contains(&fixture.later),
        "the lookup should list both divergent additions: {lookup}"
    );
    let last = lookup
        .lines()
        .last()
        .context("lookup should print at least one addition")?;
    ensure!(
        last.starts_with(&fixture.later),
        "line order must not be treated as author-date order: {lookup}"
    );
    Ok(())
}
