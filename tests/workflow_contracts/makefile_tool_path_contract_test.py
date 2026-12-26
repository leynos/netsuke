"""Contract tests for the Makefile's curated tool PATH.

The Makefile prepends its own user tool directories to ``PATH`` so a caller's
shell need not carry them, and resolves a tool in the recipe shell that
receives that ``PATH`` rather than while Make parses the file. These checks
hold the curation together with the resolution of the Go-installed
``actionlint`` workflow linter, so a contributor who installs it with
``go install`` reaches it without editing ``PATH``.

Run via ``make test-workflow-contracts``.
"""

# This test's contract is the controlled Make invocation, not a linter's
# implementation.
import collections.abc as cabc
import shutil

# ruff: ignore[suspicious-subprocess-import] - the boundary is under test.
import subprocess
import typing as typ

import pytest
from workflow_loading import MAKEFILE_PATH, REPO_ROOT

if typ.TYPE_CHECKING:
    from pathlib import Path

#: A caller PATH carrying only the system directories: no ``~/.cargo/bin``, no
#: ``~/.bun/bin``, and no Go tool directory. The Makefile's curation is the only
#: way the linters below can be reached.
MINIMAL_PATH = "/usr/bin:/bin"
#: The probe target is defined on the make command line so the repository's
#: Makefile gains no test-only target.
PATH_PROBE_EVAL = 'print-path:;@echo "$$PATH"'
#: The Go tool directory probe, defined on the make command line for the same
#: reason as the PATH probe above.
GO_BIN_PROBE_EVAL = 'print-go-bin:;@echo "$(GO_BIN)"'


def _home_default_directory(sandbox: Path) -> tuple[dict[str, str], Path]:
    """Return the ``$HOME/go/bin`` shape, with no Go variable set."""
    return {}, sandbox / "home" / "go" / "bin"


def _gobin_directory(sandbox: Path) -> tuple[dict[str, str], Path]:
    """Return the ``$GOBIN`` shape, which wins when it is set."""
    directory = sandbox / "gobin"
    return {"GOBIN": str(directory)}, directory


def _gopath_directory(sandbox: Path) -> tuple[dict[str, str], Path]:
    """Return the ``$GOPATH/bin`` shape, which applies when only that is set."""
    gopath = sandbox / "gopath"
    return {"GOPATH": str(gopath)}, gopath / "bin"


def _multi_entry_gopath_directory(sandbox: Path) -> tuple[dict[str, str], Path]:
    """Return a multi-entry ``$GOPATH``, where only the first entry owns ``bin``."""
    first = sandbox / "gopath-first"
    second = sandbox / "gopath-second"
    return {"GOPATH": f"{first}:{second}"}, first / "bin"


#: A Go environment shape: from the sandbox root, the ``GOBIN``/``GOPATH``
#: environment a Make invocation needs, and the tool directory it must reach.
type GoEnvironment = cabc.Callable[[Path], tuple[dict[str, str], Path]]

#: Every Go environment shape the curated directory and the diagnostic follow.
GO_TOOL_DIRECTORY_CASES = [
    pytest.param(_home_default_directory, id="home-default"),
    pytest.param(_gobin_directory, id="gobin-override"),
    pytest.param(_gopath_directory, id="gopath-override"),
    pytest.param(_multi_entry_gopath_directory, id="gopath-multi-entry"),
]

#: Windows ``GOPATH`` lists, which Go separates with ``;``, paired with the
#: ``GO_BIN`` they must produce. A single entry carries a drive-letter colon, so
#: it also pins that splitting does not mistake that colon for a separator.
WINDOWS_GOPATH_CASES = [
    pytest.param(r"C:\go", r"C:\go/bin", id="single-entry"),
    pytest.param(r"C:\go-first;C:\go-second", r"C:\go-first/bin", id="multi-entry"),
]


def _write_stub(path: Path, marker: Path) -> Path:
    """Write an executable stub that records each invocation in ``marker``."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(f'#!/bin/sh\nprintf "invoked\\n" >> "{marker}"\n', encoding="utf-8")
    path.chmod(0o755)
    return path


def _make_environment(home: Path, **overrides: str) -> dict[str, str]:
    """Return a minimal environment for a controlled Make invocation."""
    return {"PATH": MINIMAL_PATH, "HOME": str(home), **overrides}


def _run_make(
    home: Path, *arguments: str, **overrides: str
) -> subprocess.CompletedProcess[str]:
    """Run a Makefile target against a minimal, controlled environment."""
    # The command and its arguments are fixed test values; no untrusted input
    # reaches the child process.
    # ruff: ignore[subprocess-without-shell-equals-true] - shell is False.
    return subprocess.run(
        [  # ruff: ignore[start-process-with-partial-path] - resolved from the system PATH.
            "make",
            *arguments,
        ],
        check=False,
        cwd=REPO_ROOT,
        env=_make_environment(home, **overrides),
        text=True,
        capture_output=True,
    )


def _observed_path(home: Path, **overrides: str) -> list[str]:
    """Return the PATH a Makefile recipe observes, in order."""
    result = _run_make(home, f"--eval={PATH_PROBE_EVAL}", "print-path", **overrides)

    assert result.returncode == 0, (
        f"the Makefile PATH probe must run; stderr was: {result.stderr}"
    )
    return result.stdout.strip().split(":")


def _expanded_go_bin(sandbox: Path, **overrides: str) -> str:
    """Return the ``GO_BIN`` value Make expands for that environment."""
    result = _run_make(
        sandbox / "home", f"--eval={GO_BIN_PROBE_EVAL}", "print-go-bin", **overrides
    )

    assert result.returncode == 0, (
        f"the Makefile GO_BIN probe must run; stderr was: {result.stderr}"
    )
    return result.stdout.strip()


def _run_github_actions_lint(
    sandbox: Path, overrides: dict[str, str]
) -> tuple[subprocess.CompletedProcess[str], Path]:
    """Run the workflow lint target with a stubbed yamllint.

    Returns
    -------
    tuple[subprocess.CompletedProcess[str], Path]
        The completed Make invocation, paired with the marker that records
        whether the first linter ran.
    """
    yamllint_marker = sandbox / "yamllint-invoked"
    yamllint = _write_stub(sandbox / "yamllint", yamllint_marker)

    result = _run_make(
        sandbox / "home", f"YAMLLINT={yamllint}", "github-actions-lint", **overrides
    )
    return result, yamllint_marker


@pytest.mark.parametrize("go_environment", GO_TOOL_DIRECTORY_CASES)
def test_makefile_curates_the_go_tool_directory_on_path(
    tmp_path: Path, go_environment: GoEnvironment
) -> None:
    """The curated PATH carries the Go tool directory for every Go environment."""
    overrides, go_directory = go_environment(tmp_path)

    curated = _observed_path(tmp_path / "home", **overrides)

    assert str(go_directory) in curated, (
        f"the Makefile must curate the Go tool directory {go_directory} on PATH; "
        f"observed PATH was: {curated}"
    )
    assert curated.index(str(go_directory)) < curated.index("/usr/bin"), (
        "the Go tool directory must precede the caller's inherited PATH"
    )


@pytest.mark.parametrize("cargo_home_kind", ["default", "custom"])
def test_kani_uses_the_active_cargo_home_before_other_kani_binaries(
    tmp_path: Path, cargo_home_kind: str
) -> None:
    """Run active-home Kani while preserving build-tools PATH precedence."""
    home = tmp_path / "home with spaces"
    default_cargo_home = home / ".cargo"
    active_cargo_home = (
        default_cargo_home
        if cargo_home_kind == "default"
        else tmp_path / "custom-cargo"
    )
    conflicting_cargo_home = (
        tmp_path / "conflicting-cargo"
        if cargo_home_kind == "default"
        else default_cargo_home
    )
    active_marker = tmp_path / "active-kani-invoked"
    conflicting_marker = tmp_path / "conflicting-kani-invoked"
    build_tools_prefix = tmp_path / "build-tools"
    _write_stub(active_cargo_home / "bin" / "cargo-kani", active_marker)
    _write_stub(conflicting_cargo_home / "bin" / "cargo-kani", conflicting_marker)
    _write_stub(
        build_tools_prefix / "bin" / "cargo-kani",
        tmp_path / "build-tools-kani-invoked",
    )

    overrides = {
        "PATH": f"{conflicting_cargo_home / 'bin'}:{MINIMAL_PATH}",
        "BUILD_TOOLS_PREFIX": str(build_tools_prefix),
    }
    if cargo_home_kind != "default":
        overrides["CARGO_HOME"] = str(active_cargo_home)

    result = _run_make(home, "KANI_FLAGS=--version", "kani-ir", **overrides)

    assert result.returncode == 0, (
        f"the Kani Make target should execute successfully; stderr was: {result.stderr}"
    )
    assert active_marker.exists(), (
        "cargo kani must resolve cargo-kani from the active CARGO_HOME"
    )
    assert not conflicting_marker.exists(), (
        "another cargo-kani later on PATH must not override the active installation"
    )
    assert not (tmp_path / "build-tools-kani-invoked").exists(), (
        "the build-tools prefix's cargo-kani must not override the active installation"
    )

    curated_path = _observed_path(home, **overrides)
    assert curated_path.index(str(build_tools_prefix / "bin")) < curated_path.index(
        str(active_cargo_home / "bin")
    ), "the pinned build-tools directory must retain mold precedence over CARGO_HOME"


@pytest.mark.parametrize("go_environment", GO_TOOL_DIRECTORY_CASES)
def test_github_actions_lint_finds_a_go_installed_actionlint(
    tmp_path: Path, go_environment: GoEnvironment
) -> None:
    """A minimal caller PATH still reaches an actionlint installed by ``go install``."""
    overrides, go_directory = go_environment(tmp_path)
    actionlint_marker = tmp_path / "actionlint-invoked"
    _write_stub(go_directory / "actionlint", actionlint_marker)

    result, yamllint_marker = _run_github_actions_lint(tmp_path, overrides)

    assert result.returncode == 0, (
        "the Makefile must resolve an actionlint installed in the Go tool "
        f"directory without the caller editing PATH; stderr was: {result.stderr}"
    )
    assert actionlint_marker.exists(), (
        "the Makefile must run the actionlint found in the Go tool directory"
    )
    assert yamllint_marker.exists(), "the target must still run the first linter"


@pytest.mark.parametrize("go_environment", GO_TOOL_DIRECTORY_CASES)
def test_missing_actionlint_reports_the_go_tool_directory(
    tmp_path: Path, go_environment: GoEnvironment
) -> None:
    """A missing actionlint names the directory it was expected in."""
    overrides, go_directory = go_environment(tmp_path)

    result, yamllint_marker = _run_github_actions_lint(tmp_path, overrides)
    expected_path = go_directory / "actionlint"

    assert result.returncode != 0, (
        f"the target must fail when actionlint is absent; stderr was: {result.stderr}"
    )
    assert yamllint_marker.exists(), (
        f"the preflight must not pre-empt the first linter; stderr was: {result.stderr}"
    )
    assert str(expected_path) in result.stderr, (
        "the failure must name the expected actionlint path rather than a bare "
        f"exit 127; stderr was: {result.stderr}"
    )
    assert "ACTIONLINT is" in result.stderr, (
        "the failure must name the configured ACTIONLINT value; stderr was: "
        f"{result.stderr}"
    )


@pytest.mark.parametrize(("gopath", "expected"), WINDOWS_GOPATH_CASES)
def test_go_bin_splits_a_windows_gopath_on_its_own_separator(
    tmp_path: Path, gopath: str, expected: str
) -> None:
    """A Windows ``GOPATH`` list splits on ``;``, the separator Go uses there.

    Go separates list entries with ``;`` on Windows and ``:`` elsewhere, so the
    split must follow the host. ``OS`` is supplied here to exercise that branch
    on any host; the Windows environment itself is reached only by CI.
    """
    assert _expanded_go_bin(tmp_path, OS="Windows_NT", GOPATH=gopath) == expected, (
        f"a Windows GOPATH of {gopath!r} must resolve its tool directory from "
        "the first entry, split on the platform separator"
    )


def test_github_actions_lint_honours_an_actionlint_override(tmp_path: Path) -> None:
    """An absolute ACTIONLINT override names the binary to run, as CI does."""
    actionlint_marker = tmp_path / "actionlint-invoked"
    actionlint = _write_stub(tmp_path / "actionlint", actionlint_marker)
    yamllint = _write_stub(tmp_path / "yamllint", tmp_path / "yamllint-invoked")

    result = _run_make(
        tmp_path / "home",
        f"YAMLLINT={yamllint}",
        f"ACTIONLINT={actionlint}",
        "github-actions-lint",
    )

    assert result.returncode == 0, (
        f"the ACTIONLINT override must be honoured; stderr was: {result.stderr}"
    )
    assert actionlint_marker.exists(), "the target must run the overridden actionlint"


def test_default_tool_variables_avoid_parse_time_lookups() -> None:
    """No default tool variable resolves an executable while Make parses the file."""
    makefile = MAKEFILE_PATH.read_text(encoding="utf-8")

    assert "$(shell command -v" not in makefile, (
        "tool resolution belongs in the recipe shell, which is the only shell "
        "that receives the curated PATH; a parse-time `command -v` probe reads "
        "the environment Make was started with, and Make does not reliably "
        "export the fallback variable to that probe"
    )
    for variable, command in (
        ("CARGO", "cargo"),
        ("MDLINT", "markdownlint-cli2"),
        ("ACTIONLINT", "actionlint"),
    ):
        assert f"{variable} ?= {command}\n" in makefile, (
            f"the {variable} default must be the bare command name `{command}` "
            "so the recipe shell resolves it against the curated PATH"
        )


#: A leftover hint, split so that this file does not trip the check itself.
WEAVE_HINT = "weave: run " + "'weave explain example.rs'"


@pytest.mark.parametrize(
    ("installed", "content", "expected"),
    [
        pytest.param(False, WEAVE_HINT, "skip", id="weave-absent"),
        pytest.param(True, "clean", "clean", id="clean"),
        pytest.param(True, "Run weave explain example.rs", "clean", id="prose"),
        pytest.param(True, WEAVE_HINT, "reject", id="hint"),
        pytest.param(True, "clean", "error", id="git-failure"),
    ],
)
def test_weave_hint_gate(
    tmp_path: Path, *, installed: bool, content: str, expected: str
) -> None:
    """Check the tracked-file gate independently of the host's Weave installation."""
    git = shutil.which("git", path=MINIMAL_PATH)
    assert git, "the fixture requires Git"
    (tmp_path / "git").symlink_to(git)
    if installed:
        (tmp_path / "weave").symlink_to(git)
    (tmp_path / "example.rs").write_text(content, encoding="utf-8")
    (tmp_path / "untracked").write_text(WEAVE_HINT, encoding="utf-8")
    # Without a repository `git grep` fails, which must not count as clean.
    for args in [] if expected == "error" else (["init", "-q"], ["add", "example.rs"]):
        # ruff: ignore[subprocess-without-shell-equals-true] - fixed Git fixture commands.
        subprocess.run([git, *args], cwd=tmp_path, check=True, timeout=10)

    result = _run_make(
        tmp_path,
        "-C",
        str(tmp_path),
        "-f",
        str(MAKEFILE_PATH),
        f"PATH={tmp_path}",
        "check-weave-hints",
        # A base directory inside a checkout must not lend this one its repository.
        GIT_CEILING_DIRECTORIES=str(tmp_path.parent),
    )
    output = result.stdout + result.stderr
    assert (result.returncode != 0) == (expected in {"reject", "error"}), output
    assert ("Skipping the Weave hint check: weave is not installed" in output) == (
        expected == "skip"
    ), output
    assert ("Remove the reported Weave hint lines" in output) == (
        expected == "reject"
    ), output
    if expected == "reject":
        assert "example.rs:1:" in output, output
