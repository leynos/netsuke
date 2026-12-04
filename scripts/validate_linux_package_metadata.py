#!/usr/bin/env python3
"""Compare built Debian and RPM metadata with Cargo.

Example: ``python3 scripts/validate_linux_package_metadata.py --help``.
"""

import argparse
import dataclasses
import hashlib
import io
import pathlib
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - package queries.
import sys
import tarfile
import typing as typ

import cargo_package_metadata as cargo_meta
from linux_package_inspector import PackageInspector
from linux_package_rpm_copy import read_rpm_tag, staged_rpm_copy
from linux_package_validation_errors import (
    PackageValidationError,
    PackageValidationIssue,
)

if typ.TYPE_CHECKING:
    from linux_package_inspector import SubprocessRunner


@dataclasses.dataclass(frozen=True, slots=True)
class _PackageValidationRequest:
    """Carry CLI paths from ``main`` into this script's package validator."""

    dist: pathlib.Path
    manifest: pathlib.Path
    package_name: str
    licence_file: pathlib.Path


def _required_tool(name: str) -> str:
    """Return an absolute tool path such as ``/usr/bin/rpm`` or name the missing tool.

    The path is anchored to this process's working directory because RPM
    queries run in a private child directory; a relative ``PATH`` entry would
    otherwise stop resolving after the working directory changes. Anchoring
    does not dereference a symlink, so a launcher that dispatches on its
    invoked name still sees the name ``PATH`` supplied.

    Returns
    -------
    str
        The absolute path of the required tool.

    Raises
    ------
    PackageValidationError
        If the tool is absent from ``PATH``.
    """
    if command := shutil.which(name):
        return str(pathlib.Path(command).absolute())
    raise PackageValidationError(PackageValidationIssue.MISSING_TOOL, (name,))


def _find_package(dist: pathlib.Path, suffix: str) -> pathlib.Path:
    """Find the sole ``.deb`` or ``.rpm`` in ``dist``; reject duplicates and links."""
    candidates = sorted(path for path in dist.iterdir() if path.suffix == suffix)
    if len(candidates) != 1:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_COUNT,
            (dist, suffix, len(candidates)),
        )
    package = candidates[0]
    if package.is_symlink() or not package.is_file():
        raise PackageValidationError(PackageValidationIssue.PACKAGE_FILE, (package,))
    return package


def _package_files(dist: pathlib.Path) -> tuple[pathlib.Path, pathlib.Path]:
    """Return the unique ``.deb`` and ``.rpm`` files from ``dist`` in that order."""
    if dist.is_symlink() or not dist.is_dir():
        raise PackageValidationError(PackageValidationIssue.DIST_DIRECTORY, (dist,))
    return _find_package(dist, ".deb"), _find_package(dist, ".rpm")


def _read_debian_field(inspector: PackageInspector, field: str) -> str:
    """Read one Debian control value such as ``Maintainer`` using ``dpkg-deb``."""
    return inspector.text(
        [inspector.command, "--field", str(inspector.package), field], field
    )


def _copyright_fingerprint(contents: bytes) -> str:
    """Show bytes as SHA-256 plus size, e.g. ``b"ISC"`` as a 3-byte value."""
    return f"sha256:{hashlib.sha256(contents).hexdigest()} ({len(contents)} bytes)"


def _copyright_member_path(package_name: str) -> pathlib.PurePosixPath:
    """Map ``netsuke`` to its Debian copyright member path."""
    invalid_name_issue = PackageValidationIssue.PACKAGE_NAME
    if not package_name or package_name in {".", ".."}:
        raise PackageValidationError(invalid_name_issue, (package_name,))
    if any(character in package_name for character in ("/", "\\")):
        raise PackageValidationError(invalid_name_issue, (package_name,))
    return pathlib.PurePosixPath("usr/share/doc", package_name, "copyright")


def _unique_copyright_member(
    archive: tarfile.TarFile,
    member_path: pathlib.PurePosixPath,
    package_name: str,
    expected: bytes,
) -> tarfile.TarInfo | None:
    """Select the sole Debian copyright member, or return ``None`` if absent."""
    matching = [
        member
        for member in archive.getmembers()
        if pathlib.PurePosixPath(member.name) == member_path
    ]
    if len(matching) > 1:
        raise PackageValidationError(
            PackageValidationIssue.COPYRIGHT_COUNT,
            (
                package_name,
                _copyright_fingerprint(expected),
                f"{len(matching)} members",
            ),
        )
    return matching[0] if matching else None


def _read_copyright_member(
    archive: tarfile.TarFile,
    member_path: pathlib.PurePosixPath,
    package_name: str,
    expected: bytes,
) -> bytes | None:
    """Read bytes or return ``None`` if the member is absent.

    Returns
    -------
    bytes | None: Copyright bytes, or ``None`` when absent.

    Raises
    ------
    PackageValidationError
        For duplicate, non-regular, or unreadable members.
    """
    member = _unique_copyright_member(archive, member_path, package_name, expected)
    if member is None:
        return None
    if not member.isfile():
        raise PackageValidationError(
            PackageValidationIssue.COPYRIGHT_FILE,
            (package_name, _copyright_fingerprint(expected)),
        )
    contents = archive.extractfile(member)
    if contents is None:
        raise PackageValidationError(
            PackageValidationIssue.COPYRIGHT_READ,
            (package_name, _copyright_fingerprint(expected)),
        )
    with contents:
        return contents.read()


def _read_debian_copyright(
    inspector: PackageInspector, package_name: str, expected: bytes
) -> bytes | None:
    """Read Debian's copyright member safely, returning ``None`` when missing."""
    member_path = _copyright_member_path(package_name)
    archive_contents = inspector.run(
        [inspector.command, "--fsys-tarfile", str(inspector.package)], "copyright"
    )
    try:
        with tarfile.open(fileobj=io.BytesIO(archive_contents), mode="r:*") as archive:
            return _read_copyright_member(
                archive, member_path, inspector.package.name, expected
            )
    except tarfile.TarError as error:
        raise PackageValidationError(
            PackageValidationIssue.INVALID_ARCHIVE, (inspector.package.name, error)
        ) from error


def _record_comparison(
    errors: list[str], field_label: str, expected: str, actual: str
) -> None:
    """Report an empty or unequal field with both expected and actual values."""
    if actual and actual == expected:
        return
    outcome = "is empty" if not actual else "does not match"
    errors.append(f"{field_label} {outcome}: expected {expected!r}; actual {actual!r}")


def _record_copyright_comparison(
    errors: list[str], package_name: str, expected: bytes, actual: bytes | None
) -> None:
    """Report missing, empty or differing Debian licence bytes by fingerprint."""
    if actual and actual == expected:
        return
    outcome = {None: "is missing", b"": "is empty"}.get(actual, "does not match")
    actual_value = "missing" if actual is None else _copyright_fingerprint(actual)
    errors.append(
        f"{package_name}: field Debian copyright {outcome}: "
        f"expected {_copyright_fingerprint(expected)}; actual {actual_value}"
    )


def _validate_debian(
    inspector: PackageInspector,
    package_name: str,
    metadata: cargo_meta.PackageMetadata,
    licence_contents: bytes,
) -> list[str]:
    """Compare Debian ``Maintainer``, ``Homepage``, ``Description`` and copyright."""
    expected_fields = {
        "Maintainer": metadata["maintainer"],
        "Homepage": metadata["homepage"],
        "Description": metadata["description"],
    }
    errors: list[str] = []
    for field, expected in expected_fields.items():
        try:
            actual = _read_debian_field(inspector, field)
        except PackageValidationError as error:
            errors.append(str(error))
        else:
            _record_comparison(
                errors, f"{inspector.package.name}: field {field}", expected, actual
            )
    try:
        actual_copyright = _read_debian_copyright(
            inspector, package_name, licence_contents
        )
    except PackageValidationError as error:
        errors.append(str(error))
    else:
        _record_copyright_comparison(
            errors, inspector.package.name, licence_contents, actual_copyright
        )
    return errors


def _validate_rpm(
    inspector: PackageInspector, metadata: cargo_meta.PackageMetadata
) -> list[str]:
    """Compare RPM tags, e.g. ``read_rpm_tag(inspector, "LICENSE")`` reads ISC."""
    expected_fields = {
        "PACKAGER": metadata["maintainer"],
        "URL": metadata["homepage"],
        "LICENSE": metadata["license"],
        "SUMMARY": metadata["description"],
        "DESCRIPTION": metadata["description"],
    }
    errors: list[str] = []
    for tag, expected in expected_fields.items():
        try:
            actual = read_rpm_tag(inspector, tag)
        except PackageValidationError as error:
            errors.append(str(error))
        else:
            _record_comparison(
                errors, f"{inspector.package.name}: field {tag}", expected, actual
            )
    return errors


def validate_linux_package_metadata(
    request: _PackageValidationRequest,
    *,
    runner: SubprocessRunner | None = None,
) -> list[str]:
    """Validate built packages against Cargo metadata.

    Example: ``validate_linux_package_metadata(request)`` returns ``[]`` on a match.

    Returns
    -------
    list[str]: One diagnostic per mismatch, or an empty list when packages match.
    """
    metadata = cargo_meta.read_package_metadata(request.manifest)
    debian_package, rpm_package = _package_files(request.dist)
    expected_licence = request.licence_file.read_bytes()
    selected_runner = runner if runner is not None else subprocess.run
    debian_inspector = PackageInspector(
        _required_tool("dpkg-deb"), debian_package, selected_runner
    )
    rpm_command = _required_tool("rpm")
    errors = _validate_debian(
        debian_inspector,
        request.package_name,
        metadata,
        expected_licence,
    )
    try:
        with staged_rpm_copy(rpm_package) as private_directory:
            rpm_inspector = PackageInspector(
                rpm_command, rpm_package, selected_runner, private_directory
            )
            errors.extend(_validate_rpm(rpm_inspector, metadata))
    except PackageValidationError as error:
        errors.append(str(error))
    return errors


def main(
    argv: list[str] | None = None,
    *,
    runner: SubprocessRunner | None = None,
) -> int:
    """Run validation; matching package headers make ``main([...])`` return ``0``.

    Returns
    -------
    int: ``0`` when package metadata matches, otherwise ``1``.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=pathlib.Path, required=True)
    parser.add_argument("--manifest", type=pathlib.Path, required=True)
    parser.add_argument("--package-name", required=True)
    parser.add_argument("--license-file", type=pathlib.Path, required=True)
    arguments = parser.parse_args(argv)
    request = _PackageValidationRequest(
        arguments.dist,
        arguments.manifest,
        arguments.package_name,
        arguments.license_file,
    )
    try:
        errors = validate_linux_package_metadata(request, runner=runner)
    except (OSError, cargo_meta.PackageMetadataError, PackageValidationError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    if errors:
        print("\n".join(f"error: {error}" for error in errors), file=sys.stderr)
        return 1
    print("ok: Debian and RPM package metadata match Cargo.toml")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
