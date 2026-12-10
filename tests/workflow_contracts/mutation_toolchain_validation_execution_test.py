"""Execute the mutation caller's validation steps in real repositories.

The structural checks in ``mutation_validation_contract`` prove the steps are
wired; they never run them. A comparison that inverted its arms, a reader that
was pointed at the wrong file, or a legacy-file test that used the wrong path
would keep those checks green. These cases run the workflow's own shell bodies
in temporary Git repositories: the valid file must pass every step, and a
missing, channel-less, stable or malformed file, the legacy file, and a
mismatched HEAD must each fail the step that owns them.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import pathlib
import subprocess  # ruff: ignore[suspicious-subprocess-import] - the steps' own scripts are under test.

import pytest
from workflow_loading import (
    MUTATION_TESTING_WORKFLOW_PATH,
    job_steps,
    load_workflow,
    named_step,
)

VALIDATION_JOB = "validate-toolchain"
HEAD_STEP = "Verify the checkout is the requested commit"
LEGACY_STEP = "Reject the legacy rust-toolchain file"
READER_STEP = "Read the pinned toolchain channel"

VALID_DOCUMENT = '[toolchain]\nchannel = "nightly-2030-01-02"\n'
CHANNEL_LESS = "[toolchain]\ncomponents = []\n"
STABLE = '[toolchain]\nchannel = "stable"\n'
MALFORMED = '[toolchain]\nchannel = "nightly-2030-01-02\n'

#: The author identity every temporary commit is made with, so the cases do not
#: depend on the reader's Git configuration.
_IDENTITY = (
    "-c",
    "user.name=Netsuke Contract",
    "-c",
    "user.email=netsuke@example.invalid",
)


def _environment(home: pathlib.Path) -> dict[str, str]:
    """Return a Git-clean environment for one executed step."""
    return {
        "PATH": "/usr/bin:/bin",
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(home / ".config"),
        "GIT_CONFIG_GLOBAL": str(home / "gitconfig"),
        "GIT_CONFIG_SYSTEM": "/dev/null",
        "GIT_CEILING_DIRECTORIES": str(home),
        "GIT_AUTHOR_NAME": "Netsuke Contract",
        "GIT_AUTHOR_EMAIL": "netsuke@example.invalid",
        "GIT_COMMITTER_NAME": "Netsuke Contract",
        "GIT_COMMITTER_EMAIL": "netsuke@example.invalid",
    }


class UnsupportedStepShellError(ValueError):
    """A validation step names a shell this harness cannot reproduce."""

    def __init__(self, shell: str) -> None:
        """Record the unsupported shell name."""
        self.shell = shell
        super().__init__(f"unsupported validation-step shell: {shell}")


@dataclasses.dataclass(frozen=True, slots=True)
class StepBody:
    """One validation step's shell body and declared shell.

    Attributes
    ----------
    body
        The step's ``run`` block.
    shell
        The step's ``shell`` key, or ``None`` when it relies on the default.
    """

    body: str
    shell: str | None


def _run_script(
    workspace: pathlib.Path,
    home: pathlib.Path,
    step: StepBody,
    environment: dict[str, str],
) -> subprocess.CompletedProcess[str]:
    """Run one step body with the shell flags GitHub Actions applies."""
    script = workspace / "step.sh"
    script.write_text(step.body, encoding="utf-8")
    match step.shell:
        case "bash":
            arguments = [
                "bash",
                "--noprofile",
                "--norc",
                "-eo",
                "pipefail",
                str(script),
            ]
        case None:
            arguments = ["bash", "-e", str(script)]
        case str() as unsupported:
            raise UnsupportedStepShellError(unsupported)
    return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - a fixed argument list, never a shell string.
        arguments,
        cwd=workspace,
        check=False,
        env=_environment(home) | environment,
        text=True,
        capture_output=True,
    )


def _step(name: str) -> StepBody:
    """Return one validation step's shell body and declared shell."""
    workflow = load_workflow(MUTATION_TESTING_WORKFLOW_PATH)
    step = named_step(job_steps(workflow, VALIDATION_JOB), name)
    if step is None:
        return StepBody("", None)
    match step.get("shell"):
        case str() as shell:
            return StepBody(str(step.get("run", "")), shell)
        case _:
            return StepBody(str(step.get("run", "")), None)


def _run_step(
    name: str,
    workspace: pathlib.Path,
    home: pathlib.Path,
    environment: dict[str, str],
) -> subprocess.CompletedProcess[str]:
    """Run one named validation step in ``workspace``."""
    return _run_script(workspace, home, _step(name), environment)


def _git(workspace: pathlib.Path, home: pathlib.Path, *args: str) -> str:
    """Run one Git command in ``workspace`` and return its output."""
    completed = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - a fixed argument list, never a shell string.
        ["git", *args],  # ruff: ignore[start-process-with-partial-path] - resolved from the fixed PATH.
        cwd=workspace,
        check=True,
        env=_environment(home),
        text=True,
        capture_output=True,
    )
    return completed.stdout.strip()


def _commit(workspace: pathlib.Path, home: pathlib.Path) -> str:
    """Initialize ``workspace``, commit its contents, and return HEAD."""
    _git(workspace, home, "init", "--quiet")
    _git(workspace, home, "add", "--all")
    _git(workspace, home, *_IDENTITY, "commit", "--quiet", "-m", "candidate")
    return _git(workspace, home, "rev-parse", "HEAD")


def _stage(workspace: pathlib.Path, document: str | None, *, legacy: bool) -> None:
    """Write the fixture's toolchain files and the production reader."""
    scripts = workspace / "scripts"
    scripts.mkdir(parents=True, exist_ok=True)
    reader = (
        pathlib.Path(__file__).resolve().parents[2]
        / "scripts"
        / "read-toolchain-channel.sh"
    )
    (scripts / "read-toolchain-channel.sh").write_text(
        reader.read_text(encoding="utf-8"), encoding="utf-8"
    )
    if document is not None:
        (workspace / "rust-toolchain.toml").write_text(document, encoding="utf-8")
    if legacy:
        (workspace / "rust-toolchain").write_text(document or "", encoding="utf-8")


def _run_validation(
    workspace: pathlib.Path,
    home: pathlib.Path,
    requested: str,
) -> tuple[
    subprocess.CompletedProcess[str],
    subprocess.CompletedProcess[str],
    subprocess.CompletedProcess[str],
]:
    """Run the HEAD, legacy-file and reader steps in ``workspace``."""
    return (
        _run_step(HEAD_STEP, workspace, home, {"REQUESTED_COMMIT": requested}),
        _run_step(LEGACY_STEP, workspace, home, {}),
        _run_step(READER_STEP, workspace, home, {}),
    )


def _assert_failed(step: subprocess.CompletedProcess[str], owner: str) -> None:
    """Require the named step to fail and report why in its output."""
    assert step.returncode != 0, (
        f"{owner} should fail, stdout `{step.stdout}`, stderr `{step.stderr}`"
    )


def test_a_valid_file_passes_every_validation_step(tmp_path: pathlib.Path) -> None:
    """The happy path: the commit matches and the file declares a nightly."""
    workspace = tmp_path / "workspace"
    workspace.mkdir()
    _stage(workspace, VALID_DOCUMENT, legacy=False)
    head = _commit(workspace, tmp_path)

    checked, legacy, reader = _run_validation(workspace, tmp_path, head)
    for step, owner in (
        (checked, HEAD_STEP),
        (legacy, LEGACY_STEP),
        (reader, READER_STEP),
    ):
        assert step.returncode == 0, (
            f"{owner} should pass, stdout `{step.stdout}`, stderr `{step.stderr}`"
        )


@pytest.mark.parametrize(
    ("name", "document"),
    [
        ("missing", None),
        ("channel-less", CHANNEL_LESS),
        ("stable", STABLE),
        ("malformed", MALFORMED),
    ],
)
def test_an_invalid_file_fails_the_reader(
    tmp_path: pathlib.Path, name: str, document: str | None
) -> None:
    """The reader owns each invalid-file refusal and names the file."""
    workspace = tmp_path / name
    workspace.mkdir()
    _stage(workspace, document, legacy=False)
    head = _commit(workspace, tmp_path)

    checked, legacy, reader = _run_validation(workspace, tmp_path, head)
    assert checked.returncode == 0, f"{HEAD_STEP} should pass for {name}"
    assert legacy.returncode == 0, f"{LEGACY_STEP} should pass for {name}"
    _assert_failed(reader, f"{READER_STEP} for {name}")
    assert "rust-toolchain.toml" in reader.stderr, (
        f"the reader diagnostic should name the file for {name}: `{reader.stderr}`"
    )


def test_the_legacy_file_fails_the_rejection_step(tmp_path: pathlib.Path) -> None:
    """A root-level rust-toolchain outranks the TOML and must be refused."""
    workspace = tmp_path / "workspace"
    workspace.mkdir()
    _stage(workspace, VALID_DOCUMENT, legacy=True)
    head = _commit(workspace, tmp_path)

    checked, legacy, _ = _run_validation(workspace, tmp_path, head)
    assert checked.returncode == 0, f"{HEAD_STEP} should pass"
    _assert_failed(legacy, LEGACY_STEP)
    assert "rust-toolchain" in legacy.stderr, (
        f"the refusal should name the legacy file: `{legacy.stderr}`"
    )


def test_a_mismatched_head_fails_the_comparison(tmp_path: pathlib.Path) -> None:
    """A different full SHA is a checkout that is not the requested commit."""
    workspace = tmp_path / "workspace"
    workspace.mkdir()
    _stage(workspace, VALID_DOCUMENT, legacy=False)
    _commit(workspace, tmp_path)
    requested = "b" * 40

    checked, _, _ = _run_validation(workspace, tmp_path, requested)
    _assert_failed(checked, HEAD_STEP)
    assert requested in checked.stderr, (
        f"the comparison should name the requested commit: `{checked.stderr}`"
    )


def test_a_non_sha_request_is_refused(tmp_path: pathlib.Path) -> None:
    """A branch or tag name is not a commit and never reaches the comparison."""
    workspace = tmp_path / "workspace"
    workspace.mkdir()
    _stage(workspace, VALID_DOCUMENT, legacy=False)
    _commit(workspace, tmp_path)

    checked, _, _ = _run_validation(workspace, tmp_path, "main")
    _assert_failed(checked, HEAD_STEP)
    assert "not a full lowercase commit SHA" in checked.stderr, (
        f"the refusal should name the spelling rule: `{checked.stderr}`"
    )
