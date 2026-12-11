"""Prove `make release-rehearsal` passes one literal ref to both inputs.

A manual Release Dry Run has two independent refs: the dispatched workflow's
own SHA drives packaging and the Windows native recipe smoke, while the
workflow's ``candidate-ref`` input drives the downstream migration canaries.
The Make target is the seam that keeps those refs equal, so these tests run it
from a temporary directory with a stub ``gh`` and inspect the argument vector
rather than the recipe text.

The child's ``PATH`` is a Make command-line override, so the Makefile's curated
``PATH`` cannot outrank the stub, and it contains no other command named
``gh``. The stub never reaches the network, so no test can dispatch a live
workflow.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import os
import shlex
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - the Make target and its gh stub are children.
import typing as typ

import pytest
from workflow_loading import MAKEFILE_PATH, REPO_ROOT

if typ.TYPE_CHECKING:
    from pathlib import Path

#: The Make target that dispatches the hosted rehearsal.
TARGET = "release-rehearsal"
#: The workflow the target dispatches.
WORKFLOW = "release-dry-run.yml"
#: The repository that owns the workflow.
REPOSITORY = "leynos/netsuke"
#: The stub's argument record, relative to each test's temporary directory.
ARGV_LOG = "gh-argv.txt"
#: The stub's invocation record, relative to each temporary directory.
COUNT_LOG = "gh-count.txt"
#: Non-``gh`` commands Make itself calls while parsing and listing targets.
TOOL_NAMES = ("uname", "awk", "grep")

#: A shell stub that records its argument boundaries and reports ``status``.
STUB = """#!/bin/sh
printf '%s\\n' "$@" >> "$GH_STUB_LOG"
printf 'invoked\\n' >> "$GH_STUB_COUNT"
{diagnostic}
exit {status}
"""


@dataclasses.dataclass(frozen=True, slots=True)
class GhStub:
    """Locate the recording stub and the tools the child Makefile needs.

    Attributes
    ----------
    gh
        The stub executable; its directory is the only place ``gh`` resolves.
    tools
        Wrappers for the non-``gh`` commands Make needs, which keep the real
        ``gh`` off the child's ``PATH``.
    log
        File the stub appends its argument vector to.
    count
        File the stub appends one line to per invocation.
    """

    gh: Path
    tools: Path
    log: Path
    count: Path


def _write_stub(stub: Path, *, status: int) -> None:
    """Write the recording stub and make it executable.

    Parameters
    ----------
    stub
        Path the stub is written to.
    status
        Exit status the stub reports; a nonzero status also writes a
        diagnostic to standard error.
    """
    diagnostic = ":" if status == 0 else "printf 'stub gh: dispatch failed\\n' >&2"
    stub.write_text(STUB.format(status=status, diagnostic=diagnostic), encoding="utf-8")
    stub.chmod(0o755)


def _write_tool_wrappers(tools: Path) -> None:
    """Create wrappers for the non-``gh`` commands the child Makefile calls.

    Parameters
    ----------
    tools
        Directory the wrappers are written to.
    """
    for name in TOOL_NAMES:
        executable = shutil.which(name)
        assert executable is not None, f"{name} must be available to the test"
        wrapper = tools / name
        wrapper.write_text(
            f'#!/bin/sh\nexec {shlex.quote(executable)} "$@"\n',
            encoding="utf-8",
        )
        wrapper.chmod(0o755)


@pytest.fixture
def gh_stub(tmp_path: Path) -> GhStub:
    """Create a recording ``gh`` stub and the tools the Makefile needs.

    Returns
    -------
    GhStub
        The stub, its tool wrappers, and the files it records into.
    """
    bin_dir = tmp_path / "bin"
    tools = tmp_path / "tools"
    bin_dir.mkdir()
    tools.mkdir()
    _write_tool_wrappers(tools)
    gh = bin_dir / "gh"
    _write_stub(gh, status=0)
    return GhStub(
        gh=gh,
        tools=tools,
        log=tmp_path / ARGV_LOG,
        count=tmp_path / COUNT_LOG,
    )


def _run_make(
    stub: GhStub,
    tmp_path: Path,
    *arguments: str,
    status: int = 0,
) -> subprocess.CompletedProcess[str]:
    """Run the repository Makefile from a temporary directory.

    The child's ``PATH`` is supplied as a Make command-line variable, which
    outranks the Makefile's curated ``PATH`` assignment. It names the stub
    directory and the tool wrappers only, so no other ``gh`` is reachable.

    Parameters
    ----------
    stub
        The fixture's stub and tool location.
    tmp_path
        Temporary directory used as the child's working directory and
        ``HOME``.
    arguments
        Make goals and variable assignments.
    status
        Exit status the stub reports.

    Returns
    -------
    subprocess.CompletedProcess[str]
        The completed ``make`` invocation with captured text output.
    """
    make = shutil.which("make")
    assert make is not None, "make must be available to the test"
    _write_stub(stub.gh, status=status)
    return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed argv, no shell.
        [
            make,
            "--no-print-directory",
            "-f",
            str(MAKEFILE_PATH),
            f"PATH={stub.gh.parent}{os.pathsep}{stub.tools}",
            *arguments,
        ],
        cwd=tmp_path,
        check=False,
        env={
            "HOME": str(tmp_path),
            "GH_STUB_LOG": str(stub.log),
            "GH_STUB_COUNT": str(stub.count),
            "RUST_TOOLCHAIN_FILE": str(REPO_ROOT / "rust-toolchain.toml"),
        },
        text=True,
        capture_output=True,
    )


def run_rehearsal(
    stub: GhStub,
    tmp_path: Path,
    *arguments: str,
    status: int = 0,
) -> subprocess.CompletedProcess[str]:
    """Run the release-rehearsal target with the recording stub.

    Parameters
    ----------
    stub
        The fixture's stub and tool location.
    tmp_path
        Temporary directory used as the child's working directory.
    arguments
        Extra ``make`` arguments such as ``RELEASE_REF=main``.
    status
        Exit status the stub reports.

    Returns
    -------
    subprocess.CompletedProcess[str]
        The completed ``make`` invocation with captured text output.
    """
    return _run_make(stub, tmp_path, TARGET, *arguments, status=status)


def captured_argv(stub: GhStub) -> list[str]:
    """Return every argument the stub received, one per line.

    Returns
    -------
    list[str]
        The recorded argument vector.
    """
    return stub.log.read_text(encoding="utf-8").splitlines()


def invocation_count(stub: GhStub) -> int:
    """Return how many times the stub ran.

    Returns
    -------
    int
        The number of recorded invocations, or zero when it never ran.
    """
    if not stub.count.exists():
        return 0
    return len(stub.count.read_text(encoding="utf-8").splitlines())


def _expected_argv(ref: str) -> list[str]:
    """Return the argument vector one rehearsal must dispatch.

    Parameters
    ----------
    ref
        The pushed branch or tag the target must pass to both inputs.

    Returns
    -------
    list[str]
        The exact ``gh`` arguments, in order.
    """
    return [
        "workflow",
        "run",
        WORKFLOW,
        "-R",
        REPOSITORY,
        "--ref",
        ref,
        "-f",
        f"candidate-ref={ref}",
    ]


class TestReleaseRehearsal:
    """Contract the release-rehearsal dispatch behaviour."""

    @pytest.mark.parametrize(
        "ref",
        [
            pytest.param("main", id="branch"),
            pytest.param("release/v0.1.0", id="branch-with-slash"),
            pytest.param("v0.1.0", id="tag"),
            pytest.param("release/$HOME-candidate", id="literal-dollar"),
            pytest.param("release/$(id)", id="literal-make-function"),
            pytest.param("release/a;b", id="literal-semicolon"),
        ],
    )
    def test_one_ref_reaches_both_workflow_inputs(
        self, gh_stub: GhStub, tmp_path: Path, ref: str
    ) -> None:
        """Pass one unchanged ref to ``--ref`` and ``candidate-ref``.

        The argument vector is inspected as a list, so a slash, a dollar sign, or
        any other shell metacharacter must arrive as one literal argument to both
        inputs.
        """
        result = run_rehearsal(gh_stub, tmp_path, f"RELEASE_REF={ref}")

        assert result.returncode == 0, (
            f"the target must dispatch, got {result.returncode}: {result.stderr!r}"
        )
        assert invocation_count(gh_stub) == 1, "the target must dispatch exactly once"
        assert captured_argv(gh_stub) == _expected_argv(ref), (
            "one ref must reach both workflow inputs unchanged"
        )

    @pytest.mark.parametrize(
        ("arguments", "message"),
        [
            pytest.param((), "RELEASE_REF is required", id="missing"),
            pytest.param(("RELEASE_REF=",), "RELEASE_REF is required", id="blank"),
            pytest.param(
                ("RELEASE_REF=   ",), "RELEASE_REF is required", id="whitespace-only"
            ),
            pytest.param(("RELEASE_REF=auto",), "reserved", id="reserved-auto"),
            pytest.param(("RELEASE_REF=release/a b",), "whitespace", id="whitespace"),
        ],
    )
    def test_invalid_refs_fail_before_dispatch(
        self,
        gh_stub: GhStub,
        tmp_path: Path,
        arguments: tuple[str, ...],
        message: str,
    ) -> None:
        """Refuse a missing, blank, reserved, or malformed ref without calling gh."""
        result = run_rehearsal(gh_stub, tmp_path, *arguments)

        assert result.returncode != 0, "an invalid RELEASE_REF must fail the target"
        assert message in result.stderr, (
            f"the failure must explain the problem, got {result.stderr!r}"
        )
        assert "usage: make release-rehearsal" in result.stderr, (
            f"the failure must print the usage hint, got {result.stderr!r}"
        )
        assert invocation_count(gh_stub) == 0, "gh must not run when validation fails"

    def test_a_failed_dispatch_fails_the_target(
        self, gh_stub: GhStub, tmp_path: Path
    ) -> None:
        """Propagate the dispatch failure instead of reporting the target done."""
        result = run_rehearsal(gh_stub, tmp_path, "RELEASE_REF=main", status=7)

        assert result.returncode != 0, "a failed gh dispatch must fail the target"
        assert "stub gh: dispatch failed" in result.stderr, (
            f"the stub's diagnostic must survive, got {result.stderr!r}"
        )
        assert "Error 7" in result.stderr, (
            f"the target must report gh's own status, got {result.stderr!r}"
        )
        assert invocation_count(gh_stub) == 1, "the failing dispatch must run once"
        assert "candidate-ref=main" in captured_argv(gh_stub), (
            "the failing dispatch must receive the validated ref"
        )

    def test_the_target_is_phony_and_help_listed(
        self, gh_stub: GhStub, tmp_path: Path
    ) -> None:
        """Advertise the target and dispatch past a same-named file."""
        makefile = MAKEFILE_PATH.read_text(encoding="utf-8")
        phony_line = next(
            (line for line in makefile.splitlines() if line.startswith(".PHONY:")),
            "",
        )
        assert TARGET in phony_line.split(), (
            f".PHONY must include {TARGET}, found {phony_line!r}"
        )

        help_result = _run_make(gh_stub, tmp_path, "help")
        assert help_result.returncode == 0, (
            f"`make help` must succeed, got {help_result.returncode}: "
            f"{help_result.stderr!r}"
        )
        assert TARGET in help_result.stdout, (
            f"`make help` must list {TARGET}, got {help_result.stdout!r}"
        )

        (tmp_path / TARGET).write_text("", encoding="utf-8")
        dispatch = run_rehearsal(gh_stub, tmp_path, "RELEASE_REF=main")
        assert dispatch.returncode == 0, (
            f"a same-named file must not suppress the target: {dispatch.stderr!r}"
        )
        assert invocation_count(gh_stub) == 1, (
            "the phony target must dispatch despite the same-named file"
        )
