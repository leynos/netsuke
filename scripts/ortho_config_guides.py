#!/usr/bin/env python3
"""Generate navigable copies of the vendored OrthoConfig guides.

The five OrthoConfig documents under ``docs/`` are imported byte-for-byte from
upstream releases, so their relative links are written for the upstream
repository layout and do not resolve here. This module leaves those imports
untouched and generates reader-facing copies under ``docs/ortho-config/`` using
the upstream filenames. A destination with a local copy becomes the generated
sibling; a destination that stays upstream becomes an immutable ``github.com``
URL at the commit recorded in ``docs/ortho-config/provenance.json``.

Examples
--------
Regenerate the copies from the repository root:

.. code-block:: console

    $ python3 scripts/ortho_config_guides.py --write

Verify that the committed copies and the pristine imports are current:

.. code-block:: console

    $ python3 scripts/ortho_config_guides.py --check
"""

import argparse
import hashlib
import pathlib
import subprocess  # ruff: ignore[suspicious-subprocess-import] - the boundary is deliberate.
import sys
import tempfile

from ortho_config_guide_links import generate_copy
from ortho_config_guide_manifest import REPO_ROOT, load_manifest
from ortho_config_guide_model import Guide, GuideError, Manifest

#: Formatter pinned by the repository's `check-fmt` gate.
MDFIX = "mdtablefix"
MDFIX_OPTIONS = ("--wrap", "--renumber", "--breaks", "--ellipsis", "--fences")
#: A hung formatter must not hold a gate open indefinitely.
FORMAT_TIMEOUT_SECONDS = 300


def file_sha256(path: pathlib.Path) -> str:
    """Return the lowercase SHA-256 digest of a file's bytes."""
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify_pristine(manifest: Manifest) -> None:
    """Raise when any pristine import differs from its recorded digest.

    Raises
    ------
    GuideError
        If a pristine import is unreadable or has a different digest.
    """
    mismatches: list[str] = []
    for guide in manifest.guides:
        path = manifest.root / guide.pristine
        try:
            actual = file_sha256(path)
        except OSError as error:
            detail = f"cannot read pristine import {guide.pristine}: {error}"
            raise GuideError(detail) from error
        if actual != guide.pristine_sha256:
            mismatches.append(
                f"{guide.pristine}: SHA-256 is {actual}, expected "
                f"{guide.pristine_sha256}; restore it with `git checkout -- "
                f"{guide.pristine}` or record a new import deliberately"
            )
    if mismatches:
        raise GuideError("\n".join(mismatches))


def _require_contained_generated_root(manifest: Manifest) -> pathlib.Path:
    """Return the resolved generated directory, confined to the repository."""
    repository_root = manifest.root.resolve()
    generated_root = (manifest.root / manifest.generated_directory).resolve()
    if (
        not generated_root.is_relative_to(repository_root)
        or generated_root == repository_root
    ):
        detail = (
            f"{manifest.generated_directory} resolves outside the repository: "
            f"{generated_root}"
        )
        raise GuideError(detail)
    return generated_root


def _refuse_pristine_overwrite(manifest: Manifest, resolved: pathlib.Path) -> None:
    """Refuse a destination that names a pristine import."""
    for guide in manifest.guides:
        if resolved == (manifest.root / guide.pristine).resolve():
            detail = f"refusing to overwrite pristine import {guide.pristine}"
            raise GuideError(detail)


def _ensure_generated_path(manifest: Manifest, destination: pathlib.Path) -> None:
    """Refuse to write outside the generated directory or over an import."""
    generated_root = _require_contained_generated_root(manifest)
    resolved = destination.resolve()
    if not resolved.is_relative_to(generated_root) or resolved == generated_root:
        detail = (
            f"refusing to write outside {manifest.generated_directory}: {destination}"
        )
        raise GuideError(detail)
    _refuse_pristine_overwrite(manifest, resolved)


def _run_formatter(
    command: list[str], mdtablefix: str
) -> subprocess.CompletedProcess[str]:
    """Run the formatter and translate process failures into guide errors.

    Returns
    -------
    subprocess.CompletedProcess[str]
        The completed formatter process.

    Raises
    ------
    GuideError
        If the formatter cannot be launched or exceeds its deadline.
    """
    try:
        # The argv is composed from repository-owned paths only, so no
        # untrusted input reaches the child process.
        return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - shell is False.
            command,
            capture_output=True,
            text=True,
            check=False,
            timeout=FORMAT_TIMEOUT_SECONDS,
        )
    except OSError as error:
        detail = f"cannot run {mdtablefix}: {error}; install mdtablefix 0.6.0 or later"
        raise GuideError(detail) from error
    except subprocess.TimeoutExpired as error:
        detail = f"{mdtablefix} did not finish within {FORMAT_TIMEOUT_SECONDS} seconds"
        raise GuideError(detail) from error


def format_paths(paths: list[pathlib.Path], mdtablefix: str = MDFIX) -> None:
    """Run the selected Markdown formatter over ``paths``.

    Parameters
    ----------
    paths
        Files to format in place.
    mdtablefix
        Formatter executable selected by the caller.

    Raises
    ------
    GuideError
        If the formatter cannot be run, exits non-zero, or times out.
    """
    if not paths:
        return
    command = [
        mdtablefix,
        "--in-place",
        *MDFIX_OPTIONS,
        *(str(path) for path in paths),
    ]
    result = _run_formatter(command, mdtablefix)
    if result.returncode != 0:
        detail = f"{mdtablefix} failed:\n{result.stderr}"
        raise GuideError(detail)


def _stage_guides(
    manifest: Manifest, directory: pathlib.Path
) -> dict[pathlib.Path, pathlib.Path]:
    """Write raw generated content into ``directory`` and return staged paths.

    Returns
    -------
    dict[pathlib.Path, pathlib.Path]
        Final destination to staged file mapping.

    Raises
    ------
    GuideError
        If a staged copy cannot be written.
    """
    staged: dict[pathlib.Path, pathlib.Path] = {}
    for guide in manifest.guides:
        destination = manifest.root / guide.generated
        _ensure_generated_path(manifest, destination)
        path = directory / pathlib.PurePosixPath(guide.generated).name
        try:
            path.write_text(
                generate_copy(guide, manifest),
                encoding="utf-8",
                newline="\n",
            )
        except OSError as error:
            detail = f"cannot stage {guide.generated}: {error}"
            raise GuideError(detail) from error
        staged[destination] = path
    return staged


def write_guides(
    manifest: Manifest, mdtablefix: str = MDFIX
) -> tuple[pathlib.Path, ...]:
    """Write every generated copy and verify the imports stayed unchanged.

    The raw output is staged, formatted, and only then moved into place, so a
    formatter failure leaves the tree unchanged.

    Parameters
    ----------
    manifest
        Provenance manifest to generate from.
    mdtablefix
        Formatter executable selected by the caller.

    Returns
    -------
    tuple[pathlib.Path, ...]
        Absolute paths of the files written.

    Raises
    ------
    GuideError
        If generation fails, a destination is refused, formatting fails, or a
        pristine digest changed.
    """
    with tempfile.TemporaryDirectory(
        prefix="ortho-config-guides-", dir=manifest.root
    ) as temporary_directory:
        staged = _stage_guides(manifest, pathlib.Path(temporary_directory))
        format_paths(list(staged.values()), mdtablefix)
        verify_pristine(manifest)
        for destination, path in staged.items():
            try:
                destination.parent.mkdir(parents=True, exist_ok=True)
                path.replace(destination)
            except OSError as error:
                detail = f"cannot write {destination}: {error}"
                raise GuideError(detail) from error
    return tuple(staged)


def _first_difference(actual: str, expected: str) -> int:
    """Return the first one-based line number where two documents differ."""
    actual_lines = actual.splitlines()
    expected_lines = expected.splitlines()
    for number, (left, right) in enumerate(
        zip(actual_lines, expected_lines, strict=False), start=1
    ):
        if left != right:
            return number
    return min(len(actual_lines), len(expected_lines)) + 1


def _compare_copy(
    guide: Guide,
    destination: pathlib.Path,
    expected_path: pathlib.Path,
    problems: list[str],
) -> None:
    """Append a problem when one committed copy is missing or stale."""
    if not destination.exists():
        problems.append(f"{guide.generated}: missing; run `make ortho-config-guides`")
        return
    try:
        actual_bytes = destination.read_bytes()
        expected_bytes = expected_path.read_bytes()
    except OSError as error:
        problems.append(f"{guide.generated}: cannot be read: {error}")
        return
    if actual_bytes == expected_bytes:
        return
    actual = actual_bytes.decode("utf-8", errors="replace")
    expected = expected_bytes.decode("utf-8", errors="replace")
    if actual.splitlines() == expected.splitlines():
        problems.append(
            f"{guide.generated}: byte content differs; run `make ortho-config-guides`"
        )
        return
    line = _first_difference(actual, expected)
    problems.append(
        f"{guide.generated}: differs at line {line}; run `make ortho-config-guides`"
    )


def check(manifest: Manifest, mdtablefix: str = MDFIX) -> None:
    """Raise when an import digest or a generated copy is stale.

    Parameters
    ----------
    manifest
        Provenance manifest to verify.
    mdtablefix
        Formatter executable selected by the caller.

    Raises
    ------
    GuideError
        If a pristine import changed, formatting failed, or a generated copy
        is missing or differs from freshly generated content.
    """
    verify_pristine(manifest)
    problems: list[str] = []
    with tempfile.TemporaryDirectory(
        prefix="ortho-config-guides-check-", dir=manifest.root
    ) as temporary_directory:
        staged = _stage_guides(manifest, pathlib.Path(temporary_directory))
        format_paths(list(staged.values()), mdtablefix)
        for guide in manifest.guides:
            destination = manifest.root / guide.generated
            _compare_copy(guide, destination, staged[destination], problems)
    if problems:
        raise GuideError("\n".join(problems))


def _build_parser() -> argparse.ArgumentParser:
    """Build the command-line parser."""
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--write", action="store_true", help="regenerate the reader-facing copies"
    )
    mode.add_argument(
        "--check",
        action="store_true",
        help="verify the imports and generated copies are current (default)",
    )
    mode.add_argument(
        "--check-pristine",
        action="store_true",
        help="verify only the pristine import digests",
    )
    parser.add_argument(
        "--root",
        type=pathlib.Path,
        default=REPO_ROOT,
        help="repository root to read from (testing seam)",
    )
    parser.add_argument(
        "--mdtablefix",
        default=MDFIX,
        help="Markdown formatter executable (default: mdtablefix)",
    )
    return parser


def _run_mode(args: argparse.Namespace, manifest: Manifest) -> None:
    """Run the generation or verification mode selected on the command line."""
    if args.write:
        for path in write_guides(manifest, args.mdtablefix):
            print(f"wrote {path.relative_to(args.root)}")
    elif args.check_pristine:
        verify_pristine(manifest)
        print("ok: pristine OrthoConfig imports match their digests.")
    else:
        check(manifest, args.mdtablefix)
        print("ok: OrthoConfig guide copies are current.")


def main(argv: list[str] | None = None) -> int:
    """Run the requested generation or verification mode."""
    args = _build_parser().parse_args(argv)
    try:
        _run_mode(args, load_manifest(args.root))
    except GuideError as error:
        print(f"ortho-config-guides: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
