"""Contract tests for emulated package installation.

The shared `validate-linux-packages` action skips both its sandbox install and
its architecture check when the package architecture differs from the runner's.
That is the arm64 lane on an x64 release runner, so the workflow's emulation
step and `install-emulated-package.sh` install and verify the packages the
action would have skipped.

These tests hold that pair to the job: require both package formats before
installing anything, choose the install command from the package format, run
it in the architecture-tagged image that was built for the package, and fail
loudly rather than passing vacuously. A failing install must also stop the
verifier from running, so a broken package cannot be reported as verified.
Run via `make test-workflow-contracts`.
"""

import subprocess  # ruff: ignore[suspicious-subprocess-import] - the script under test is checked in.
import typing as typ

import pytest
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

SCRIPT = REPO_ROOT / ".github" / "package-validation" / "install-emulated-package.sh"
EMULATION_STEP = "Install packages under emulation"
#: The path the workflow step spells out; it runs from the repository root, so
#: the step passes this relative path rather than the absolute one above.
INSTALL_SCRIPT = ".github/package-validation/install-emulated-package.sh"
DEB_IMAGE = "localhost/netsuke-package-validation-deb:arm64"
RPM_IMAGE = "localhost/netsuke-package-validation-rpm:arm64"


#: A Podman stub that runs the container command instead of recording it. The
#: script hands it ``/packages/<name>`` and the image's verifier path, so the
#: stub rewrites both onto this host before executing the command; the install
#: and verifier it then invokes are stubs that record and report a status.
_PODMAN_EXEC_STUB = """\
#!/bin/sh
printf '%s\\n' "$*" >> "@LOG@"
command=${10}
command=$(printf '%s' "$command" | sed \\
  -e "s#/packages/#@PACKAGES@/#g" \\
  -e "s#/usr/local/bin/verify-installed-package#@VERIFIER@#g")
exec /bin/sh -c "${command}" "${11}" "${12}" "${13}"
"""

_INSTALL_STUB = """\
#!/bin/sh
printf '@NAME@ %s\\n' "$*" >> "@LOG@"
exit @STATUS@
"""

_VERIFIER_STUB = """\
#!/bin/sh
printf 'verify %s\\n' "$*" >> "@LOG@"
"""


def _write_stub(path: Path, content: str) -> None:
    """Write an executable stub script to ``path``."""
    path.write_text(content, encoding="utf-8")
    path.chmod(0o755)


def _step_script() -> str:
    """Return the Linux packaging job's emulation step script."""
    steps = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
    return str(named_step(steps, EMULATION_STEP)["run"])


def _run_script(
    tmp_path: Path, *args: str
) -> tuple[subprocess.CompletedProcess[str], list[str]]:
    """Run the script with a Podman stub and return its call log.

    The stub records each invocation so a test can prove which image,
    architecture, and command the script chose without needing Podman or
    QEMU on the host running the suite.

    Returns
    -------
    tuple[subprocess.CompletedProcess[str], list[str]]
        The completed process and one line per recorded Podman call.
    """
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "podman.log"
    _write_stub(
        bin_dir / "podman",
        f'#!/bin/sh\nprintf "%s\\n" "$*" >> "{log}"\n',
    )
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - the script under test is checked in.
        ["/bin/sh", str(SCRIPT), *args],
        check=False,
        capture_output=True,
        text=True,
        env={"PATH": f"{bin_dir}:/usr/bin:/bin"},
    )
    calls = log.read_text(encoding="utf-8").splitlines() if log.exists() else []
    return result, calls


@pytest.mark.parametrize(
    ("suffix", "install", "format_name"),
    [
        (".deb", "dpkg -i", "Debian"),
        (".rpm", "rpm -i --nodeps --nosignature", "RPM"),
    ],
)
def test_installs_each_format_in_the_architecture_image(
    tmp_path: Path, suffix: str, install: str, format_name: str
) -> None:
    """Install the package with the format's tool, then run the verifier.

    The architecture must select the image built for the package, or an x64
    image would run under an arm64 tag and quietly test the wrong thing. The
    RPM install skips dependency resolution because its image deliberately
    withholds `ninja-build`; the verifier reads the declared requirements
    instead. The driver must also name the package, image, and architecture it
    is about to use, because the release log otherwise shows two installs and
    six identical PASS lines with no way to tell which format produced them.
    """
    package = tmp_path / f"netsuke_0.1.0-1_arm64{suffix}"
    package.write_bytes(b"")
    image = "localhost/netsuke-package-validation:arm64"
    result, calls = _run_script(tmp_path, image, "arm64", str(package), "netsuke")
    assert result.returncode == 0, (
        f"installing {suffix} must succeed, got {result.returncode}: "
        f"{result.stdout}{result.stderr}"
    )
    for line in (
        f"Installing {format_name} package: {package.name}",
        f"  image: {image}",
        "  architecture: arm64",
    ):
        assert line in result.stdout, (
            f"the driver must print {line!r} before installing, got {result.stdout!r}"
        )
    assert len(calls) == 1, f"the script must run Podman once, got {calls!r}"
    call = calls[0]
    fragments = (
        "--arch arm64",
        f"--volume {tmp_path}:/packages:ro,z",
        image,
        install,
        "/usr/local/bin/verify-installed-package",
        package.name,
        "netsuke",
    )
    for fragment in fragments:
        assert fragment in call, (
            f"the Podman call must contain {fragment!r}, got {call!r}"
        )
    # The stub records the command without running it, so the fragments above
    # only prove both commands are present. The contract is install *then*
    # verify in one container: a swapped order would verify against a package
    # that is not installed.
    verifier = "/usr/local/bin/verify-installed-package"
    assert call.index(install) < call.index(verifier), (
        f"the package must be installed before the verifier runs, got {call!r}"
    )


def _run_executing_container(
    tmp_path: Path, suffix: str, install_status: int
) -> tuple[subprocess.CompletedProcess[str], list[str]]:
    """Run the script with a Podman stub that executes the container command.

    The recording stub in :func:`_run_script` cannot show whether a failed
    install stops the verifier, because it runs neither command. This stub
    rewrites the container paths onto ``tmp_path`` and executes the chain with
    ``dpkg``/``rpm`` and the verifier replaced by recording stubs, so the
    script's ``&&`` is exercised rather than merely inspected.

    Returns
    -------
    tuple[subprocess.CompletedProcess[str], list[str]]
        The completed process and the install and verifier calls it made.
    """
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "container.log"
    verifier = bin_dir / "verify-installed-package"
    _write_stub(
        bin_dir / "podman",
        _PODMAN_EXEC_STUB
        .replace("@LOG@", str(log))
        .replace("@PACKAGES@", str(tmp_path))
        .replace("@VERIFIER@", str(verifier)),
    )
    install_name = "dpkg" if suffix == ".deb" else "rpm"
    _write_stub(
        bin_dir / install_name,
        _INSTALL_STUB
        .replace("@LOG@", str(log))
        .replace("@NAME@", install_name)
        .replace("@STATUS@", str(install_status)),
    )
    _write_stub(verifier, _VERIFIER_STUB.replace("@LOG@", str(log)))
    package = tmp_path / f"netsuke_0.1.0-1_arm64{suffix}"
    package.write_bytes(b"")
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - the script under test is checked in.
        [
            "/bin/sh",
            str(SCRIPT),
            "localhost/image:arm64",
            "arm64",
            str(package),
            "netsuke",
        ],
        check=False,
        capture_output=True,
        text=True,
        env={"PATH": f"{bin_dir}:/usr/bin:/bin"},
    )
    calls = log.read_text(encoding="utf-8").splitlines() if log.exists() else []
    return result, calls


@pytest.mark.parametrize(
    ("suffix", "install_name"),
    [(".deb", "dpkg"), (".rpm", "rpm")],
)
@pytest.mark.parametrize(
    "install_status",
    [0, 1],
    ids=["success", "failure"],
)
def test_install_status_controls_whether_the_verifier_runs(
    tmp_path: Path,
    suffix: str,
    install_name: str,
    install_status: int,
) -> None:
    """Install, then verify only when the install succeeded.

    The recording stub proves the command text; this proves the chain it
    describes actually runs once the container executes it. A verifier that
    ran after a failed install could report success for a package that was
    never installed, which is the one outcome this lane exists to prevent, so
    a failed install must also fail the script.
    """
    result, calls = _run_executing_container(tmp_path, suffix, install_status)
    installed = install_status == 0
    expected = ["run", install_name, *(["verify"] if installed else [])]
    verbs = [line.split(maxsplit=1)[0] for line in calls]
    assert verbs == expected, (
        f"a {install_name} install returning {install_status} must run "
        f"{expected!r}, got {calls!r}"
    )
    assert (result.returncode == 0) is installed, (
        f"install status {install_status} must make the script "
        f"{'pass' if installed else 'fail'}, got {result.returncode}: "
        f"{result.stdout}{result.stderr}"
    )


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
    stub.write_text(f'#!/bin/sh\nprintf "%s\\n" "$*" >> "{log}"\n', encoding="utf-8")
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
    assert len(calls) == len(packages), (
        f"the step must install each package once, got {calls!r}"
    )
    for package, image in packages:
        matches = [call for call in calls if package.name in call]
        assert len(matches) == 1, (
            f"{package.name} must be installed exactly once, got {calls!r}"
        )
        for fragment in (INSTALL_SCRIPT, image, "arm64", "netsuke"):
            assert fragment in matches[0], (
                f"installing {package.name} must pass {fragment!r}, got {matches[0]!r}"
            )
    assert "Verified 1 .deb and 1 .rpm package(s) under emulation" in result.stdout, (
        "the step must close with a count of the packages it verified, got "
        f"{result.stdout!r}"
    )


def test_fails_when_the_package_is_absent(tmp_path: Path) -> None:
    """Fail rather than reporting a clean run for a package that is not there."""
    result, calls = _run_script(
        tmp_path,
        "localhost/image:arm64",
        "arm64",
        str(tmp_path / "absent.deb"),
        "netsuke",
    )
    assert result.returncode == 1, (
        f"a missing package must fail the script, got {result.returncode}"
    )
    assert "FAIL: no package at" in result.stderr, (
        f"the failure must name the missing package, got {result.stderr!r}"
    )
    assert calls == [], "a missing package must not reach Podman"


def test_fails_on_an_unsupported_package_format(tmp_path: Path) -> None:
    """Fail clearly rather than guessing an install command for another format."""
    package = tmp_path / "netsuke.tar.gz"
    package.write_bytes(b"")
    result, calls = _run_script(
        tmp_path, "localhost/image:arm64", "arm64", str(package), "netsuke"
    )
    assert result.returncode == 1, (
        f"an unsupported format must fail the script, got {result.returncode}"
    )
    assert "is neither a .deb nor a .rpm" in result.stderr, (
        f"the failure must name the unsupported format, got {result.stderr!r}"
    )
    assert calls == [], "an unsupported format must not reach Podman"


def test_rejects_missing_arguments(tmp_path: Path) -> None:
    """Require every argument instead of installing a package it cannot name."""
    result, calls = _run_script(tmp_path, "localhost/image:arm64")
    assert result.returncode == 64, (
        f"missing arguments must exit 64, got {result.returncode}: {result.stderr}"
    )
    assert "Usage:" in result.stderr, (
        f"the script must print its usage, got {result.stderr!r}"
    )
    assert calls == [], "missing arguments must not reach Podman"
