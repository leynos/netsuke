"""Reject missing MSI affordances and keep native verification wired to packages.

The probe runs in its own PowerShell process. Fixture checks validate its
failure boundary, while the native jobs exercise the real generated module and
the binary installed by Windows Installer.
"""

import hashlib
import json
import os
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - execute the package probe.
import typing as typ

import pytest
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
    workflow_job,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

REQUIRED_PAYLOADS = (
    "netsuke.exe",
    "Netsuke/Netsuke.psd1",
    "Netsuke/Netsuke.psm1",
    "Netsuke/en-US/Netsuke-help.xml",
    "Netsuke/en-US/about_Netsuke.help.txt",
    "Netsuke/_netsuke.ps1",
)


def _run_probe(
    tmp_path: Path, environment: dict[str, str]
) -> subprocess.CompletedProcess[str]:
    """Run the installed checks in a fresh session rooted in the test prefix."""
    pwsh = shutil.which("pwsh")
    if not pwsh:
        pytest.skip("PowerShell is required to exercise the installed MSI probe")
    probe = tmp_path / "probe.ps1"
    shutil.copyfile(REPO_ROOT / "scripts/windows-installed-package-probe.ps1", probe)
    env = {
        **environment,
        "ProgramFiles": str(tmp_path),
        "ProgramW6432": str(tmp_path),
    }
    return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - trusted probe.
        [
            pwsh,
            "-NoProfile",
            "-NonInteractive",
            "-File",
            str(probe),
            "-Guide",
            str(REPO_ROOT / "docs/users-guide.md"),
            "-Version",
            "0.1.0",
        ],
        capture_output=True,
        text=True,
        check=False,
        env=env,
        # Match the module preparation probe under concurrent PowerShell startup.
        timeout=180,
    )


@pytest.mark.parametrize("missing", REQUIRED_PAYLOADS)
def test_installed_msi_probe_names_each_missing_affordance(
    tmp_path: Path, child_environment: dict[str, str], missing: str
) -> None:
    """Refuse each omitted payload before import can hide it with cached help."""
    for relative in REQUIRED_PAYLOADS:
        payload = tmp_path / "netsuke" / relative
        payload.parent.mkdir(parents=True, exist_ok=True)
        payload.write_text("fixture", encoding="utf-8")
    (tmp_path / "netsuke" / missing).unlink()
    result = _run_probe(tmp_path, child_environment)
    assert result.returncode != 0, f"the probe accepted missing {missing}"
    assert f"MSI missing required affordance: {missing}" in result.stderr, (
        f"the probe must name missing {missing}, got {result.stderr}"
    )


@pytest.mark.skipif(os.name == "nt", reason="the executable stand-in uses /bin/sh")
def test_installed_msi_help_requires_generated_syntax(
    tmp_path: Path, child_environment: dict[str, str]
) -> None:
    """Accept generated MAML without a top-level description and reject stub syntax."""
    root = tmp_path / "netsuke"
    module = root / "Netsuke"
    locale = module / "en-US"
    locale.mkdir(parents=True)
    executable = root / "netsuke.exe"
    executable.write_text("#!/bin/sh\necho netsuke 0.1.0\n", encoding="utf-8")
    executable.chmod(0o755)
    (module / "Netsuke.psd1").write_text(
        "@{ RootModule = 'Netsuke.psm1'; ModuleVersion = '0.1.0' }",
        encoding="utf-8",
    )
    (module / "Netsuke.psm1").write_text(
        "function netsuke { }\n. (Join-Path $PSScriptRoot '_netsuke.ps1')\n",
        encoding="utf-8",
    )
    (module / "_netsuke.ps1").write_text(
        "Register-ArgumentCompleter -Native -CommandName netsuke "
        "-ScriptBlock { 'build' }\n",
        encoding="utf-8",
    )
    (locale / "about_Netsuke.help.txt").write_text(
        "TOPIC\n    about_Netsuke\n\nSHORT DESCRIPTION\n    Ninja plans\n",
        encoding="utf-8",
    )
    help_file = locale / "Netsuke-help.xml"
    maml = """<helpItems schema="maml"
        xmlns:maml="http://schemas.microsoft.com/maml/2004/10"
        xmlns:command="http://schemas.microsoft.com/maml/dev/command/2004/10">
      <command:command>
        <command:details>
          <command:name>netsuke</command:name>
          <maml:description><maml:para>Ninja plans</maml:para></maml:description>
        </command:details>
        <command:syntax><command:syntaxItem>
          <maml:name>netsuke</maml:name>
          <command:parameter><maml:name>--manifest-evaluation-fuel</maml:name>
          </command:parameter>
        </command:syntaxItem></command:syntax>
      </command:command>
    </helpItems>"""
    help_file.write_text(maml, encoding="utf-8")
    result = _run_probe(tmp_path, child_environment)
    assert result.returncode == 0, f"valid generated syntax rejected: {result.stderr}"
    help_file.write_text(
        maml.replace("--manifest-evaluation-fuel", "RemainingArgs"), encoding="utf-8"
    )
    result = _run_probe(tmp_path, child_environment)
    assert result.returncode != 0, "the probe accepted wrapper syntax"
    assert "missing generated Get-Help" in result.stderr, (
        f"the synopsis alone must not qualify stub syntax: {result}"
    )


def test_native_msi_validation_consumes_the_producer_artifact() -> None:
    """Install the producer MSI on the selected native Windows runner."""
    workflow = load_workflow(PACKAGE_WORKFLOW_PATH)
    job = workflow_job(workflow, "validate-installed-windows")
    assert job.get("needs") == "build", "MSI install must wait for producer upload"
    assert job.get("if") == "inputs.platform == 'windows'", (
        "every Windows producer must validate the installed MSI"
    )
    assert job.get("runs-on") == (
        "${{ inputs.msi-arch == 'arm64' && 'windows-11-arm' || 'windows-latest' }}"
    ), "Arm64 MSI installation requires a native Arm64 Windows runner"
    steps = job_steps(workflow, "validate-installed-windows")
    download = named_step(steps, "Download the producer MSI")
    inputs = require_mapping(download.get("with"), "MSI download inputs")
    assert inputs.get("name") == "${{ inputs['artifact-name'] }}", (
        "native verification must install this producer's actual MSI"
    )


# Shadow only Windows Installer. The driver still moves real files and starts
# a fresh PowerShell process for each probe, including the final restoration.
_INSTALLER = """
param([string]$Scenario, [int]$Cleanup)
$ErrorActionPreference = 'Stop'
$env:ProgramW6432 = $PSScriptRoot
$env:Scenario = $Scenario
function Start-Process {
    param([string]$FilePath, [switch]$Wait, [switch]$PassThru, [string[]]$ArgumentList)
    if ($FilePath -ne 'msiexec.exe' -or !$Wait -or !$PassThru) { throw 'bad installer' }
    $verb = $ArgumentList[0]
    Add-Content -LiteralPath 'calls' -Value $verb
    if ($verb -eq '/x') { return [pscustomobject]@{ ExitCode = $Cleanup } }
    if ($verb -ne '/i') { throw 'expected installation' }
    return [pscustomobject]@{ ExitCode = 0 }
}
$arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
$target = if ($arch -eq 'Arm64') { 'windows-aarch64' } else { 'windows-x86_64' }
$record = Get-Content -Raw 'record.json' | ConvertFrom-Json
if ($Scenario -ne 'target') { $record.target = $target }
$record | ConvertTo-Json | Set-Content 'record.json'
& ./driver.ps1 -Msi fixture.msi -Architecture $arch -Version 0.1.0 `
    -Candidate candidate -ProducerRecord record.json -ReceiptDirectory results
"""

_PROBE = """
param([string]$Guide, [string]$Version)
$ErrorActionPreference = 'Stop'
foreach ($relative in Get-Content 'payloads') {
    if (!(Test-Path -LiteralPath (Join-Path 'netsuke' $relative))) {
        if ($env:Scenario -eq 'accept-broken') { exit 0 }
        if ($env:Scenario -eq 'wrong-name') { throw 'unrelated failure' }
        Add-Content 'removed' $relative
        throw "missing $relative"
    }
}
if ($env:Scenario -eq 'reject-restored' -and (Test-Path 'removed')) { exit 1 }
"""


def _validate_install(
    root: Path, environment: dict[str, str], scenario: str, cleanup: int = 0
) -> subprocess.CompletedProcess[str]:
    """Exercise the real validation driver against a disposable installer and probe."""
    pwsh = shutil.which("pwsh")
    if not pwsh:
        pytest.skip("PowerShell is required to exercise the MSI driver")
    for relative in REQUIRED_PAYLOADS:
        path = root / "netsuke" / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(relative, encoding="utf-8")
    (root / "payloads").write_text("\n".join(REQUIRED_PAYLOADS), encoding="utf-8")
    (root / "fixture.msi").write_bytes(b"fixture")
    assets = {"fixture.msi": hashlib.sha256(b"fixture").hexdigest()}
    record = {
        "commit": "candidate",
        "platform": "windows",
        "target": "other",
        "assets": assets,
    }
    match scenario:
        case "digest":
            assets["fixture.msi"] = "0" * 64
        case "commit" | "platform":
            record[scenario] = "other"
    (root / "record.json").write_text(json.dumps(record), encoding="utf-8")
    (root / "installer.ps1").write_text(_INSTALLER, encoding="utf-8")
    (root / "windows-installed-package-probe.ps1").write_text(_PROBE, encoding="utf-8")
    shutil.copyfile(
        REPO_ROOT / "scripts/windows-installed-package-validation.ps1",
        root / "driver.ps1",
    )
    return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed fixture.
        [
            pwsh,
            "-NoProfile",
            "-NonInteractive",
            "-File",
            "installer.ps1",
            scenario,
            str(cleanup),
        ],
        cwd=root,
        env=environment,
        capture_output=True,
        text=True,
        check=False,
        timeout=180,
    )


@pytest.mark.parametrize("field", ["commit", "platform", "target", "digest"])
def test_msi_refuses_unmatched_producer(
    tmp_path: Path, child_environment: dict[str, str], field: str
) -> None:
    """Reject mismatched provenance before invoking the installer."""
    result = _validate_install(tmp_path, child_environment, field)
    assert result.returncode != 0, f"accepted mismatched {field}"
    assert "does not match the candidate producer record" in result.stderr, (
        result.stderr
    )
    assert not (tmp_path / "calls").exists(), "installer ran before provenance passed"


class InstallCase(typ.NamedTuple):
    """Name one driver scenario, its uninstall exit code, and the expected error."""

    scenario: str
    cleanup: int
    error: str


@pytest.mark.parametrize(
    "case",
    [
        InstallCase("ok", 0, ""),
        InstallCase("ok", 1605, ""),
        InstallCase("ok", 3010, ""),
        InstallCase("ok", 1603, "MSI cleanup failed: 1603"),
        InstallCase("accept-broken", 0, "MSI mutation was not rejected"),
        InstallCase("wrong-name", 0, "MSI mutation was not rejected"),
        InstallCase("reject-restored", 0, "Restored MSI payload failed verification"),
    ],
)
def test_msi_requires_rejection_restoration_and_cleanup(
    tmp_path: Path, child_environment: dict[str, str], case: InstallCase
) -> None:
    """Require named failures, intact restored files and cleanup on every exit."""
    scenario, cleanup, error = case
    result = _validate_install(tmp_path, child_environment, scenario, cleanup)
    assert (result.returncode == 0) == (not error), result
    assert error in result.stderr, result.stderr
    calls = (tmp_path / "calls").read_text(encoding="utf-8").splitlines()
    assert calls == ["/i", "/x"], f"expected install and uninstall, got {calls}"
    for relative in REQUIRED_PAYLOADS:
        path = tmp_path / "netsuke" / relative
        assert path.read_text(encoding="utf-8") == relative, (
            f"failed to restore {relative}"
        )
    receipt = tmp_path / "results/install-result.json"
    if not error:
        removed = (tmp_path / "removed").read_text(encoding="utf-8").splitlines()
        assert sorted(removed) == sorted(REQUIRED_PAYLOADS), "missed a payload mutation"
        evidence = json.loads(receipt.read_text(encoding="utf-8"))
        assert evidence["rejected_missing_payloads"] == removed, (
            "incorrect removal evidence"
        )
        assert evidence["outcome"] == "success", "missing success outcome"
        assert evidence["sha256"] == hashlib.sha256(b"fixture").hexdigest(), (
            "wrong MSI digest"
        )
    else:
        assert not receipt.exists(), "failed validation emitted a success receipt"


@pytest.mark.parametrize("count", [0, 1, 2])
def test_native_msi_step_invokes_the_driver(
    tmp_path: Path, child_environment: dict[str, str], count: int
) -> None:
    """Pass exactly one downloaded package to the driver and propagate failure."""
    pwsh = shutil.which("pwsh")
    if not pwsh:
        pytest.skip("PowerShell is required to exercise the native step")
    steps = job_steps(
        load_workflow(PACKAGE_WORKFLOW_PATH), "validate-installed-windows"
    )
    step = named_step(
        steps, "Install and exercise the MSI in fresh PowerShell sessions"
    )
    assert "if" not in step, "validation must be unconditional"
    assert "continue-on-error" not in step, "every native install must pass"
    package = tmp_path / "native-msi" / "release"
    package.mkdir(parents=True)
    for index in range(count):
        (package / f"candidate {index}.msi").touch()
    record = package / "producer-provenance.json"
    record.touch()
    driver = tmp_path / "scripts/windows-installed-package-validation.ps1"
    driver.parent.mkdir()
    driver.write_text(
        "param($Msi,$Architecture,$Version,$Candidate,$ProducerRecord,$ReceiptDirectory)\n"
        "@($Msi,$Architecture,$Version,$Candidate,$ProducerRecord,$ReceiptDirectory)"
        " | Set-Content calls\nthrow 'driver failed'\n",
        encoding="utf-8",
    )
    script = tmp_path / "step.ps1"
    script.write_text(
        "$ErrorActionPreference = 'Stop'\n" + str(step["run"]), encoding="utf-8"
    )
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - checked-in workflow.
        [pwsh, "-NoProfile", "-NonInteractive", "-File", str(script)],
        cwd=tmp_path,
        check=False,
        capture_output=True,
        text=True,
        timeout=180,
        env={
            **child_environment,
            "MSI_ARCH": "arm64",
            "RELEASE_VERSION": "0.1.0",
            "CANDIDATE_COMMIT": "candidate",
        },
    )
    assert result.returncode != 0, f"validation unexpectedly succeeded: {result}"
    calls = tmp_path / "calls"
    if count == 1:
        assert "driver failed" in result.stderr, result
        args = calls.read_text(encoding="utf-8").splitlines()
        assert args[0] == str(package / "candidate 0.msi"), "wrong downloaded MSI"
        assert args[1:4] == ["arm64", "0.1.0", "candidate"], "wrong candidate identity"
        assert args[4] == str(record), "wrong producer provenance"
        assert args[5:] == ["native-msi-receipt"], "wrong evidence directory"
    else:
        assert "Expected exactly one producer MSI" in result.stderr, result
        assert not calls.exists(), "driver ran without a unique MSI"
