"""Drive the Linux package validator through a real process boundary.

The unit tests hold the argument vector the validator builds. These tests run
the validator as a process with relative tools on ``PATH``, so tool anchoring,
the private RPM working directory and the staged bytes are verified rather
than simulated.
"""

import hashlib
import json
import pathlib
import subprocess  # ruff: ignore[suspicious-subprocess-import] - process seam.
import sys
import textwrap
import typing as typ

import pytest
from linux_package_validation_fixtures import (
    DEBIAN_FIELDS,
    LICENCE_CONTENTS,
    RPM_PACKAGE_BYTES,
    RPM_TAGS,
    VALIDATOR_SCRIPT,
    expected_rpm_argv,
    write_package_inputs,
)

posix_only = pytest.mark.skipif(
    sys.platform == "win32", reason="the fake package tools need a POSIX PATH"
)

_DPKG_PROGRAM_TEMPLATE = textwrap.dedent(
    """\
    import io
    import json
    import os
    import pathlib
    import sys
    import tarfile

    argv = sys.argv
    with pathlib.Path(os.environ["PACKAGE_COMMAND_LOG"]).open(
        "a", encoding="utf-8"
    ) as stream:
        stream.write(json.dumps({"tool": "dpkg-deb", "argv": argv}) + "\\n")
    fields = __FIELDS__
    if "--field" in argv:
        print(fields.get(argv[-1], ""), end="")
    else:
        licence = __LICENCE__
        output = io.BytesIO()
        with tarfile.open(fileobj=output, mode="w") as archive:
            member = tarfile.TarInfo("./usr/share/doc/netsuke/copyright")
            member.size = len(licence)
            archive.addfile(member, io.BytesIO(licence))
        sys.stdout.buffer.write(output.getvalue())
    """
)

_RPM_PROGRAM_TEMPLATE = textwrap.dedent(
    """\
    import hashlib
    import json
    import os
    import pathlib
    import sys

    argv = sys.argv
    operand = pathlib.Path(argv[-1])
    with pathlib.Path(os.environ["PACKAGE_COMMAND_LOG"]).open(
        "a", encoding="utf-8"
    ) as stream:
        stream.write(
            json.dumps(
                {
                    "tool": "rpm",
                    "argv": argv,
                    "cwd": os.getcwd(),
                    "cwd_mode": os.stat(".").st_mode & 0o777,
                    "digest": hashlib.sha256(operand.read_bytes()).hexdigest(),
                    "mode": operand.stat().st_mode & 0o777,
                }
            )
            + "\\n"
        )
    tags = __TAGS__
    query = argv[argv.index("--queryformat") + 1]
    print(tags.get(query.removeprefix("%{").removesuffix("}"), ""), end="")
    """
)


def _write_fake_tool(
    bin_directory: pathlib.Path, name: str, program: str
) -> pathlib.Path:
    """Write one Python-backed fake package tool and make it executable."""
    tool = bin_directory / name
    tool.write_text(f"#!{sys.executable}\n{program}", encoding="utf-8")
    tool.chmod(0o755)
    return tool


def _write_package_tools(bin_directory: pathlib.Path) -> None:
    """Write the fake Debian and RPM tools used by the process test."""
    bin_directory.mkdir()
    _write_fake_tool(
        bin_directory,
        "dpkg-deb",
        _DPKG_PROGRAM_TEMPLATE.replace("__FIELDS__", repr(DEBIAN_FIELDS)).replace(
            "__LICENCE__", repr(LICENCE_CONTENTS)
        ),
    )
    _write_fake_tool(
        bin_directory,
        "rpm",
        _RPM_PROGRAM_TEMPLATE.replace("__TAGS__", repr(RPM_TAGS)),
    )


def _recorded_argv(record: dict[str, object]) -> list[str]:
    """Return one logged command's argv as a string list."""
    return typ.cast("list[str]", record["argv"])


def _assert_debian_process_calls(
    records: list[dict[str, object]], tmp_path: pathlib.Path
) -> None:
    """Hold the Debian process calls to unchanged tools and operands."""
    calls = [record for record in records if record["tool"] == "dpkg-deb"]
    dpkg_path = str((tmp_path / "bin" / "dpkg-deb").absolute())
    assert [_recorded_argv(call)[0] for call in calls] == [dpkg_path] * 4, (
        "Debian tools must stay anchored when RPM changes directory"
    )
    assert [_recorded_argv(call)[-1] for call in calls] == [
        "Maintainer",
        "Homepage",
        "Description",
        "dist/netsuke.deb",
    ], "Debian queries should keep their original relative operands"


def _assert_rpm_process_calls(
    records: list[dict[str, object]], tmp_path: pathlib.Path
) -> None:
    """Hold the RPM process calls to the hardened private-copy contract."""
    calls = [record for record in records if record["tool"] == "rpm"]
    rpm_path = str((tmp_path / "bin" / "rpm").absolute())
    assert len(calls) == 5, "the process should issue five RPM queries"
    for call, tag in zip(calls, list(RPM_TAGS), strict=True):
        assert _recorded_argv(call) == expected_rpm_argv(rpm_path, tag), (
            "the process must pass the hardened argv to RPM"
        )
        assert call["cwd_mode"] == 0o700, "the child cwd must be private"
        assert call["mode"] == 0o400, "the staged operand must be read-only"
        assert call["digest"] == hashlib.sha256(RPM_PACKAGE_BYTES).hexdigest(), (
            "RPM must read the original package digest from the staged copy"
        )
    private_directories = {typ.cast("str", call["cwd"]) for call in calls}
    assert len(private_directories) == 1, "one private cwd should serve every query"
    private_directory = pathlib.Path(private_directories.pop())
    assert private_directory != tmp_path.resolve(), (
        "the RPM cwd must not be the caller's working directory"
    )
    assert not private_directory.exists(), (
        "the child must remove its private directory before exit"
    )


def _run_validator_process(
    tmp_path: pathlib.Path, log_path: pathlib.Path
) -> subprocess.CompletedProcess[str]:
    """Run the validator with relative tools on ``PATH``."""
    return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed argument list, no shell.
        [
            sys.executable,
            str(VALIDATOR_SCRIPT),
            "--dist",
            "dist",
            "--manifest",
            "Cargo.toml",
            "--package-name",
            "netsuke",
            "--license-file",
            "LICENSE",
        ],
        cwd=tmp_path,
        env={"PATH": "bin", "PACKAGE_COMMAND_LOG": str(log_path)},
        capture_output=True,
        text=True,
        check=False,
        timeout=120,
    )


@posix_only
def test_main_runs_rpm_against_a_private_copy_in_a_real_process(
    tmp_path: pathlib.Path,
) -> None:
    """Run the validator with relative tools on PATH and a private RPM cwd."""
    bin_directory = tmp_path / "bin"
    _write_package_tools(bin_directory)
    write_package_inputs(tmp_path)
    log_path = tmp_path / "package-commands.jsonl"

    result = _run_validator_process(tmp_path, log_path)

    assert result.returncode == 0, f"the validator should pass: {result.stderr}"
    assert result.stdout == "ok: Debian and RPM package metadata match Cargo.toml\n", (
        "the validator should print its success status"
    )
    records = [json.loads(line) for line in log_path.read_text().splitlines()]
    _assert_debian_process_calls(records, tmp_path)
    _assert_rpm_process_calls(records, tmp_path)


@posix_only
def test_main_invokes_the_symlink_name_discovered_on_path(
    tmp_path: pathlib.Path,
) -> None:
    """Keep the invoked symlink name in argv[0] rather than its target."""
    bin_directory = tmp_path / "bin"
    _write_package_tools(bin_directory)
    (bin_directory / "rpm").unlink()
    launcher = _write_fake_tool(
        bin_directory,
        "rpm-launcher",
        _RPM_PROGRAM_TEMPLATE.replace("__TAGS__", repr(RPM_TAGS)),
    )
    (bin_directory / "rpm").symlink_to(launcher.name)
    write_package_inputs(tmp_path)
    log_path = tmp_path / "package-commands.jsonl"

    result = _run_validator_process(tmp_path, log_path)

    assert result.returncode == 0, f"the validator should pass: {result.stderr}"
    records = [json.loads(line) for line in log_path.read_text().splitlines()]
    rpm_calls = [record for record in records if record["tool"] == "rpm"]
    assert rpm_calls, "the symlinked rpm should be invoked"
    invoked = _recorded_argv(rpm_calls[0])[0]
    assert invoked == str((bin_directory / "rpm").absolute()), (
        "argv[0] must keep the symlink name PATH supplied"
    )
    assert invoked != str(launcher.absolute()), (
        "argv[0] must not resolve the launcher target"
    )
