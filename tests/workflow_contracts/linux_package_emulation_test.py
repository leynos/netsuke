"""Contract tests for emulated package installation.

The shared `validate-linux-packages` action skips both its sandbox install and
its architecture check when the package architecture differs from the runner's.
That is the arm64 lane on an x64 release runner, so the workflow's emulation
step and `install-emulated-package.sh` install and verify the packages the
action would have skipped.

These tests hold the driver script to the job: choose the install command from
the package format, run it in the architecture-tagged image that was built for
the package, and fail loudly rather than passing vacuously. A failing install
must also stop the verifier from running, so a broken package cannot be
reported as verified. The workflow step's own both-formats and image-selection
contracts live in `linux_package_emulation_step_test.py`. Run via
`make test-workflow-contracts`.
"""

import subprocess  # ruff: ignore[suspicious-subprocess-import] - the script under test is checked in.
import typing as typ

import pytest
from workflow_loading import REPO_ROOT

if typ.TYPE_CHECKING:
    from pathlib import Path

SCRIPT = REPO_ROOT / ".github" / "package-validation" / "install-emulated-package.sh"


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
[ "$NETSUKE_VERIFY_FISH_DISCOVERY" = 1 ] || exit 9
printf 'verify %s\\n' "$*" >> "@LOG@"
"""


def _write_stub(path: Path, content: str) -> None:
    """Write an executable stub script to ``path``."""
    path.write_text(content, encoding="utf-8")
    path.chmod(0o755)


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
        f'#!/bin/sh\nprintf "podman-run\\n"\nprintf "%s\\n" "$*" >> "{log}"\n',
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
    header_lines = (
        f"Installing {format_name} package: {package.name}",
        f"  image: {image}",
        "  architecture: arm64",
    )
    header_positions = [result.stdout.find(line) for line in header_lines]
    install_position = result.stdout.find("podman-run")
    assert -1 not in header_positions, (
        f"the driver must print the package header, got {result.stdout!r}"
    )
    assert install_position >= 0, (
        f"the driver must invoke Podman, got {result.stdout!r}"
    )
    assert max(header_positions) < install_position, (
        "the driver must print the package, image, and architecture header "
        f"before installing, got {result.stdout!r}"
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
