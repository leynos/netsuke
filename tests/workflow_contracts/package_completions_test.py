"""Exercise the delivery routes for staged completions and Windows help."""

import hashlib
import runpy
import tarfile
import tomllib
import typing as typ
from xml.etree import ElementTree  # ruff: ignore[suspicious-xml-etree-import] - local.

import pytest
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

PIN = "ddc2cac5d2b565f829f4d427035ff83359c2ed49"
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
            "Package Linux artefacts with dependencies",
            "/usr/",
            "vendor-completions",
        ),
        ("macos-package", "Build macOS installer package", "", "site-functions"),
    ],
)
def test_native_packages(action: str, step: str, prefix: str, zsh: str) -> None:
    """Bind all three staged scripts to the documented installation paths."""
    package = named_step(STEPS, step)
    assert package["uses"] == f"leynos/shared-actions/.github/actions/{action}@{PIN}", (
        f"Unexpected {action} revision"
    )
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


def test_windows_module() -> None:
    """Resolve the installed module and help from the linked WiX component group."""
    package = named_step(STEPS, "Build Windows installer package")
    assert (
        package["uses"]
        == f"leynos/shared-actions/.github/actions/windows-package@{PIN}"
    ), "Windows must use the reviewed packaging revision"
    assert require_mapping(package["env"], "Windows stage")["NETSUKE_STAGE"] == STAGE, (
        "WiX requires the staged directory"
    )
    inputs = require_mapping(package["with"], "WiX inputs")
    assert inputs["wxs-path"] == "installer/Package.wxs", (
        "The release must build the repository WiX source"
    )
    root = ElementTree.parse(REPO_ROOT / "installer/Package.wxs")  # ruff: ignore[suspicious-xml-element-tree-usage] - fixed repository input.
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


@pytest.mark.parametrize("binary", ["netsuke", "netsuke.exe"])
def test_standalone_archive(tmp_path: Path, binary: str) -> None:
    """Check final member bytes, sidecar, and refusal of missing Elvish input."""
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
    (tmp_path / "completions/elvish/netsuke.elv").unlink()
    with pytest.raises(ValueError, match=r"netsuke\.elv"):
        assemble(archive, tmp_path / binary)
