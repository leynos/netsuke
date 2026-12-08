"""Load the provenance manifest for the vendored OrthoConfig guides.

The manifest records where each byte-for-byte import came from, which local
digest protects it, and where a relative link whose target stays upstream must
point. Keeping this data outside the generator lets a reader audit the mapping
and lets the tests assert the recorded evidence independently.
"""

import dataclasses
import enum
import json
import pathlib
import re

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST_PATH = pathlib.Path("docs/ortho-config/provenance.json")
COMMIT_PATTERN = re.compile(r"^[0-9a-f]{40}$")
DIGEST_PATTERN = re.compile(r"^[0-9a-f]{64}$")


class GuideError(Exception):
    """Describe an invalid manifest, rejected link, or stale generated copy."""


class LinkKind(enum.StrEnum):
    """Name the upstream URL shape used for a destination.

    Attributes
    ----------
    FILE
        A file uses the ``blob`` URL form.
    DIRECTORY
        A directory uses the ``tree`` URL form.
    """

    FILE = "file"
    DIRECTORY = "directory"


@dataclasses.dataclass(frozen=True, slots=True)
class UpstreamDestination:
    """Describe one relative link whose target stays in the upstream repository.

    Attributes
    ----------
    link
        Relative destination exactly as it appears in the imported guide.
    path
        Repository-relative path of the target in the upstream repository.
    kind
        Whether the target is a file or a directory.
    """

    link: str
    path: str
    kind: LinkKind


@dataclasses.dataclass(frozen=True, slots=True)
class Guide:
    """Describe one pristine import and the generated copy built from it.

    Attributes
    ----------
    pristine
        Repository-relative path of the byte-for-byte imported guide.
    generated
        Repository-relative path of the reader-facing copy.
    upstream_path
        Upstream repository-relative path the import was copied from.
    source_tag
        Upstream release tag the import was copied from.
    source_commit
        Commit that the release tag resolved to when the import was recorded.
    link_commit
        Immutable commit used for links to files that stay upstream.
    upstream_sha256
        SHA-256 of the upstream document at ``source_commit``.
    pristine_sha256
        SHA-256 of the local import; equal to ``upstream_sha256`` unless
        ``note`` explains a deliberate import-time adaptation.
    note
        Optional provenance note for a document that is not byte-for-byte.
    """

    pristine: pathlib.Path
    generated: pathlib.Path
    upstream_path: str
    source_tag: str
    source_commit: str
    link_commit: str
    upstream_sha256: str
    pristine_sha256: str
    note: str | None = None


@dataclasses.dataclass(frozen=True, slots=True)
class Manifest:
    """Hold the validated provenance manifest for the vendored guides.

    Attributes
    ----------
    root
        Repository root all relative paths are resolved against.
    generated_directory
        Repository-relative directory holding the generated copies.
    blob_template
        URL template for a file at an immutable commit.
    tree_template
        URL template for a directory at an immutable commit.
    destinations
        Relative link to upstream destination mapping.
    local_aliases
        Local filename aliases that resolve to a generated guide.
    guides
        The five imports and their generated destinations.
    """

    root: pathlib.Path
    generated_directory: pathlib.Path
    blob_template: str
    tree_template: str
    destinations: dict[str, UpstreamDestination]
    local_aliases: dict[str, str]
    guides: tuple[Guide, ...]

    def local_names(self) -> dict[str, str]:
        """Map upstream guide filenames to generated filenames.

        Returns
        -------
        dict[str, str]
            Filename mapping including the recorded local aliases.
        """
        names = {
            pathlib.PurePosixPath(guide.upstream_path).name: (
                pathlib.PurePosixPath(guide.generated).name
            )
            for guide in self.guides
        }
        names.update(self.local_aliases)
        return names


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


def _check_generated_path(
    generated: pathlib.Path,
    generated_root: pathlib.PurePosixPath,
    context: str,
) -> None:
    """Reject a generated path that sits outside the generated directory.

    Raises
    ------
    GuideError
        If ``generated`` is not below ``generated_root``.
    """
    parents = pathlib.PurePosixPath(generated.as_posix()).parents
    if generated_root not in parents:
        detail = (
            f"{context}: generated path {generated} must sit under {generated_root}"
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
    pristine = pathlib.Path(_required_string(item, "pristine", context))
    generated = pathlib.Path(_required_string(item, "generated", context))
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
        destinations[link] = UpstreamDestination(link=link, path=path, kind=kind)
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
    try:
        raw = json.loads(manifest_path.read_text(encoding="utf-8"))
    except OSError as error:
        detail = f"cannot read {manifest_path}: {error}"
        raise GuideError(detail) from error
    except json.JSONDecodeError as error:
        detail = f"{manifest_path} is not valid JSON: {error}"
        raise GuideError(detail) from error
    if not isinstance(raw, dict):
        detail = f"{manifest_path} must contain a JSON object"
        raise GuideError(detail)
    generated_directory = pathlib.Path(
        _required_string(raw, "generated_directory", str(manifest_path))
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
