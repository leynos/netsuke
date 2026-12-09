"""Define the provenance model for the vendored OrthoConfig guides.

The model records where each byte-for-byte import came from, which digest
protects it, and where a relative link whose target stays upstream must point.
Keeping the data separate from manifest validation lets the loader stay small
and lets every consumer depend on one shared vocabulary.
"""

import dataclasses
import enum
import pathlib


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
    path
        Repository-relative path of the target in the upstream repository.
    kind
        Whether the target is a file or a directory.
    """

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
