"""Exercise the delivery routes for staged completions and Windows help.

Read build-and-package.yml for Debian, RPM and macOS destinations and run
the Windows preparation step against a prerelease module. Check Package.wxs
for the MSI layout and run package_completions.py on standalone archives.
The validators' own payload assertions, and the macOS payload comparison, live
in ``package_payload_validation_test.py`` so both modules stay inside the
repository's 400-line file limit.

The Windows cases need PowerShell. The Linux contract lane takes `pwsh` from
its runner image, but `shutil.which` cannot tell a runner without it apart from
a developer host, so the suite skips when it is missing. The
`windows-msi-upgrade` job runs
`test_prepare_prerelease_module` with `NETSUKE_REQUIRE_PWSH=1` instead, which
turns a missing interpreter into a failure rather than a silent skip.
"""

import hashlib
import os
import re
import runpy
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - execute the workflow step.
import tarfile
import tempfile
import tomllib
from pathlib import Path
from xml.etree import ElementTree  # ruff: ignore[suspicious-xml-etree-import] - local.

import pytest
from hypothesis import example, given, settings
from hypothesis import strategies as st
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
)

ACTIONS = "leynos/shared-actions/.github/actions"
STAGE = "${{ steps.stage.outputs['artifact-dir'] }}"
STEPS = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
GUIDE = (REPO_ROOT / "docs/users-guide.md").read_text(encoding="utf-8")
STAGING = tomllib.loads(
    (REPO_ROOT / ".github/release-staging.toml").read_text(encoding="utf-8")
)


@pytest.mark.parametrize(
    ("action", "step", "prefix", "zsh"),
    [
        (
            "linux-packages",
            "Package Debian artefacts with dependencies",
            "/usr/",
            "vendor-completions",
        ),
        (
            "linux-packages",
            "Package RPM artefacts with dependencies",
            "/usr/",
            "site-functions",
        ),
        ("macos-package", "Build macOS installer package", "", "site-functions"),
    ],
)
def test_native_packages(action: str, step: str, prefix: str, zsh: str) -> None:
    """Bind all three staged scripts to the documented installation paths."""
    package = named_step(STEPS, step)
    assert re.fullmatch(
        rf"{re.escape(ACTIONS)}/{action}@[0-9a-f]{{40}}", str(package["uses"])
    ), f"{action} must be pinned to a full commit SHA"
    inputs = require_mapping(package["with"], step)
    mappings = [
        tuple(part.strip() for part in line.split("|"))
        for line in str(inputs["additional-files"]).splitlines()
    ]
    for source, destination in (
        ("bash/netsuke", "bash-completion/completions/netsuke"),
        ("zsh/_netsuke", f"zsh/{zsh}/_netsuke"),
        ("fish/netsuke.fish", "fish/vendor_completions.d/netsuke.fish"),
    ):
        assert (
            f"{STAGE}/completions/{source}",
            f"{prefix}share/{destination}",
        ) in mappings, f"Missing {source} mapping for {action}"
        assert destination in GUIDE, f"Guide omits {destination}"
    if action == "linux-packages":
        _check_linux_zsh_route(GUIDE, str(inputs["formats"]), f"zsh/{zsh}/_netsuke")


def _check_linux_zsh_route(guide: str, fmt: str, destination: str) -> None:
    """Bind the workflow format to its own instruction across line wraps."""
    instruction = {"deb": "Debian installs", "rpm": "RPM packages use"}[fmt]
    assert f"{instruction} `{destination}`" in " ".join(guide.split()), (
        f"Wrong {fmt} Zsh route"
    )


def test_reject_swapped_zsh_routes() -> None:
    """Reject transposed package instructions even when both paths remain."""
    deb = "zsh/vendor-completions/_netsuke"
    rpm = "zsh/site-functions/_netsuke"
    _check_linux_zsh_route(GUIDE, "deb", deb)
    _check_linux_zsh_route(GUIDE, "rpm", rpm)
    marker = "__debian_zsh_path__"
    swapped = GUIDE.replace(deb, marker).replace(rpm, deb).replace(marker, rpm)
    for fmt, destination in (("deb", deb), ("rpm", rpm)):
        assert destination in swapped, f"Mutation must retain the {fmt} path"
        with pytest.raises(AssertionError, match=f"Wrong {fmt} Zsh route"):
            _check_linux_zsh_route(swapped, fmt, destination)


def _check_module_layout(root: ElementTree.Element) -> None:
    """Follow the installed directories from native Program Files to localized help."""
    install = root.find(
        ".//{*}StandardDirectory[@Id='ProgramFiles6432Folder']/"
        "{*}Directory[@Id='INSTALLFOLDER']"
    )
    assert install is not None, "Install the MSI under native Program Files"
    assert install.get("Name") == "$(env.PRODUCT_NAME)", "Use the packaged product name"
    module = install.find("{*}Directory[@Id='ModuleFolder']")
    assert module is not None, "Place the module directly under the install directory"
    assert module.get("Name") == "Netsuke", "Match the documented module directory"
    assert rf"'{module.get('Name')}\Netsuke.psd1'" in GUIDE, (
        "Guide must import this module"
    )
    help_dir = module.find("{*}Directory[@Id='HelpFolder']")
    assert help_dir is not None, "Place localized help inside the module"
    assert help_dir.get("Name") == "en-US", "Use the generated locale directory"


def test_reject_renamed_module_directory() -> None:
    """Show that unchanged component IDs cannot hide a broken import path."""
    root = ElementTree.parse(REPO_ROOT / "installer/Package.wxs")  # ruff: ignore[suspicious-xml-element-tree-usage] - fixed repository input.
    _check_module_layout(root.getroot())
    module = root.find(".//{*}Directory[@Id='ModuleFolder']")
    assert module is not None, "Mutation needs the shipped module directory"
    module.set("Name", "Moved")
    with pytest.raises(AssertionError, match="documented module directory"):
        _check_module_layout(root.getroot())


def test_windows_module() -> None:
    """Resolve the installed module and help from the linked WiX component group."""
    package = named_step(STEPS, "Build Windows installer package")
    assert re.fullmatch(
        rf"{re.escape(ACTIONS)}/windows-package@[0-9a-f]{{40}}", str(package["uses"])
    ), "Windows packaging must be pinned to a full commit SHA"
    assert require_mapping(package["env"], "Windows stage")["NETSUKE_STAGE"] == STAGE, (
        "WiX requires the staged directory"
    )
    inputs = require_mapping(package["with"], "WiX inputs")
    assert inputs["wxs-path"] == "installer/Package.wxs", (
        "The release must build the repository WiX source"
    )
    root = ElementTree.parse(REPO_ROOT / "installer/Package.wxs")  # ruff: ignore[suspicious-xml-element-tree-usage] - fixed repository input.
    _check_module_layout(root.getroot())
    group = root.find(".//{*}Feature/{*}ComponentGroupRef")
    assert group is not None, "The installer feature must reference its component group"
    components = root.findall(
        f".//{{*}}ComponentGroup[@Id='{group.attrib['Id']}']/{{*}}Component"
    )
    sources = {
        file.attrib["Source"].replace(chr(92), "/"): component.attrib["Directory"]
        for component in components
        for file in component.findall("{*}File")
    }
    for target in ("windows-aarch64", "windows-x86_64"):
        required = {
            item["destination"]
            for item in STAGING["targets"][target]["artefacts"]
            if item["required"]
        }
        for path in (
            "Netsuke/Netsuke.psm1",
            "Netsuke/Netsuke.psd1",
            "Netsuke/en-US/Netsuke-help.xml",
            "Netsuke/en-US/about_Netsuke.help.txt",
        ):
            assert path in required, f"{target} must stage {path}"
            assert sources[f"$(env.NETSUKE_STAGE)/{path}"] == (
                "HelpFolder" if "/en-US/" in path else "ModuleFolder"
            ), f"Wrong installation directory for {path}"
    assert (
        sources["$(env.NETSUKE_STAGE)/completions/powershell/_netsuke.ps1"]
        == "ModuleFolder"
    ), "Install the completer beside the module"
    prepare = named_step(STEPS, "Prepare the PowerShell module for the MSI")
    assert STEPS.index(prepare) < STEPS.index(named_step(STEPS, "Stage artefacts")), (
        "Prepare the module before staging"
    )
    script = prepare["run"]
    assert isinstance(script, str), "The module preparation step must run PowerShell"
    assert (
        "[version]::Parse((Import-PowerShellDataFile $manifest).ModuleVersion)"
        in script
    ), "Reject module versions PowerShell cannot parse"
    assert ". (Join-Path $PSScriptRoot '_netsuke.ps1')" in script, (
        "Load the native completer after the generated placeholder"
    )


@pytest.mark.parametrize(
    ("binary", "defect"),
    [("netsuke", "missing"), ("netsuke.exe", "empty"), ("netsuke", "symlink")],
)
def test_standalone_archive(tmp_path: Path, binary: str, defect: str) -> None:
    """Check final member bytes, sidecar, and refusal of invalid Elvish input."""
    step = named_step(STEPS, "Include shell completions in the standalone archive")
    assert STEPS.index(named_step(STEPS, "Stage artefacts")) < STEPS.index(step), (
        "Archive assembly requires staged inputs"
    )
    assert STEPS.index(step) < STEPS.index(
        named_step(STEPS, "Record producer provenance")
    ), "Provenance must cover the final archive"
    assert 'scripts/package_completions.py "$ARCHIVE" "$BINARY"' in str(step["run"]), (
        "Pass both staged outputs to archive assembly"
    )
    archive = tmp_path / "netsuke-target.tar.gz"
    files = {
        item["destination"]
        for item in STAGING["common"]["artefacts"]
        if item.get("destination", "").startswith("completions/") and item["required"]
    }
    assert len(files) == 5, "Every target must require all five scripts"
    for name in files:
        assert name.removeprefix("completions/") in GUIDE, (
            f"Guide omits the archive path for {name}"
        )
    for name in files | {binary}:
        path = tmp_path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(name.encode())
    assemble = runpy.run_path(str(REPO_ROOT / "scripts/package_completions.py"))[
        "package_completions"
    ]
    assemble(archive, tmp_path / binary)
    with tarfile.open(archive) as package:
        assert sorted(package.getnames()) == sorted(files | {binary}), (
            f"Archive must contain only {binary} and five scripts"
        )
        for member in package:
            stream = package.extractfile(member)
            assert stream is not None, f"Expected a regular member for {member.name}"
            assert stream.read() == member.name.encode(), (
                f"Wrong bytes for {member.name}"
            )
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    assert (
        archive.with_suffix(".gz.sha256").read_bytes()
        == f"{digest}  {archive.name}\n".encode()
    ), "Checksum must describe the final archive"
    elvish = tmp_path / "completions/elvish/netsuke.elv"
    elvish.unlink()
    match defect:
        case "empty":
            elvish.touch()
        case "symlink":
            elvish.symlink_to(tmp_path / binary)
        case "missing":
            pass
        case _:
            pytest.fail(f"Unknown archive defect: {defect}")
    good_archive = archive.read_bytes()
    good_sidecar = archive.with_suffix(".gz.sha256").read_bytes()
    with pytest.raises(ValueError, match=r"netsuke\.elv"):
        assemble(archive, tmp_path / binary)
    assert archive.read_bytes() == good_archive, (
        "A rejected input must not truncate the previously built archive"
    )
    assert archive.with_suffix(".gz.sha256").read_bytes() == good_sidecar, (
        "A rejected input must not rewrite the checksum beside the kept archive"
    )


_CORE = st.integers(min_value=0, max_value=65535)
_SUFFIX = st.text(
    alphabet="abcdefghijklmnopqrstuvwxyz0123456789", min_size=1, max_size=12
)


@settings(max_examples=10, derandomize=True, deadline=None)
@example(core=(0, 2, 0), suffix="-beta.1")
@example(core=(1, 2, 3), suffix="-rc.2+build.5")
@example(core=(0, 0, 1), suffix="")
@given(
    core=st.tuples(_CORE, _CORE, _CORE),
    suffix=st.one_of(
        _SUFFIX.map(lambda part: f"-rc.{part}a"),
        _SUFFIX.map(lambda part: f"+build.{part}"),
    ),
)
def test_prepare_prerelease_module(core: tuple[int, int, int], suffix: str) -> None:
    """Preserve the version core and load the native completer for every suffix."""
    with tempfile.TemporaryDirectory() as directory:
        _probe_module(Path(directory), ".".join(map(str, core)), suffix)


def _required_pwsh() -> str:
    """Return the PowerShell executable, or skip when a host may lack it.

    PowerShell is only guaranteed on the Windows lane that installs it, so the
    Linux contract lane skips rather than fails when ``pwsh`` is absent. That
    lane still runs the probe when it can, and the Windows lane sets
    ``NETSUKE_REQUIRE_PWSH=1`` to turn the skip into a failure, mirroring
    ``NETSUKE_REQUIRE_NINJA``.

    Returns
    -------
    str
        Path to the ``pwsh`` executable the probe runs.
    """
    pwsh = shutil.which("pwsh")
    if not pwsh:
        if os.environ.get("NETSUKE_REQUIRE_PWSH") == "1":
            pytest.fail(
                "PowerShell is required for this run: install pwsh or unset "
                "NETSUKE_REQUIRE_PWSH"
            )
        pytest.skip("PowerShell is required to exercise the Windows preparation step")
    return pwsh


def _probe_module(tmp_path: Path, version: str, suffix: str) -> None:
    """Import a prepared module and require its sibling script to run on import."""
    pwsh = _required_pwsh()
    step = named_step(STEPS, "Prepare the PowerShell module for the MSI")
    module = tmp_path / "target/orthohelp/fixture/release/powershell/Netsuke"
    module.mkdir(parents=True)
    (module / "Netsuke.psd1").write_text(
        "@{\n  RootModule = 'Netsuke.psm1'\n  "
        f"ModuleVersion = '{version}{suffix}'"
        "\n}\n",
        encoding="utf-8",
    )
    (module / "Netsuke.psm1").write_text("# Generated placeholder\n", encoding="utf-8")
    (module / "_netsuke.ps1").write_text(
        "$global:completionLoaded = $true", encoding="utf-8"
    )
    probe = tmp_path / "probe.ps1"
    probe.write_text(
        "$ErrorActionPreference = 'Stop'\nSet-Location $PSScriptRoot\n"
        "$env:TARGET = 'fixture'\n"
        f"{step['run']}\n"
        "$loaded = Import-Module ./target/orthohelp/fixture/release/powershell/"
        "Netsuke/Netsuke.psd1 -PassThru\n"
        f"if ($loaded.Version -ne [version]'{version}') "
        "{ throw 'Wrong module version' }\n"
        "if (!$global:completionLoaded) { throw 'Completion did not load' }\n"
        "Write-Output 'Module imported'\n",
        encoding="utf-8",
    )
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - repository fixture.
        [pwsh, "-NoProfile", "-NonInteractive", "-File", str(probe)],
        capture_output=True,
        text=True,
        check=False,
        # Container-backed pwsh must also finish teardown under shared host load.
        timeout=180,
    )
    assert result.returncode == 0, f"Module preparation failed: {result.stderr}"
    assert "Module imported" in result.stdout, "PowerShell did not complete the probe"
