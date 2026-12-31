"""Share built-package fixtures between the Linux metadata validator tests.

Both the metadata-comparison tests and the RPM subprocess-boundary tests need
one Cargo manifest, licence file, dist directory and fake command runner, so
this module owns the single copy of each. It is a helper module, not a
collected test module.
"""

import dataclasses
import io
import json
import pathlib
import stat
import subprocess  # ruff: ignore[suspicious-subprocess-import] - test seam.
import tarfile
import typing as typ

from conftest import SCRIPT_DIRECTORY, load_script_module

if typ.TYPE_CHECKING:
    import types

    import pytest

VALID_METADATA = {
    "maintainer": "Cargo Fixture Maintainer <cargo@example.test>",
    "homepage": "https://cargo.example.test/linux-package-fixture",
    "license": "Apache-2.0",
    "description": "A manifest-sourced Linux package fixture.",
}
# Keep package-command values literal so tests compare independent sources.
DEBIAN_FIELDS = {
    "Maintainer": "Cargo Fixture Maintainer <cargo@example.test>",
    "Homepage": "https://cargo.example.test/linux-package-fixture",
    "Description": "A manifest-sourced Linux package fixture.",
}
RPM_TAGS = {
    "PACKAGER": "Cargo Fixture Maintainer <cargo@example.test>",
    "URL": "https://cargo.example.test/linux-package-fixture",
    "LICENSE": "Apache-2.0",
    "SUMMARY": "A manifest-sourced Linux package fixture.",
    "DESCRIPTION": "A manifest-sourced Linux package fixture.",
}
LICENCE_CONTENTS = b"Independent package fixture licence bytes.\n"
DEBIAN_PACKAGE_BYTES = b"fake Debian package"
# The RPM lead magic marks a binary package rather than a textual manifest.
RPM_LEAD_MAGIC = b"\xed\xab\xee\xdb"
RPM_PACKAGE_BYTES = RPM_LEAD_MAGIC + b"fake RPM package"
VALIDATOR_MODULE_NAME = "validate_linux_package_metadata_test"
VALIDATOR_SCRIPT = SCRIPT_DIRECTORY / "validate_linux_package_metadata.py"
RPM_COPY_MODULE_NAME = "linux_package_rpm_copy_test"
INSPECTOR_MODULE_NAME = "linux_package_inspector_test"


@dataclasses.dataclass(frozen=True, slots=True)
class PackageCall:
    """Record one package query's argv, child directory and operand bytes."""

    argv: tuple[str, ...]
    cwd: pathlib.Path | None
    cwd_mode: int | None
    operand_path: pathlib.Path | None
    operand_mode: int | None
    operand_bytes: bytes | None


class FakePackageCommands:
    """Return configured package headers and a generated Debian file list.

    RPM queries also resolve their relative operand against the supplied child
    directory and capture the staged bytes, so tests can hold the private copy
    to a fixed pathname and unchanged contents.
    """

    def __init__(
        self,
        *,
        debian_fields: dict[str, str] | None = None,
        rpm_tags: dict[str, str] | None = None,
        copyright_contents: bytes | None = LICENCE_CONTENTS,
        copyright_member_name: str = "./usr/share/doc/netsuke/copyright",
    ) -> None:
        """Configure package fields and optional copyright-file contents."""
        self.debian_fields = dict(
            DEBIAN_FIELDS if debian_fields is None else debian_fields
        )
        self.rpm_tags = dict(RPM_TAGS if rpm_tags is None else rpm_tags)
        self.copyright_contents = copyright_contents
        self.copyright_member_name = copyright_member_name
        self.calls: list[PackageCall] = []

    def __call__(
        self, argv: list[str], **kwargs: object
    ) -> subprocess.CompletedProcess[bytes]:
        """Answer one dpkg-deb or RPM query with captured byte output."""
        directory = _child_directory(kwargs.get("cwd"))
        operand_path, operand_mode, operand_bytes = _recorded_operand(argv, directory)
        self.calls.append(
            PackageCall(
                tuple(argv),
                directory,
                stat.S_IMODE(directory.stat().st_mode) if directory else None,
                operand_path,
                operand_mode,
                operand_bytes,
            )
        )
        match pathlib.Path(argv[0]).name:
            case "dpkg-deb":
                return self._answer_debian(argv)
            case _:
                return self._answer_rpm(argv)

    def launch(self, argv: list[str], _seconds: float) -> io.BytesIO:
        """Supply the archive through a separate stream and record its argv."""
        self.calls.append(PackageCall(tuple(argv), None, None, None, None, None))
        return io.BytesIO(
            _copyright_archive(self.copyright_contents, self.copyright_member_name)
        )

    def _answer_debian(self, argv: list[str]) -> subprocess.CompletedProcess[bytes]:
        """Answer one Debian field query."""
        assert "--field" in argv, "only text queries use the completed-command runner"
        value = self.debian_fields.get(argv[-1], "")
        return _completed(argv, value.encode("utf-8"))

    def _answer_rpm(self, argv: list[str]) -> subprocess.CompletedProcess[bytes]:
        """Answer one RPM queryformat request from the configured tags."""
        query = argv[argv.index("--queryformat") + 1]
        tag = query.removeprefix("%{").removesuffix("}")
        value = self.rpm_tags.get(tag, "")
        return _completed(argv, value.encode("utf-8"))


def _child_directory(value: object) -> pathlib.Path | None:
    """Return the recorded child directory when the keyword carries one."""
    match value:
        case pathlib.Path() as directory:
            return directory
        case _:
            return None


def _recorded_operand(
    argv: list[str], directory: pathlib.Path | None
) -> tuple[pathlib.Path | None, int | None, bytes | None]:
    """Resolve and capture an RPM query's staged operand, if this is one."""
    if "--queryformat" not in argv:
        return None, None, None
    relative = pathlib.Path(argv[-1])
    operand = relative if directory is None else directory / relative
    return operand, stat.S_IMODE(operand.stat().st_mode), operand.read_bytes()


def _completed(argv: list[str], stdout: bytes) -> subprocess.CompletedProcess[bytes]:
    """Build a successful result carrying the supplied stdout bytes."""
    return subprocess.CompletedProcess(argv, 0, stdout, b"")


def _copyright_archive(contents: bytes | None, member_name: str) -> bytes:
    """Build a tar archive with one packaged copyright member."""
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w") as archive:
        if contents is not None:
            member = tarfile.TarInfo(member_name)
            member.size = len(contents)
            archive.addfile(member, io.BytesIO(contents))
    return output.getvalue()


def load_validator() -> types.ModuleType:
    """Load the validator through the shared script test seam."""
    return load_script_module(
        VALIDATOR_MODULE_NAME, "validate_linux_package_metadata.py"
    )


def load_rpm_copy() -> types.ModuleType:
    """Load the private RPM staging module through the script test seam."""
    return load_script_module(RPM_COPY_MODULE_NAME, "linux_package_rpm_copy.py")


def load_inspector() -> types.ModuleType:
    """Load the package inspector module through the script test seam."""
    return load_script_module(INSPECTOR_MODULE_NAME, "linux_package_inspector.py")


def write_package_inputs(
    tmp_path: pathlib.Path,
    *,
    dist_name: str = "dist",
    rpm_name: str = "netsuke.rpm",
) -> tuple[pathlib.Path, pathlib.Path, pathlib.Path]:
    """Write a Cargo manifest, licence file and one-package dist directory."""
    dist = tmp_path / dist_name
    dist.mkdir()
    (dist / "netsuke.deb").write_bytes(DEBIAN_PACKAGE_BYTES)
    (dist / rpm_name).write_bytes(RPM_PACKAGE_BYTES)

    manifest = tmp_path / "Cargo.toml"
    package = {
        "authors": [VALID_METADATA["maintainer"], "Other Author"],
        "homepage": VALID_METADATA["homepage"],
        "license": VALID_METADATA["license"],
        "description": VALID_METADATA["description"],
    }
    manifest.write_text(
        "[package]\n"
        + "\n".join(f"{key} = {json.dumps(value)}" for key, value in package.items())
        + "\n",
        encoding="utf-8",
    )
    licence_file = tmp_path / "LICENSE"
    licence_file.write_bytes(LICENCE_CONTENTS)
    return dist, manifest, licence_file


def prepare_inputs(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    dist_name: str = "dist",
    rpm_name: str = "netsuke.rpm",
) -> tuple[pathlib.Path, pathlib.Path, pathlib.Path, list[str]]:
    """Create CLI inputs for a fake Debian and RPM package."""
    dist, manifest, licence_file = write_package_inputs(
        tmp_path, dist_name=dist_name, rpm_name=rpm_name
    )
    monkeypatch.setattr(
        load_validator().shutil, "which", lambda name: f"/usr/bin/{name}"
    )
    arguments = [
        "--dist",
        str(dist),
        "--manifest",
        str(manifest),
        "--package-name",
        "netsuke",
        "--license-file",
        str(licence_file),
    ]
    return dist, manifest, licence_file, arguments


def rpm_queries(runner: FakePackageCommands) -> list[PackageCall]:
    """Select the recorded RPM tag queries."""
    return [call for call in runner.calls if "--queryformat" in call.argv]


def expected_rpm_argv(tool: str, tag: str) -> list[str]:
    """Return the hardened RPM query argv for one tag and tool path."""
    return [
        tool,
        "-qp",
        "--nomanifest",
        "--queryformat",
        f"%{{{tag}}}",
        "--",
        "./package.rpm",
    ]
