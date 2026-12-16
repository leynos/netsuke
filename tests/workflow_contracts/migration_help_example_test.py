"""Execute the migration guide's PowerShell help import against a fixture.

The migration guide teaches the same MSI import the users' guide documents. The
documentation loader ties the two published bodies together, and a fragment
check pins the steps, but neither runs the example: both guide copies could
comment out `Import-Module` and still pass. This module executes the published
migration fence verbatim against an MSI-layout fixture and asserts it imports
the module and registers the native completer.

The example resolves its directory from `$env:ProgramFiles`/`$env:ProgramW6432`,
so the fixture is installed there by spawning `pwsh` as a child with those
variables pointed at the fixture directory. That is the only environment
mutation, and it is confined to the child process, which the repository's
environment-injection rule permits.

PowerShell is only guaranteed on the Windows lane that installs it, so the test
skips on a host without `pwsh`; `NETSUKE_REQUIRE_PWSH=1` turns that skip into a
failure, as the MSI module probe does.

Run via ``make test-workflow-contracts`` and the ``windows-msi-upgrade`` job.
"""

import os
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - execute a trusted guide fence.
import typing as typ

import pytest
from workflow_loading import REPO_ROOT

if typ.TYPE_CHECKING:
    from pathlib import Path

MIGRATION_GUIDE = REPO_ROOT / "docs/v0-1-0-migration-guide.md"
MARKER = "<!-- tested-example: migration-windows-help-install -->"


def _required_pwsh() -> str:
    """Return the ``pwsh`` path, skipping when it is absent and not required.

    Returns
    -------
    str
        Path to the PowerShell executable that runs the guide fence.
    """
    pwsh = shutil.which("pwsh")
    if not pwsh:
        if os.environ.get("NETSUKE_REQUIRE_PWSH") == "1":
            pytest.fail("PowerShell is required for this run: install pwsh")
        pytest.skip("PowerShell is required to execute the migration help example")
    return pwsh


def _marked_powershell_body(marker: str) -> str:
    """Return the body of the powershell fence that follows ``marker``.

    Returns
    -------
    str
        The exact text between the fence lines, which the child executes.
    """
    lines = MIGRATION_GUIDE.read_text(encoding="utf-8").splitlines()
    start = lines.index(marker) if marker in lines else -1
    assert start >= 0, f"migration guide must carry {marker!r}"
    fence = next(
        (index for index in range(start + 1, len(lines)) if lines[index].strip()),
        None,
    )
    assert fence is not None, "the marker must be followed by a fenced block"
    assert lines[fence].startswith("```"), (
        "the marker must be followed by a fenced block"
    )
    close = next(
        (
            index
            for index in range(fence + 1, len(lines))
            if lines[index].startswith("```")
        ),
        None,
    )
    assert close is not None, "the migration help fence is unterminated"
    return "\n".join(lines[fence + 1 : close]) + "\n"


def _install_fixture(program_files: Path) -> None:
    """Lay out ``Netsuke/Netsuke.psd1`` and its completer under a fixture."""
    module = program_files / "netsuke" / "Netsuke"
    module.mkdir(parents=True)
    (module / "Netsuke.psd1").write_text(
        "@{\n  RootModule = 'Netsuke.psm1'\n  ModuleVersion = '0.1.0'\n}\n",
        encoding="utf-8",
    )
    (module / "Netsuke.psm1").write_text(
        ". (Join-Path $PSScriptRoot '_netsuke.ps1')\n", encoding="utf-8"
    )
    (module / "_netsuke.ps1").write_text(
        "$global:completionLoaded = $true\n", encoding="utf-8"
    )


def test_migration_help_example_imports_the_module(tmp_path: Path) -> None:
    """Execute the published example and require the import and completer."""
    pwsh = _required_pwsh()
    _install_fixture(tmp_path)
    script = tmp_path / "example.ps1"
    script.write_text(
        "$ErrorActionPreference = 'Stop'\n"
        + _marked_powershell_body(MARKER)
        + "if (-not $global:completionLoaded) { throw 'completion did not load' }\n"
        "if ($null -eq (Get-Module Netsuke)) { throw 'module did not load' }\n"
        "Write-Output 'imported'\n",
        encoding="utf-8",
    )
    env = os.environ.copy()
    env["ProgramFiles"] = str(tmp_path)
    env["ProgramW6432"] = str(tmp_path)
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - trusted fence.
        [pwsh, "-NoProfile", "-NonInteractive", "-File", str(script)],
        capture_output=True,
        text=True,
        check=False,
        env=env,
        timeout=180,
    )
    assert result.returncode == 0, f"the migration help example failed: {result.stderr}"
    assert "imported" in result.stdout, "the example did not import the module"
