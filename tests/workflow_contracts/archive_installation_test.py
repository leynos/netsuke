"""Exercise completion archive extraction, mutations, and real binstall installs.

The tiny executable and shell scripts are fixtures for the checker itself.
Release qualification runs the same adapter against the built release archive.
"""

import hashlib
import io
import os
import shutil
import tarfile
import tempfile
import typing as typ
from pathlib import Path
from unittest import mock

import pytest
import verify_completion_archive
from composite_action_execution import run_shell, write_stub
from hypothesis import example, given, settings
from hypothesis import strategies as st
from package_completions import COMPLETIONS
from verify_completion_archive import (
    ELVISH_IMPORT,
    exercise_elvish,
    install_binstall,
    unpack_archive,
)
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
)

if typ.TYPE_CHECKING:
    import collections.abc as cabc
    import contextlib


def _stub_install(installed: Path) -> contextlib.AbstractContextManager[mock.MagicMock]:
    """Return a scoped patch making the binstall step yield ``installed``."""
    return mock.patch.object(
        verify_completion_archive, "install_binstall", return_value=installed
    )


def _archive(
    directory: Path,
    members: cabc.Mapping[str, bytes],
    *,
    link: bool = False,
    duplicate: bool = False,
) -> Path:
    """Write a fixture archive and matching checksum."""
    archive = directory / "netsuke-build-0.1.0-x86_64-unknown-linux-gnu.tar.gz"
    with tarfile.open(archive, "w:gz") as package:
        entries = list(members.items())
        if duplicate:
            entries.append(entries[0])
        for name, data in entries:
            entry = tarfile.TarInfo(name)
            entry.size = len(data)
            entry.mode = 0o755
            if link and name == entries[-1][0]:
                entry.type = tarfile.SYMTYPE
                entry.linkname = "netsuke"
                package.addfile(entry)
            else:
                package.addfile(entry, io.BytesIO(data))
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(
        f"{digest}  {archive.name}\n", encoding="utf-8"
    )
    return archive


@pytest.fixture
def payload() -> dict[str, bytes]:
    """Return all six members the supported archive must deliver."""
    return {
        "netsuke": b"#!/bin/sh\necho netsuke 0.1.0\n",
        **dict.fromkeys(COMPLETIONS, b"completion\n"),
    }


def test_unpack_delivers_complete_payload(
    tmp_path: Path, payload: dict[str, bytes]
) -> None:
    """Recover exactly the bytes that the archive delivers to a standalone user."""
    archive = _archive(tmp_path, payload)
    binary = unpack_archive(archive, tmp_path / "out", "netsuke")
    for name, data in payload.items():
        assert (binary.parent / name).read_bytes() == data, f"Wrong extracted {name}"


@pytest.mark.parametrize("missing", ["netsuke", *COMPLETIONS])
def test_missing_payload_fails(
    tmp_path: Path, payload: dict[str, bytes], missing: str
) -> None:
    """Reject each omitted affordance even when its mutated checksum is valid."""
    del payload[missing]
    archive = _archive(tmp_path, payload)
    with pytest.raises(ValueError, match=missing):
        unpack_archive(archive, tmp_path / "out", "netsuke")
    assert not (tmp_path / "out").exists(), (
        "Refused archives must leave no partial output"
    )


@pytest.mark.parametrize("empty", ["netsuke", *COMPLETIONS])
def test_empty_payload_fails(
    tmp_path: Path, payload: dict[str, bytes], empty: str
) -> None:
    """Reject empty affordances that still have their expected filename."""
    payload[empty] = b""
    archive = _archive(tmp_path, payload)
    with pytest.raises(ValueError, match=empty):
        unpack_archive(archive, tmp_path / "out", "netsuke")


def test_sidecar_must_describe_archive(
    tmp_path: Path, payload: dict[str, bytes]
) -> None:
    """Refuse the archive when its advertised digest was not updated."""
    archive = _archive(tmp_path, payload)
    archive.write_bytes(archive.read_bytes() + b"mutation")
    with pytest.raises(ValueError, match="sidecar"):
        unpack_archive(archive, tmp_path / "out", "netsuke")


def test_real_binstall_selects_packaged_binary(
    tmp_path: Path, payload: dict[str, bytes]
) -> None:
    """Install the served candidate with binstall and verify its selected bytes."""
    if shutil.which("cargo-binstall") is None:
        pytest.skip("cargo-binstall is unavailable outside the packaging lane")
    manifest = tmp_path / "Cargo.toml"
    manifest.write_text(
        """[package]
name = "netsuke-build"
version = "0.1.0"
edition = "2024"
[[bin]]
name = "netsuke"
path = "main.rs"
[package.metadata.binstall]
pkg-url = "https://invalid.example/{name}-{version}-{target}.tar.gz"
bin-dir = "{bin}{binary-ext}"
pkg-fmt = "tgz"
""",
        encoding="utf-8",
    )
    archive = _archive(tmp_path, payload)
    installed = install_binstall(
        archive, tmp_path / "installed", "x86_64-unknown-linux-gnu", manifest
    )
    assert installed.read_bytes() == payload["netsuke"], (
        "binstall must install the candidate bytes"
    )


@pytest.mark.parametrize(
    ("target", "flags"),
    [
        ("x86_64-unknown-linux-gnu", ["--native"]),
        ("aarch64-unknown-linux-gnu", []),
        ("x86_64-apple-darwin", ["--native"]),
        ("aarch64-apple-darwin", ["--native"]),
        ("x86_64-pc-windows-msvc", ["--native"]),
        ("aarch64-pc-windows-msvc", []),
    ],
)
def test_packaging_runs_final_archive_installation(
    tmp_path: Path, target: str, flags: list[str]
) -> None:
    """Tie the executable checker to the final archived output and guide route."""
    steps = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
    check = named_step(
        steps, "Verify standalone archive and cargo-binstall installation"
    )
    env = require_mapping(check["env"], "archive check environment")
    assert env["ARCHIVE"] == "${{ steps.stage.outputs['binstall-archive-path'] }}", (
        "Check the built archive"
    )
    assert steps.index(check) > steps.index(
        named_step(steps, "Include shell completions in the standalone archive")
    ), "Test final archive bytes"
    assert steps.index(check) < steps.index(
        named_step(steps, "Record producer provenance")
    ), "Only record archives that installed"
    assert "if" not in check, "validation must be unconditional"
    assert "continue-on-error" not in check, (
        "every producer must pass the installation check"
    )
    assert env["TARGET"] == "${{ inputs.target }}", "verify the producer target"
    write_stub(tmp_path / "uv", '#!/bin/sh\nprintf "%s\\n" "$@" > calls\nexit 17\n')
    script = tmp_path / "install.sh"
    script.write_text(str(check["run"]), encoding="utf-8")
    result = run_shell(
        tmp_path,
        script,
        {
            "PATH": f"{tmp_path}:{os.defpath}",
            "ARCHIVE": "release candidate.tar.gz",
            "TARGET": target,
            "UV_PYTHON": "3.14",
        },
    )
    assert result.returncode == 17, f"checker failure did not stop the job: {result}"
    args = (tmp_path / "calls").read_text(encoding="utf-8").splitlines()
    assert args[:4] == ["run", "--script", "--python", "3.14"], "wrong uv invocation"
    assert args[4] == "scripts/verify_completion_archive.py", "wrong archive checker"
    assert args[5:7] == ["--archive", "release candidate.tar.gz"], "wrong archive"
    assert args[7:9] == ["--target", target], "wrong producer target"
    assert args[9:11] == ["--manifest", "Cargo.toml"], "wrong binstall manifest"
    assert args[11:] == flags, f"wrong native execution policy for {target}"
    assert f"`{ELVISH_IMPORT}`" in (REPO_ROOT / "docs/users-guide.md").read_text(
        encoding="utf-8"
    ), "Guide must teach the tested Elvish route"


@pytest.mark.parametrize("broken", [False, True])
def test_elvish_requires_a_working_completer(tmp_path: Path, *, broken: bool) -> None:
    """Reject a script that loads without registering useful completion."""
    if shutil.which("elvish") is None or shutil.which("script") is None:
        pytest.skip("Elvish and a terminal recorder are required")
    completion = tmp_path / "completions/elvish/netsuke.elv"
    completion.parent.mkdir(parents=True)
    completion.write_text(
        "set edit:completion:arg-completer[netsuke] = {|@words| "
        + ("" if broken else "edit:complex-candidate build")
        + " }\n",
        encoding="utf-8",
    )
    if broken:
        with pytest.raises(RuntimeError, match="installation check failed"):
            exercise_elvish(tmp_path, REPO_ROOT / "docs/users-guide.md")
    else:
        exercise_elvish(tmp_path, REPO_ROOT / "docs/users-guide.md")


def test_unexpected_member_prevents_extraction(
    tmp_path: Path, payload: dict[str, bytes]
) -> None:
    """Reject an additional entry even when all required files are present."""
    payload["extra.txt"] = b"unexpected"
    archive = _archive(tmp_path, payload)
    with pytest.raises(ValueError, match=r"unexpected.*extra\.txt"):
        unpack_archive(archive, tmp_path / "out", "netsuke")
    assert not (tmp_path / "out").exists(), "unexpected files must prevent extraction"


def test_duplicate_member_prevents_extraction(
    tmp_path: Path, payload: dict[str, bytes]
) -> None:
    """Reject a repeated name even when the set of names stays unchanged."""
    archive = _archive(tmp_path, payload, duplicate=True)
    with pytest.raises(ValueError, match="netsuke-build"):
        unpack_archive(archive, tmp_path / "out", "netsuke")
    assert not (tmp_path / "out").exists(), "duplicate names must prevent extraction"


def test_archive_rejects_non_regular_member(
    tmp_path: Path, payload: dict[str, bytes]
) -> None:
    """Set a positive link size so the empty-file guard cannot mask the type check."""
    archive = _archive(tmp_path, payload, link=True)
    with tarfile.open(archive, "r:gz") as package:
        member = package.getmembers()[-1]
        assert member.issym(), "the final entry must be a symbolic link"
        assert member.size > 0, "the link must pass the size check"
    with pytest.raises(ValueError, match="invalid payload"):
        unpack_archive(archive, tmp_path / "out", "netsuke")


# Keep real tarball round trips small while spanning both independent budgets.
_MEMBER_LIMIT = 16
_TOTAL_LIMIT = 32


# Each case writes and extracts a real tarball. Shared filesystem latency
# is independent of the byte limits under test.
@settings(deadline=None)
@given(sizes=st.lists(st.integers(0, _MEMBER_LIMIT + 1), min_size=6, max_size=6))
@example(sizes=[1] * 6)
@example(sizes=[0, 1, 1, 1, 1, 1])
@example(sizes=[16, 1, 1, 1, 1, 1])
@example(sizes=[17, 1, 1, 1, 1, 1])
@example(sizes=[16, 12, 1, 1, 1, 1])
@example(sizes=[16, 13, 1, 1, 1, 1])
def test_archive_size_budgets(sizes: list[int]) -> None:
    """Accept exactly the inclusive size bounds for each member and their sum."""
    with (
        tempfile.TemporaryDirectory() as temporary,
        pytest.MonkeyPatch.context() as patch,
    ):
        patch.setattr(verify_completion_archive, "MAX_MEMBER_BYTES", _MEMBER_LIMIT)
        patch.setattr(verify_completion_archive, "MAX_TOTAL_BYTES", _TOTAL_LIMIT)
        directory = Path(temporary)
        payload = {
            name: bytes(size)
            for name, size in zip(("netsuke", *COMPLETIONS), sizes, strict=True)
        }
        archive = _archive(directory, payload)
        output = directory / "out"
        if sum(sizes) > _TOTAL_LIMIT:
            reason = "payload byte budget"
        elif min(sizes) < 1 or max(sizes) > _MEMBER_LIMIT:
            reason = "invalid payload"
        else:
            unpack_archive(archive, output, "netsuke")
            for name, expected in payload.items():
                assert (output / name).read_bytes() == expected, (
                    f"wrong bytes for {name}"
                )
            return
        with pytest.raises(ValueError, match=reason) as failure:
            unpack_archive(archive, output, "netsuke")
        assert archive.name in str(failure.value), "rejection must name the archive"
        assert not output.exists(), "oversized archives must leave no output"


@pytest.mark.parametrize("changed", [False, True])
def test_archive_install_requires_identical_binary(
    tmp_path: Path,
    payload: dict[str, bytes],
    *,
    changed: bool,
) -> None:
    """Compare installed bytes with the real unpacked member before qualification."""
    archive = _archive(tmp_path, payload)
    installed = tmp_path / "installed"
    installed.write_bytes(payload["netsuke"] + (b"#" if changed else b""))

    def verify() -> None:
        """Run the non-native check to isolate the digest requirement."""
        verify_completion_archive.main(
            archive=archive,
            target="aarch64-unknown-linux-gnu",
            manifest=REPO_ROOT / "Cargo.toml",
        )

    with _stub_install(installed):
        if changed:
            with pytest.raises(ValueError, match="installed different binary bytes"):
                verify()
        else:
            verify()


@pytest.mark.skipif(os.name == "nt", reason="the recording stub uses /bin/sh")
@pytest.mark.parametrize("status", [0, 1])
def test_native_archive_check_runs_both_binaries(
    tmp_path: Path,
    payload: dict[str, bytes],
    status: int,
) -> None:
    """Run `--version` on both qualified binaries and propagate its failure."""
    log = tmp_path / "calls.log"
    # The log path lives in the stub's bytes, so both copies stay identical
    # and the digest check still passes before the native branch runs.
    payload["netsuke"] = (
        f"#!/bin/sh\nprintf '%s %s\\n' \"$0\" \"$*\" >> '{log}'\nexit {status}\n"
    ).encode()
    archive = _archive(tmp_path, payload)
    installed = tmp_path / "installed"
    installed.write_bytes(payload["netsuke"])
    installed.chmod(0o755)

    def verify() -> None:
        """Run the native check against the stubbed installation."""
        verify_completion_archive.main(
            archive=archive,
            target="aarch64-unknown-linux-gnu",
            manifest=REPO_ROOT / "Cargo.toml",
            native=True,
        )

    with _stub_install(installed):
        if status:
            with pytest.raises(RuntimeError, match="failed with 1"):
                verify()
        else:
            verify()
    calls = log.read_text(encoding="utf-8").splitlines()
    expected = 1 if status else 2
    assert len(calls) == expected, f"expected {expected} --version runs, got {calls}"
    assert calls[0].endswith("/standalone/netsuke --version"), (
        f"the standalone binary must run first with --version: {calls}"
    )
    if not status:
        assert calls[1] == f"{installed} --version", (
            f"the installed binary must receive --version: {calls}"
        )
