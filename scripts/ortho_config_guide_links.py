"""Rewrite the links in a vendored OrthoConfig guide.

The rewrite keeps prose, code, and unrelated links untouched. Inline links and
reference definitions gain a local sibling or an immutable upstream URL. The
generated copies are then formatted by the repository's pinned ``mdtablefix``,
which owns paragraph wrapping, so this module never guesses at line breaks.
"""

import dataclasses
import re

from ortho_config_guide_code_span_masking import mask_comments_lines
from ortho_config_guide_code_spans import scan_lines
from ortho_config_guide_model import (
    Guide,
    GuideError,
    LinkKind,
    Manifest,
)

SCHEME_PATTERN = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
INLINE_LINK_PATTERN = re.compile(
    r"(?P<prefix>!?\[[^\]]*\]\()(?P<target>[^)\s]+)"
    r"(?P<suffix>(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\))"
)
REFERENCE_PATTERN = re.compile(
    r"^(?P<prefix> {0,3}\[[^\]]+\]:\s*)(?P<target>\S+)"
    r"(?P<suffix>(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*)$"
)


@dataclasses.dataclass(frozen=True, slots=True)
class _RewriteContext:
    """Carry the guide, provenance, and filename map for one rewrite pass."""

    guide: Guide
    manifest: Manifest
    local_names: dict[str, str]


@dataclasses.dataclass(slots=True)
class _DocumentState:
    """Hold the lines, their masks and code flags, and changed indexes."""

    lines: list[str]
    masked: list[str]
    comments: list[str]
    code: list[bool]
    changed: set[int]


def _is_external(path: str) -> bool:
    """Return whether a destination is absolute and must not be rewritten."""
    if not path:
        return True
    if SCHEME_PATTERN.match(path) is not None:
        return True
    return path.startswith(("/", "//"))


def _split_angle(target: str) -> tuple[str, str, str]:
    """Return the destination and its angle delimiters."""
    if target.startswith("<") and target.endswith(">"):
        return target[1:-1], "<", ">"
    return target, "", ""


def _rewrite_inner(
    inner: str, line_number: int, context: _RewriteContext
) -> str | None:
    """Return the rewritten inner destination, or ``None`` to keep it."""
    path, separator, fragment = inner.partition("#")
    if _is_external(path):
        return None
    path = path.removeprefix("./")
    local = context.local_names.get(path)
    if local is not None:
        return f"{local}{separator}{fragment}"
    destination = context.manifest.destinations.get(path)
    if destination is None:
        detail = (
            f"{context.guide.pristine}:{line_number}: no rewrite rule for "
            f"relative link {inner!r}"
        )
        raise GuideError(detail)
    template = (
        context.manifest.blob_template
        if destination.kind is LinkKind.FILE
        else context.manifest.tree_template
    )
    url = template.format(commit=context.guide.link_commit, path=destination.path)
    return f"{url}{separator}{fragment}"


def _rewrite_target(
    target: str, line_number: int, context: _RewriteContext
) -> str | None:
    """Return the rewritten destination, or ``None`` when it must not change."""
    inner, opening, closing = _split_angle(target)
    rewritten = _rewrite_inner(inner, line_number, context)
    if rewritten is None:
        return None
    return f"{opening}{rewritten}{closing}"


def _append_replacement(
    replacements: list[tuple[int, int, str]],
    start: int,
    end: int,
    replacement: str | None,
) -> None:
    """Append a replacement when the rewriter produced one."""
    if replacement is not None:
        replacements.append((start, end, replacement))


def _rewrite_line(
    line: str,
    line_number: int,
    context: _RewriteContext,
    masked: str,
) -> str:
    """Rewrite every link destination on one non-code line."""
    replacements: list[tuple[int, int, str]] = []
    for match in INLINE_LINK_PATTERN.finditer(masked):
        target = line[match.start("target") : match.end("target")]
        _append_replacement(
            replacements,
            match.start("target"),
            match.end("target"),
            _rewrite_target(target, line_number, context),
        )
    reference = REFERENCE_PATTERN.match(masked)
    if reference is not None:
        target = line[reference.start("target") : reference.end("target")]
        _append_replacement(
            replacements,
            reference.start("target"),
            reference.end("target"),
            _rewrite_target(target, line_number, context),
        )
    if not replacements:
        return line
    pieces: list[str] = []
    last = 0
    for start, end, replacement in sorted(replacements):
        pieces.extend((line[last:start], replacement))
        last = end
    pieces.append(line[last:])
    return "".join(pieces)


def rewrite_links(
    text: str, guide: Guide, manifest: Manifest
) -> tuple[str, frozenset[int]]:
    """Rewrite relative destinations and report the changed line indexes.

    Parameters
    ----------
    text
        Content of the pristine import.
    guide
        Guide whose provenance selects the upstream commit.
    manifest
        Destination and filename mapping.

    Returns
    -------
    tuple[str, frozenset[int]]
        Rewritten text and the zero-based indexes of changed lines.
    """
    lines = text.splitlines(keepends=True)
    line_texts = [raw.rstrip("\n") for raw in lines]
    context = _RewriteContext(
        guide=guide, manifest=manifest, local_names=manifest.local_names()
    )
    masked, code = scan_lines(line_texts)
    state = _DocumentState(
        lines=lines,
        masked=masked,
        comments=mask_comments_lines(line_texts),
        code=code,
        changed=set(),
    )
    changed = _rewrite_document(state, context)
    return "".join(lines), changed


def _rewrite_document(
    state: _DocumentState, context: _RewriteContext
) -> frozenset[int]:
    """Rewrite every prose line and return the changed indexes."""
    for index, raw in enumerate(state.lines):
        line = raw.rstrip("\n")
        if not state.code[index] and line.strip():
            _rewrite_index(state, index, raw, context)
    return frozenset(state.changed)


def _merge_masks(span_mask: str, comment_mask: str) -> str:
    """Blank every position masked by either scanner."""
    return "".join(
        " " if left == " " or right == " " else left
        for left, right in zip(span_mask, comment_mask, strict=True)
    )


def _rewrite_index(
    state: _DocumentState,
    index: int,
    raw: str,
    context: _RewriteContext,
) -> None:
    """Rewrite one prose line in place when a destination changed."""
    line = state.lines[index].rstrip("\n")
    masked = _merge_masks(state.masked[index], state.comments[index])
    rewritten = _rewrite_line(line, index + 1, context, masked)
    if rewritten == line:
        return
    ending = "\n" if raw.endswith("\n") else ""
    state.lines[index] = f"{rewritten}{ending}"
    state.changed.add(index)


def _generated_note(guide: Guide) -> list[str]:
    """Build the visible provenance note placed below the title."""
    return [
        "> **Generated copy.** Do not edit this file. Regenerate it with",
        "> `make ortho-config-guides` from the pristine import",
        f"> [`{guide.pristine.name}`](../{guide.pristine.name}).",
    ]


def _insert_note(lines: list[str], guide: Guide) -> list[str]:
    """Insert the provenance note after the document's top-level heading."""
    heading = next(
        (index for index, line in enumerate(lines) if line.startswith("# ")),
        None,
    )
    if heading is None:
        detail = f"{guide.pristine}: expected a top-level heading"
        raise GuideError(detail)
    body = lines[heading + 1 :]
    while body and not body[0].strip():
        body.pop(0)
    return [
        *lines[: heading + 1],
        "",
        *_generated_note(guide),
        "",
        *body,
    ]


def generate_copy(guide: Guide, manifest: Manifest) -> str:
    """Generate one reader-facing copy from its pristine import.

    Parameters
    ----------
    guide
        Guide to generate.
    manifest
        Provenance manifest supplying paths and link destinations.

    Returns
    -------
    str
        Generated Markdown content.

    Raises
    ------
    GuideError
        If the pristine import cannot be read.
    """
    source = manifest.root / guide.pristine
    try:
        text = source.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        detail = f"cannot read pristine import {guide.pristine}: {error}"
        raise GuideError(detail) from error
    rewritten, _changed = rewrite_links(text, guide, manifest)
    return "\n".join(_insert_note(rewritten.splitlines(), guide)) + "\n"
