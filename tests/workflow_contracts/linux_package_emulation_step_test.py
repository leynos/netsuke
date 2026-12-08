"""Contract tests for the workflow's emulated-install step.

The Linux packaging job runs `Install packages under emulation` after the
shared validator skips a foreign-architecture package. The step must fail when
`dist` holds only one format, and it must hand each package the image,
architecture, and binary name it needs. The driver script those calls reach is
covered in `linux_package_emulation_test.py`; keeping the step contracts here
keeps each module inside the repository's 400-line limit. Run via
`make test-workflow-contracts`.
"""

import subprocess  # ruff: ignore[suspicious-subprocess-import] - the step's own script is under test.
import typing as typ

import pytest
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    job_steps,
    load_workflow,
    named_step,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

EMULATION_STEP = "Install packages under emulation"
#: The path the workflow step spells out; it runs from the repository root, so
#: the step passes this relative path rather than the absolute one.
INSTALL_SCRIPT = ".github/package-validation/install-emulated-package.sh"
DEB_IMAGE = "localhost/netsuke-package-validation-deb:arm64"
RPM_IMAGE = "localhost/netsuke-package-validation-rpm:arm64"


def _step_script() -> str:
    """Return the Linux packaging job's emulation step script."""
    steps = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
    return str(named_step(steps, EMULATION_STEP)["run"])


@pytest.mark.parametrize(
    "present",
    ["netsuke_0.1.0-1_arm64.deb", "netsuke-0.1.0-1.aarch64.rpm"],
    ids=["only-deb", "only-rpm"],
)
def test_workflow_step_requires_both_package_formats(
    tmp_path: Path, present: str
) -> None:
    """Fail the lane when packaging produced only one of the two formats.

    On a cross-architecture lane this step is the only install the packages
    get, so a single-format `dist` must stop the lane rather than publish the
    other format having never run. The step exits before it invokes Podman, so
    this case needs no container tooling.
    """
    dist = tmp_path / "dist"
    dist.mkdir()
    (dist / present).write_bytes(b"")
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - the step's own script is under test.
        ["/bin/bash", "-c", _step_script()],
        cwd=tmp_path,
        check=False,
        capture_output=True,
        text=True,
        env={
            "PATH": "/usr/bin:/bin",
            "PACKAGE_ARCH": "arm64",
            "DEB_IMAGE": DEB_IMAGE,
            "RPM_IMAGE": RPM_IMAGE,
            "BIN_NAME": "netsuke",
        },
    )
    assert result.returncode == 1, (
        f"a dist holding only {present!r} must fail the step, got "
        f"{result.returncode}: {result.stdout}{result.stderr}"
    )
    assert "::error title=Missing package format::" in result.stdout, (
        f"the step must report the missing format, got {result.stdout!r}"
    )


def test_workflow_step_installs_each_format_in_its_own_image(
    tmp_path: Path,
) -> None:
    """Hand each package the image, architecture, and name it needs.

    The step picks the image from the package's extension, so a mapping that
    swapped them would install a ``.deb`` in the RPM image and surface only on
    the release runner. Running the step against a recording ``sh`` proves the
    choice per package, where matching the step's source text would break on a
    rename while the behaviour stayed correct.
    """
    dist = tmp_path / "dist"
    dist.mkdir()
    packages = (
        (dist / "netsuke_0.1.0-1_arm64.deb", DEB_IMAGE),
        (dist / "netsuke-0.1.0-1.aarch64.rpm", RPM_IMAGE),
    )
    for package, _ in packages:
        package.write_bytes(b"")
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "sh.log"
    stub = bin_dir / "sh"
    # Record each argument separately so the assertions can compare complete
    # argument lists; a joined line cannot prove the architecture and binary
    # name were passed, because both already occur in the image and package
    # names.
    stub.write_text(
        f'#!/bin/sh\nprintf "%s\\t" "$@" >> "{log}"\nprintf "\\n" >> "{log}"\n',
        encoding="utf-8",
    )
    stub.chmod(0o755)
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - the step's own script is under test.
        ["/bin/bash", "-c", _step_script()],
        cwd=tmp_path,
        check=False,
        capture_output=True,
        text=True,
        env={
            "PATH": f"{bin_dir}:/usr/bin:/bin",
            "PACKAGE_ARCH": "arm64",
            "DEB_IMAGE": DEB_IMAGE,
            "RPM_IMAGE": RPM_IMAGE,
            "BIN_NAME": "netsuke",
        },
    )
    assert result.returncode == 0, (
        f"a dist holding both formats must pass the step, got "
        f"{result.returncode}: {result.stdout}{result.stderr}"
    )
    calls = log.read_text(encoding="utf-8").splitlines() if log.exists() else []
    expected = [
        [INSTALL_SCRIPT, image, "arm64", f"dist/{package.name}", "netsuke"]
        for package, image in packages
    ]
    actual = [call.rstrip("\t").split("\t") for call in calls]
    assert actual == expected, (
        "the step must hand each package its image, architecture, package file, "
        f"and binary name, got {calls!r}"
    )
    summary = "Verified 1 .deb and 1 .rpm package(s) under emulation"
    assert summary in result.stdout, (
        "the step must close with a count of the packages it verified, got "
        f"{result.stdout!r}"
    )
