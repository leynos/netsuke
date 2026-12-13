"""Load and validate the provenance manifest for the vendored OrthoConfig guides.

The manifest records where each byte-for-byte import came from, which local
digest protects it, and where a relative link whose target stays upstream must
point. This module owns validation and loading; the model it produces lives in
``ortho_config_guide_model``.
"""

import json
import pathlib
import re
import typing as typ

from ortho_config_guide_model import (
    Guide,
    GuideError,
    LinkKind,
    Manifest,
    UpstreamDestination,
)

if typ.TYPE_CHECKING:
    import collections.abc as cabc

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST_PATH = pathlib.Path("docs/ortho-config/provenance.json")
COMMIT_PATTERN = re.compile(r"^[0-9a-f]{40}$")
DIGEST_PATTERN = re.compile(r"^[0-9a-f]{64}$")
COMMIT_RULE = (COMMIT_PATTERN, "a full lowercase commit SHA")
DIGEST_RULE = (DIGEST_PATTERN, "a lowercase SHA-256 digest")


def _expect_object(mapping: object, context: str) -> dict[str, object]:
    """Return a JSON object or raise a guide diagnostic.

    Returns
    -------
    dict[str, object]
        The accepted JSON object.

    Raises
    ------
    GuideError
        If the value is not a JSON object.
    """
    if not isinstance(mapping, dict):
        detail = f"{context} must be a JSON object"
        raise GuideError(detail)
    return mapping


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
    value = _expect_object(mapping, context).get(key)
    if not isinstance(value, str) or not value:
        detail = f"{context}: {key!r} must be a non-empty string"
        raise GuideError(detail)
    return value


def _required_pattern(
    mapping: object,
    key: str,
    context: str,
    rule: tuple[re.Pattern[str], str],
) -> str:
    """Return one required string that matches ``rule``.

    Returns
    -------
    str
        The accepted value.

    Raises
    ------
    GuideError
        If the value does not match the rule's pattern.
    """
    pattern, description = rule
    value = _required_string(mapping, key, context)
    if not pattern.fullmatch(value):
        detail = f"{context}: {key!r} must be {description}"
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
        If the path is absolute, carries a platform anchor, or contains a
        ``..`` component.
    """
    path = pathlib.Path(value)
    pure = pathlib.PurePosixPath(path.as_posix())
    windows = pathlib.PureWindowsPath(value)
    is_anchored = path.is_absolute() or bool(windows.anchor)
    if is_anchored or ".." in pure.parts:
        detail = (
            f"{context}: {field} {value!r} must be repository-relative "
            "without '..' or a platform anchor"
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
        source_commit=_required_pattern(item, "source_commit", context, COMMIT_RULE),
        link_commit=_required_pattern(item, "link_commit", context, COMMIT_RULE),
        upstream_sha256=_required_pattern(
            item, "upstream_sha256", context, DIGEST_RULE
        ),
        pristine_sha256=_required_pattern(
            item, "pristine_sha256", context, DIGEST_RULE
        ),
    )


def _load_destination(item: object, context: str) -> tuple[str, UpstreamDestination]:
    """Load and validate one upstream destination entry.

    Returns
    -------
    tuple[str, UpstreamDestination]
        The relative link spelling and its validated target.

    Raises
    ------
    GuideError
        If a field is missing or the kind is unknown.
    """
    link = _required_string(item, "link", context)
    path = _required_string(item, "path", context)
    kind_value = _required_string(item, "kind", context)
    try:
        kind = LinkKind(kind_value)
    except ValueError as error:
        detail = f"{context}: unknown kind {kind_value!r}"
        raise GuideError(detail) from error
    return link, UpstreamDestination(path=path, kind=kind)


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
        link, destination = _load_destination(item, item_context)
        if link in destinations:
            detail = f"{item_context}: duplicate link {link!r}"
            raise GuideError(detail)
        destinations[link] = destination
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
    guides = tuple(
        _load_guide(item, f"{context}: guides[{index}]", generated_root)
        for index, item in enumerate(value)
    )
    seen: dict[pathlib.Path, pathlib.Path] = {}
    for guide in guides:
        earlier = seen.get(guide.generated)
        if earlier is not None:
            detail = (
                f"{context}: {guide.pristine} and {earlier} share generated "
                f"path {guide.generated.as_posix()!r}"
            )
            raise GuideError(detail)
        seen[guide.generated] = guide.pristine
    return guides


def _read_manifest(manifest_path: pathlib.Path) -> object:
    """Read and decode the manifest JSON.

    Returns
    -------
    object
        The decoded JSON value.

    Raises
    ------
    GuideError
        If the file is unreadable, not UTF-8, or not valid JSON.
    """
    try:
        return json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError) as error:
        detail = f"cannot read {manifest_path}: {error}"
        raise GuideError(detail) from error
    except json.JSONDecodeError as error:
        detail = f"{manifest_path} is not valid JSON: {error}"
        raise GuideError(detail) from error


def _load_generated_directory(
    raw: dict[str, object], manifest_path: pathlib.Path
) -> pathlib.Path:
    """Load and validate the generated directory path.

    Returns
    -------
    pathlib.Path
        The repository-relative generated directory.
    """
    return _repository_relative(
        _required_string(raw, "generated_directory", str(manifest_path)),
        str(manifest_path),
        "generated_directory",
    )


def _load_aliases(value: object, context: pathlib.Path) -> dict[str, str]:
    """Load and validate the local filename alias table.

    Returns
    -------
    dict[str, str]
        Alias to generated filename mapping.

    Raises
    ------
    GuideError
        If the table is not an object of string pairs.
    """
    if not isinstance(value, dict):
        detail = f"{context}: 'local_aliases' must be an object"
        raise GuideError(detail)
    aliases: dict[str, str] = {}
    for key, item in value.items():
        if not isinstance(key, str) or not isinstance(item, str):
            detail = f"{context}: 'local_aliases' must map strings to strings"
            raise GuideError(detail)
        aliases[key] = item
    return aliases


def _check_aliases(
    aliases: dict[str, str], guides: cabc.Sequence[Guide], context: pathlib.Path
) -> None:
    """Reject an alias that names no generated guide."""
    generated = {pathlib.PurePosixPath(guide.generated).name for guide in guides}
    for alias, target in aliases.items():
        if target not in generated:
            detail = (
                f"{context}: local alias {alias!r} names {target!r}, "
                "which no guide generates"
            )
            raise GuideError(detail)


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
    raw = _expect_object(_read_manifest(manifest_path), str(manifest_path))
    generated_directory = _load_generated_directory(raw, manifest_path)
    guides = _load_guides(raw.get("guides"), manifest_path, generated_directory)
    if not guides:
        detail = f"{manifest_path}: 'guides' must not be empty"
        raise GuideError(detail)
    local_aliases = _load_aliases(raw.get("local_aliases", {}), manifest_path)
    _check_aliases(local_aliases, guides, manifest_path)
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
