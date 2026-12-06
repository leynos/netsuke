"""Exercise the real RPM executable across the validator's hardened boundary.

These tests are optional: they run only where ``rpm`` is installed, and the
fixture-package check additionally needs ``rpmbuild``. They verify that the
hardened argv is accepted, that manifest and pathname macro syntax never reach
the executable, and that known tags come back through the private copy.
"""

import os
import pathlib
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - real-tool seam.
import typing as typ

import pytest
from linux_package_validation_fixtures import (
    RPM_LEAD_MAGIC,
    load_inspector,
    load_rpm_copy,
    load_validator,
)

if typ.TYPE_CHECKING:
    import collections.abc as cabc


def _absolute_tool(name: str) -> str | None:
    """Return the absolute path of ``name`` on ``PATH``, or ``None``."""
    if command := shutil.which(name):
        return str(pathlib.Path(command).absolute())
    return None


RPM_TOOL = _absolute_tool("rpm")
RPMBUILD_TOOL = _absolute_tool("rpmbuild")
requires_real_rpm = pytest.mark.skipif(
    RPM_TOOL is None, reason="the real-RPM regression checks need the rpm executable"
)


def _real_runner(
    env: dict[str, str] | None = None,
) -> cabc.Callable[..., subprocess.CompletedProcess[bytes]]:
    """Run one real package query with a bounded timeout."""

    def run(
        argv: list[str],
        *,
        capture_output: bool = True,
        check: bool = False,
        cwd: pathlib.Path | None = None,
    ) -> subprocess.CompletedProcess[bytes]:
        """Run one query with the bounded timeout."""
        return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed argument list, no shell.
            argv,
            capture_output=capture_output,
            check=check,
            cwd=cwd,
            timeout=60,
            env=env,
        )

    return run


@requires_real_rpm
def test_real_rpm_does_not_execute_macro_syntax_from_a_manifest_operand(
    tmp_path: pathlib.Path,
) -> None:
    """Refuse manifest content without executing its macro syntax."""
    module = load_rpm_copy()
    inspector_module = load_inspector()
    rpm_tool = RPM_TOOL
    assert rpm_tool is not None, "the skip marker guarantees the rpm executable"
    private_directory = tmp_path / "private"
    private_directory.mkdir(mode=0o700)
    canary = tmp_path / "manifest-canary"
    environment = {**os.environ, "RPM_CANARY": str(canary)}
    manifest = private_directory / "package.rpm"
    manifest.write_text('%(touch${IFS}"$RPM_CANARY")\n', encoding="utf-8")
    inspector = inspector_module.PackageInspector(
        rpm_tool, manifest, _real_runner(environment), private_directory
    )

    with pytest.raises(module.PackageValidationError) as excinfo:
        module.read_rpm_tag(inspector, "NAME")

    assert not canary.exists(), "rpm must not execute manifest macro syntax"
    message = str(excinfo.value).lower()
    assert "unknown option" not in message, "--nomanifest must be accepted"
    assert "unrecognized option" not in message, "the -- terminator must be accepted"


def _query_staged_macro_source(
    rpm_tool: str,
    source: pathlib.Path,
    tmp_path: pathlib.Path,
    canary: pathlib.Path,
) -> tuple[pathlib.Path, list[tuple[list[str], pathlib.Path | None]]]:
    """Stage ``source`` and record one real query's argv and child directory."""
    rpm_copy = load_rpm_copy()
    calls: list[tuple[list[str], pathlib.Path | None]] = []
    environment = {**os.environ, "HOME": str(tmp_path), "RPM_CANARY": str(canary)}

    def recording_runner(
        argv: list[str],
        *,
        capture_output: bool = True,
        check: bool = False,
        cwd: pathlib.Path | None = None,
    ) -> subprocess.CompletedProcess[bytes]:
        """Record the real query's argv and child directory before running it."""
        calls.append((list(argv), cwd))
        return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed argument list, no shell.
            argv,
            capture_output=capture_output,
            check=check,
            cwd=cwd,
            timeout=60,
            env=environment,
        )

    with rpm_copy.staged_rpm_copy(source) as private_directory:
        inspector = load_inspector().PackageInspector(
            rpm_tool, source, recording_runner, private_directory
        )
        with pytest.raises(rpm_copy.PackageValidationError):
            rpm_copy.read_rpm_tag(inspector, "NAME")
    return private_directory, calls


@requires_real_rpm
def test_real_rpm_stages_macro_named_sources_behind_a_clean_operand(
    tmp_path: pathlib.Path,
) -> None:
    """Keep a macro-named source path out of the real RPM argument vector."""
    rpm_tool = RPM_TOOL
    assert rpm_tool is not None, "the skip marker guarantees the rpm executable"
    canary = tmp_path / "staging-canary"
    macro_parent = tmp_path / '%(touch${IFS}"$RPM_CANARY")'
    macro_parent.mkdir()
    source = macro_parent / "netsuke.rpm"
    source.write_bytes(RPM_LEAD_MAGIC + b"not a real package")

    private_directory, calls = _query_staged_macro_source(
        rpm_tool, source, tmp_path, canary
    )

    assert not canary.exists(), "the macro-named source path must never reach rpm"
    assert calls, "the query should reach the real rpm"
    argv, cwd = calls[0]
    assert argv[-1] == "./package.rpm", "rpm must receive only the fixed operand"
    assert cwd is not None, "rpm must run with an explicit child directory"
    assert private_directory == cwd, "rpm must run in the private staging directory"
    assert str(macro_parent) not in " ".join(argv), (
        "the macro-named parent must stay out of the RPM argv"
    )


_FIXTURE_DESCRIPTION = "Fixture description."


def _build_fixture_rpm(tmp_path: pathlib.Path, rpmbuild: str) -> pathlib.Path:
    """Build one noarch fixture RPM with known tags and return its path."""
    top_directory = tmp_path / "rpmbuild"
    (top_directory / "SPECS").mkdir(parents=True)
    spec = top_directory / "SPECS" / "fixture.spec"
    spec.write_text(
        "Name: netsuke-fixture\n"
        "Version: 1.0.0\n"
        "Release: 1\n"
        f"Summary: {_FIXTURE_DESCRIPTION}\n"
        "License: Apache-2.0\n"
        "Packager: Fixture Maintainer <fixture@example.test>\n"
        "URL: https://fixture.example.test\n"
        "BuildArch: noarch\n"
        "%description\n"
        f"{_FIXTURE_DESCRIPTION}\n"
        "%files\n",
        encoding="utf-8",
    )
    build = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed argument list, no shell.
        [
            str(pathlib.Path(rpmbuild).resolve()),
            "-bb",
            "--define",
            f"_topdir {top_directory}",
            str(spec),
        ],
        env={**os.environ, "HOME": str(tmp_path)},
        capture_output=True,
        text=True,
        check=False,
        timeout=180,
    )
    assert build.returncode == 0, f"the fixture RPM should build: {build.stderr}"
    built = list((top_directory / "RPMS").rglob("*.rpm"))
    assert len(built) == 1, "the fixture build should produce exactly one RPM"
    return built[0]


@requires_real_rpm
@pytest.mark.skipif(
    RPMBUILD_TOOL is None, reason="building a fixture RPM needs the rpmbuild executable"
)
def test_real_rpm_reports_known_tags_from_a_built_package(
    tmp_path: pathlib.Path,
) -> None:
    """Read known tags from a built package through the hardened argv."""
    validator = load_validator()
    module = load_rpm_copy()
    inspector_module = load_inspector()
    rpm_tool = RPM_TOOL
    assert rpm_tool is not None, "the skip marker guarantees the rpm executable"
    rpmbuild = RPMBUILD_TOOL
    assert rpmbuild is not None, "the skip marker guarantees the rpmbuild executable"
    built = _build_fixture_rpm(tmp_path, rpmbuild)
    metadata = {
        "maintainer": "Fixture Maintainer <fixture@example.test>",
        "homepage": "https://fixture.example.test",
        "license": "Apache-2.0",
        "description": _FIXTURE_DESCRIPTION,
    }

    with module.staged_rpm_copy(built) as private_directory:
        inspector = inspector_module.PackageInspector(
            rpm_tool, built, _real_runner(), private_directory
        )
        errors = validator._validate_rpm(inspector, metadata)

    assert errors == [], f"the built package tags should match: {errors}"
