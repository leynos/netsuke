"""Load and validate the provenance manifest for the vendored OrthoConfig guides.

The manifest records where each byte-for-byte import came from, which local
digest protects it, and where a relative link whose target stays upstream must
point. This module owns validation and loading; the model it produces lives in
``ortho_config_guide_model``.
"""

import json
import pathlib
import re

from ortho_config_guide_model import (
    Guide,
    GuideError,
    LinkKind,
    Manifest,
    UpstreamDestination,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST_PATH = pathlib.Path("docs/ortho-config/provenance.json")
COMMIT_PATTERN = re.compile(r"^[0-9a-f]{40}$")
DIGEST_PATTERN = re.compile(r"^[0-9a-f]{64}$")


def _required_string(mapping: object, key: str, context: str) -> str:
    """Return one required non-empty string from a JSON object.

    Returns
    -------
    str
        The accepted non-empty string value.

    Raises
    ------
    GuideError
        If the value is missing, not a string, or empty.
    """
    if not isinstance(mapping, dict):
        detail = f"{context} must be a JSON object"
        raise GuideError(detail)
    value = mapping.get(key)
    if not isinstance(value, str) or not value:
        detail = f"{context}: {key!r} must be a non-empty string"
        raise GuideError(detail)
    return value


def _optional_string(mapping: object, key: str, context: str) -> str | None:
    """Return one optional string from a JSON object.

    Returns
    -------
    str | None
        The string value, or ``None`` when the key is absent.

    Raises
    ------
    GuideError
        If the value is present but not a string.
    """
    if not isinstance(mapping, dict):
        detail = f"{context} must be a JSON object"
        raise GuideError(detail)
    value = mapping.get(key)
    if value is None:
        return None
    if not isinstance(value, str):
        detail = f"{context}: {key!r} must be a string"
        raise GuideError(detail)
    return value


def _required_commit(mapping: object, key: str, context: str) -> str:
    """Return one full lowercase commit SHA from a JSON object.

    Returns
    -------
    str
        The accepted commit SHA.

    Raises
    ------
    GuideError
        If the value is not a full lowercase commit SHA.
    """
    value = _required_string(mapping, key, context)
    if not COMMIT_PATTERN.match(value):
        detail = f"{context}: {key!r} must be a full lowercase commit SHA"
        raise GuideError(detail)
    return value


def _required_digest(mapping: object, key: str, context: str) -> str:
    """Return one lowercase SHA-256 digest from a JSON object.

    Returns
    -------
    str
        The accepted digest.

    Raises
    ------
    GuideError
        If the value is not a lowercase SHA-256 digest.
    """
    value = _required_string(mapping, key, context)
    if not DIGEST_PATTERN.match(value):
        detail = f"{context}: {key!r} must be a lowercase SHA-256 digest"
        raise GuideError(detail)
    return value


def _repository_relative(value: str, context: str, field: str) -> pathlib.Path:
    """Return a repository-relative path that does not traverse upwards.

    Returns
    -------
    pathlib.Path
        The validated path.

    Raises
    ------
    GuideError
        If the path is absolute or contains a ``..`` component.
    """
    path = pathlib.Path(value)
    pure = pathlib.PurePosixPath(path.as_posix())
    if path.is_absolute() or ".." in pure.parts:
        detail = (
            f"{context}: {field} {value!r} must be repository-relative without '..'"
        )
        raise GuideError(detail)
    return path


def _check_generated_path(
    generated: pathlib.Path,
    generated_root: pathlib.PurePosixPath,
    context: str,
) -> None:
    """Reject a generated path that is not a direct child of its directory.

    The generated copies use sibling-relative links and a one-level provenance
    link, so a nested destination would silently point at the wrong file.

    Raises
    ------
    GuideError
        If ``generated`` traverses upwards or is not a direct child of
        ``generated_root``.
    """
    _repository_relative(generated.as_posix(), context, "generated")
    parent = pathlib.PurePosixPath(generated.as_posix()).parent
    if parent != generated_root:
        detail = (
            f"{context}: generated path {generated} must be a direct child of "
            f"{generated_root}"
        )
        raise GuideError(detail)


def _load_guide(
    item: object, context: str, generated_root: pathlib.PurePosixPath
) -> Guide:
    """Load and validate one guide entry.

    Returns
    -------
    Guide
        The validated guide.
    """
    pristine = _repository_relative(
        _required_string(item, "pristine", context), context, "pristine"
    )
    generated = _repository_relative(
        _required_string(item, "generated", context), context, "generated"
    )
    _check_generated_path(generated, generated_root, context)
    return Guide(
        pristine=pristine,
        generated=generated,
        upstream_path=_required_string(item, "upstream_path", context),
        source_tag=_required_string(item, "source_tag", context),
        source_commit=_required_commit(item, "source_commit", context),
        link_commit=_required_commit(item, "link_commit", context),
        upstream_sha256=_required_digest(item, "upstream_sha256", context),
        pristine_sha256=_required_digest(item, "pristine_sha256", context),
        note=_optional_string(item, "note", context),
    )


def _load_destinations(
    value: object, context: pathlib.Path
) -> dict[str, UpstreamDestination]:
    """Load and validate the upstream destination table.

    Returns
    -------
    dict[str, UpstreamDestination]
        Validated destinations keyed by the relative link spelling.

    Raises
    ------
    GuideError
        If the table is malformed, repeats a link, or names an unknown kind.
    """
    if not isinstance(value, list):
        detail = f"{context}: 'upstream_destinations' must be a list"
        raise GuideError(detail)
    destinations: dict[str, UpstreamDestination] = {}
    for index, item in enumerate(value):
        item_context = f"{context}: upstream_destinations[{index}]"
        link = _required_string(item, "link", item_context)
        path = _required_string(item, "path", item_context)
        kind_value = _required_string(item, "kind", item_context)
        try:
            kind = LinkKind(kind_value)
        except ValueError as error:
            detail = f"{item_context}: unknown kind {kind_value!r}"
            raise GuideError(detail) from error
        if link in destinations:
            detail = f"{item_context}: duplicate link {link!r}"
            raise GuideError(detail)
        destinations[link] = UpstreamDestination(path=path, kind=kind)
    return destinations


def _load_guides(
    value: object, context: pathlib.Path, generated_directory: pathlib.Path
) -> tuple[Guide, ...]:
    """Load and validate the guide table.

    Returns
    -------
    tuple[Guide, ...]
        Validated guides in manifest order.

    Raises
    ------
    GuideError
        If the table is not a list or an entry is invalid.
    """
    if not isinstance(value, list):
        detail = f"{context}: 'guides' must be a list"
        raise GuideError(detail)
    generated_root = pathlib.PurePosixPath(generated_directory.as_posix())
    return tuple(
        _load_guide(item, f"{context}: guides[{index}]", generated_root)
        for index, item in enumerate(value)
    )


def _read_manifest(manifest_path: pathlib.Path) -> dict[str, object]:
    """Read and decode the manifest JSON object.

    Returns
    -------
    dict[str, object]
        The decoded manifest object.

    Raises
    ------
    GuideError
        If the file is unreadable, not UTF-8, not JSON, or not an object.
    """
    try:
        raw = json.loads(manifest_path.read_text(encoding="utf-8"))
    except OSError as error:
        detail = f"cannot read {manifest_path}: {error}"
        raise GuideError(detail) from error
    except UnicodeError as error:
        detail = f"{manifest_path} is not valid UTF-8: {error}"
        raise GuideError(detail) from error
    except json.JSONDecodeError as error:
        detail = f"{manifest_path} is not valid JSON: {error}"
        raise GuideError(detail) from error
    if not isinstance(raw, dict):
        detail = f"{manifest_path} must contain a JSON object"
        raise GuideError(detail)
    return raw


def load_manifest(root: pathlib.Path = REPO_ROOT) -> Manifest:
    """Load and validate the guide provenance manifest under ``root``.

    Parameters
    ----------
    root
        Repository root holding ``docs/ortho-config/provenance.json``.

    Returns
    -------
    Manifest
        Validated guide and destination definitions.

    Raises
    ------
    GuideError
        If the manifest is missing, malformed, or records an invalid value.
    """
    manifest_path = root / MANIFEST_PATH
    raw = _read_manifest(manifest_path)
    generated_directory = _repository_relative(
        _required_string(raw, "generated_directory", str(manifest_path)),
        str(manifest_path),
        "generated_directory",
    )
    guides = _load_guides(raw.get("guides"), manifest_path, generated_directory)
    if not guides:
        detail = f"{manifest_path}: 'guides' must not be empty"
        raise GuideError(detail)
    aliases = raw.get("local_aliases", {})
    if not isinstance(aliases, dict):
        detail = f"{manifest_path}: 'local_aliases' must be an object"
        raise GuideError(detail)
    local_aliases: dict[str, str] = {}
    for key, value in aliases.items():
        if not isinstance(key, str) or not isinstance(value, str):
            detail = f"{manifest_path}: 'local_aliases' must map strings to strings"
            raise GuideError(detail)
        local_aliases[key] = value
    return Manifest(
        root=root,
        generated_directory=generated_directory,
        blob_template=_required_string(raw, "blob_template", str(manifest_path)),
        tree_template=_required_string(raw, "tree_template", str(manifest_path)),
        destinations=_load_destinations(
            raw.get("upstream_destinations"), manifest_path
        ),
        local_aliases=local_aliases,
        guides=guides,
    )
