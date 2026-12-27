"""Exercise Debian copyright budgets through the validator's process boundary."""

import io
import os
import pathlib
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - integration fixture.
import sys
import tarfile

import debian_fsys_archive as limits
import pytest
import validate_linux_package_metadata as validator
from linux_package_validation_errors import PackageValidationError
from linux_package_validation_fixtures import (
    DEBIAN_FIELDS,
    LICENCE_CONTENTS,
    FakePackageCommands,
    prepare_inputs,
    rpm_queries,
)

pytestmark = pytest.mark.skipif(os.name != "posix", reason="POSIX package tools")
_COPYRIGHT = "./usr/share/doc/netsuke/copyright"


def _archive(*, duplicate: bool = False, directory: bool = False) -> bytes:
    """Create a two-member archive with an optional equivalent third name."""
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w") as archive:
        archive.addfile(tarfile.TarInfo("other"))
        member = tarfile.TarInfo(_COPYRIGHT)
        if directory:
            member.type = tarfile.DIRTYPE
        else:
            member.size = len(LICENCE_CONTENTS)
        archive.addfile(member, io.BytesIO(LICENCE_CONTENTS))
        if duplicate:
            archive.addfile(tarfile.TarInfo("usr//share/doc/./netsuke/copyright"))
    return data.getvalue()


def _producer(root: pathlib.Path, body: str) -> pathlib.Path:
    """Make a real producer record its PID before the caller's bounded scenario."""
    tool = root / "dpkg-deb"
    tool.write_text(
        f"#!{sys.executable}\n"
        "import os, signal, sys, time\n"
        "from pathlib import Path\n"
        "root = Path(__file__).parent\n"
        "signal.alarm(8)\n"
        "assert sys.argv[1] == '--fsys-tarfile'\n"
        "(root / 'pid').write_text(str(os.getpid()))\n" + body,
        encoding="utf-8",
    )
    tool.chmod(0o700)
    return tool


def _run(
    root: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    tool: pathlib.Path,
) -> int:
    """Send only the archive query to the real tool and check RPM accumulation."""
    _, _, _, arguments = prepare_inputs(root, monkeypatch)
    monkeypatch.setattr(
        shutil, "which", lambda name: str(tool) if name == "dpkg-deb" else name
    )
    runner = FakePackageCommands()
    status = validator.main(arguments, runner=runner)
    assert len(rpm_queries(runner)) == 5, "Debian failures must not skip RPM checks"
    pid = int((root / "pid").read_text(encoding="utf-8"))
    with pytest.raises(ChildProcessError):
        os.waitpid(pid, os.WNOHANG)
    return status


def test_refusal_stops_producer(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Reject trailing output after tar EOF and stop the child before completion."""
    archive = _archive()
    (tmp_path / "data").write_bytes(archive)
    tool = _producer(
        tmp_path,
        "sys.stdout.buffer.write((root / 'data').read_bytes())\n"
        "for _ in range(128):\n"
        "    sys.stdout.buffer.write(bytes(65536))\n"
        "sys.stdout.flush()\n"
        "(root / 'completed').touch()\n",
    )
    monkeypatch.setattr(limits, "MAX_ARCHIVE_BYTES", len(archive))
    assert _run(tmp_path, monkeypatch, tool) == 1, "expanded stream must be bounded"
    assert "expanded bytes" in capsys.readouterr().err, "limit must win over child exit"
    assert not (tmp_path / "completed").exists(), "producer wrote all trailing data"


@pytest.mark.parametrize(
    "scenario",
    [
        ("exact", ""),
        ("members", "archive members"),
        ("copyright", "copyright bytes"),
        ("duplicate", "actual 2 members"),
        ("directory", "non-regular"),
        ("malformed", "invalid package file list"),
        ("failed", "failed with status 3: bbb"),
        ("timeout", "timed out"),
    ],
)
def test_archive_contract(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    scenario: tuple[str, str],
) -> None:
    """Exercise size, count, status and non-regular member precedence."""
    kind, expected = scenario
    archive = _archive(
        duplicate=kind == "duplicate", directory=kind in {"duplicate", "directory"}
    )
    if kind in {"malformed", "failed"}:
        archive = b"malformed"
    (tmp_path / "data").write_bytes(archive)
    monkeypatch.setattr(limits, "MAX_ARCHIVE_BYTES", len(archive))
    monkeypatch.setattr(
        limits, "MAX_MEMBERS", {"members": 1, "duplicate": 4}.get(kind, 2)
    )
    monkeypatch.setattr(
        limits, "MAX_COPYRIGHT_BYTES", len(LICENCE_CONTENTS) - (kind == "copyright")
    )
    body = "sys.stdout.buffer.write((root / 'data').read_bytes())\n"
    if kind == "failed":
        body += "sys.stderr.write('b' * 200000)\nsys.exit(3)\n"
    if kind == "timeout":
        monkeypatch.setattr(validator, "INSPECTION_SECONDS", 1)
        body += "sys.stdout.flush()\ntime.sleep(6)\n"
    status = _run(tmp_path, monkeypatch, _producer(tmp_path, body))
    assert status == bool(expected), f"unexpected status for {kind}"
    error = capsys.readouterr().err
    assert expected in error, f"wrong diagnostic for {kind}: {error[:200]}"
    assert len(error) < 66000, "standard error must be capped"


@pytest.mark.skipif(shutil.which("dpkg-deb") is None, reason="dpkg-deb is absent")
@pytest.mark.parametrize("scenario", ["valid", "mismatch", "oversized"])
def test_real_debian_package(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    scenario: str,
) -> None:
    """Compare a real compressed package with the repository licence."""
    command = shutil.which("dpkg-deb")
    assert command is not None, "dpkg-deb disappeared"
    package = tmp_path / "package"
    control = package / "DEBIAN" / "control"
    control.parent.mkdir(parents=True)
    control.write_text(
        "Package: netsuke\nVersion: 1.0\nArchitecture: all\n"
        + "".join(f"{key}: {value}\n" for key, value in DEBIAN_FIELDS.items()),
        encoding="utf-8",
    )
    copyright_file = package / _COPYRIGHT
    copyright_file.parent.mkdir(parents=True)
    copyright_file.write_bytes(b"wrong" if scenario == "mismatch" else LICENCE_CONTENTS)
    (package / "padding").write_bytes(bytes(128 * 1024))
    dist, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    monkeypatch.setattr(
        shutil, "which", lambda name: command if name == "dpkg-deb" else name
    )
    subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - trusted package tool.
        [command, "--build", str(package), str(dist / "netsuke.deb")],
        check=True,
        timeout=10,
    )
    if scenario == "oversized":
        monkeypatch.setattr(limits, "MAX_ARCHIVE_BYTES", 32768)
    status = validator.main(arguments, runner=FakePackageCommands())
    captured = capsys.readouterr()
    assert status == (scenario != "valid"), f"incorrect status for {scenario}"
    if scenario == "valid":
        assert "ok:" in captured.out, "matching Debian package should pass"
    else:
        diagnostic = "sha256:" if scenario == "mismatch" else "expanded bytes"
        assert diagnostic in captured.err, "wrong failure from dpkg-deb"


@pytest.mark.parametrize("kind", ["header", "copyright", "expanded"])
def test_one_past_limit(monkeypatch: pytest.MonkeyPatch, kind: str) -> None:
    """Verify byte probes and reject a declared oversize without a data read."""
    member = tarfile.TarInfo(_COPYRIGHT)
    member.size = limits.MAX_COPYRIGHT_BYTES + 1
    member.type = tarfile.GNUTYPE_LONGNAME if kind == "header" else tarfile.REGTYPE
    data = member.tobuf()
    expected = len(data)
    if kind == "copyright":
        data += bytes(4096)
    if kind == "header":
        data += bytes(member.size)
        expected = 1024 * 1024 + 1
    if kind == "expanded":
        monkeypatch.setattr(limits, "MAX_ARCHIVE_BYTES", 100)
        expected = 101
    source = io.BytesIO(data)
    with pytest.raises(PackageValidationError, match=f"{kind} bytes"):
        limits.scan(source, "netsuke.deb", pathlib.PurePosixPath(_COPYRIGHT))
    assert source.tell() == expected, "scanner read past the first refusal"
