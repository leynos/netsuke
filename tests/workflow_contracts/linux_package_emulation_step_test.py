"""Contract tests for the workflow's emulated-install step.

The Linux packaging job runs `Install packages in Podman` on both Linux
architectures. The step must fail when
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

PODMAN_STEP = "Install packages in Podman"
#: The path the workflow step spells out; it runs from the repository root, so
#: the step passes this relative path rather than the absolute one.
INSTALL_SCRIPT = ".github/package-validation/install-emulated-package.sh"
DEB_IMAGE = "localhost/netsuke-package-validation-deb:arm64"
RPM_IMAGE = "localhost/netsuke-package-validation-rpm:arm64"


def _step_script() -> str:
    """Return the Linux packaging job's emulation step script."""
    steps = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
    return str(named_step(steps, PODMAN_STEP)["run"])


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


def _fixture_packages(
    dist: Path, deb_count: int, rpm_count: int
) -> tuple[tuple[Path, str], ...]:
    """Return the packages a cross-architecture dist would hold.

    Asymmetric counts let the summary and group assertions prove each format's
    own length is used; a shared constant or a swapped pair would fail.

    Returns
    -------
    tuple[tuple[Path, str], ...]
        One ``(path, image)`` pair per package, Debian packages first.
    """
    debs = tuple(
        (dist / f"netsuke_0.1.0-{index}_arm64.deb", DEB_IMAGE)
        for index in range(1, deb_count + 1)
    )
    rpms = tuple(
        (dist / f"netsuke-0.1.0-{index}.aarch64.rpm", RPM_IMAGE)
        for index in range(1, rpm_count + 1)
    )
    packages = debs + rpms
    for package, _ in packages:
        package.write_bytes(b"")
    return packages


def _write_recording_sh(bin_dir: Path, log: Path) -> None:
    """Write a recording ``sh`` that also echoes each call to stdout.

    The argument list is written tab-separated so the test can compare it as a
    list. The stdout marker lets the test prove the workflow's log group opens
    before the first install and closes after the last.
    """
    stub = bin_dir / "sh"
    stub.write_text(
        "#!/bin/sh\n"
        'printf "install-call %s\\n" "$4"\n'
        f'printf "%s\\t" "$@" >> "{log}"\n'
        f'printf "\\n" >> "{log}"\n',
        encoding="utf-8",
    )
    stub.chmod(0o755)


def _run_step(tmp_path: Path, bin_dir: Path) -> subprocess.CompletedProcess[str]:
    """Run the emulation step with the recording stub first on ``PATH``."""
    return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - the step's own script is under test.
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


def _assert_complete_argument_lists(
    calls: list[str], packages: tuple[tuple[Path, str], ...]
) -> None:
    """Require each recorded call to name its own image, package, and arch."""
    expected = [
        [INSTALL_SCRIPT, image, "arm64", f"dist/{package.name}", "netsuke"]
        for package, image in packages
    ]
    actual = [call.rstrip("\t").split("\t") for call in calls]
    assert actual == expected, (
        "the step must hand each package its image, architecture, package file, "
        f"and binary name, got {calls!r}"
    )


def _assert_grouped_summary(
    result: subprocess.CompletedProcess[str],
    packages: tuple[tuple[Path, str], ...],
    deb_count: int,
    rpm_count: int,
) -> None:
    """Require exact counts around a group that wraps every install."""
    group_line = (
        f"::group::Install {deb_count} .deb and {rpm_count} .rpm package(s) in Podman"
    )
    summary = f"Verified {deb_count} .deb and {rpm_count} .rpm package(s) in Podman"
    assert group_line in result.stdout, (
        f"the step must open a group with the per-format counts, got {result.stdout!r}"
    )
    assert "::endgroup::" in result.stdout, (
        f"the step must close the install group, got {result.stdout!r}"
    )
    assert summary in result.stdout, (
        f"the step must report the exact per-format counts, got {result.stdout!r}"
    )
    install_positions = [
        result.stdout.index(f"install-call dist/{package.name}")
        for package, _ in packages
    ]
    assert result.stdout.index(group_line) < min(install_positions), (
        f"the group must open before the first install, got {result.stdout!r}"
    )
    assert max(install_positions) < result.stdout.index("::endgroup::"), (
        f"the group must close after the last install, got {result.stdout!r}"
    )


@pytest.mark.parametrize(
    ("deb_count", "rpm_count"),
    [(2, 1), (1, 2)],
    ids=["more-debs", "more-rpms"],
)
def test_workflow_step_installs_each_format_in_its_own_image(
    tmp_path: Path, deb_count: int, rpm_count: int
) -> None:
    """Hand each package the image, architecture, and name it needs.

    The step picks the image from the package's extension, so a mapping that
    swapped them would install a ``.deb`` in the RPM image and surface only on
    the release runner. Running the step against a recording ``sh`` proves the
    choice per package, where matching the step's source text would break on a
    rename while the behaviour stayed correct. Asymmetric counts prove the
    group and summary lines use each format's own length rather than a
    constant, and the recorded stdout positions prove the group wraps the
    installs.
    """
    dist = tmp_path / "dist"
    dist.mkdir()
    packages = _fixture_packages(dist, deb_count, rpm_count)
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "sh.log"
    _write_recording_sh(bin_dir, log)
    result = _run_step(tmp_path, bin_dir)
    assert result.returncode == 0, (
        f"a dist holding {deb_count} .deb and {rpm_count} .rpm must pass the "
        f"step, got {result.returncode}: {result.stdout}{result.stderr}"
    )
    calls = log.read_text(encoding="utf-8").splitlines() if log.exists() else []
    _assert_complete_argument_lists(calls, packages)
    _assert_grouped_summary(result, packages, deb_count, rpm_count)


def test_podman_failure_stops_the_lane(tmp_path: Path) -> None:
    """Stop after a failed Debian install without reporting the RPM as verified."""
    dist = tmp_path / "dist"
    dist.mkdir()
    packages = _fixture_packages(dist, 1, 1)
    log = tmp_path / "calls"
    _write_recording_sh(tmp_path, log)
    with (tmp_path / "sh").open("a", encoding="utf-8") as script:
        script.write("exit 17\n")
    result = _run_step(tmp_path, tmp_path)
    assert result.returncode == 17, f"Podman failure was lost: {result}"
    _assert_complete_argument_lists(
        log.read_text(encoding="utf-8").splitlines(), packages[:1]
    )
    assert "Verified " not in result.stdout, "failed installation reported success"
