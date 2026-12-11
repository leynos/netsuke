"""Support the release-rehearsal contract and property tests.

The Make target is exercised through a stub ``gh`` on an isolated recipe
``PATH``. These helpers create that stub, run the target from a temporary
directory, and read the recorded argument vector, so the contract and property
tests agree on one harness.
"""

import dataclasses
import os
import shlex
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - the Make target and its gh stub are children.
import typing as typ

from workflow_loading import MAKEFILE_PATH, REPO_ROOT

if typ.TYPE_CHECKING:
    from pathlib import Path

#: The Make target that dispatches the hosted rehearsal.
TARGET = "release-rehearsal"
#: The workflow the target dispatches.
WORKFLOW = "release-dry-run.yml"
#: The repository that owns the workflow.
REPOSITORY = "leynos/netsuke"
#: The stub's argument record, relative to each temporary directory.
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


def create_gh_stub(directory: Path) -> GhStub:
    """Create a recording ``gh`` stub and the tools the Makefile needs.

    Parameters
    ----------
    directory
        Temporary directory that receives ``bin/``, ``tools/``, and the
        stub's record files.

    Returns
    -------
    GhStub
        The stub, its tool wrappers, and the files it records into.
    """
    bin_dir = directory / "bin"
    tools = directory / "tools"
    bin_dir.mkdir()
    tools.mkdir()
    _write_tool_wrappers(tools)
    gh = bin_dir / "gh"
    _write_stub(gh, status=0)
    return GhStub(
        gh=gh,
        tools=tools,
        log=directory / ARGV_LOG,
        count=directory / COUNT_LOG,
    )


def run_make(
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
        The stub and tool location to run against.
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
        The stub and tool location to run against.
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
    return run_make(stub, tmp_path, TARGET, *arguments, status=status)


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


def expected_argv(ref: str) -> list[str]:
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
