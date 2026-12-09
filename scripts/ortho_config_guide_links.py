"""Rewrite the links in a vendored OrthoConfig guide.

The rewrite keeps prose, code, and unrelated links untouched. Inline links and
reference definitions gain a local sibling or an immutable upstream URL. The
generated copies are then formatted by the repository's pinned ``mdtablefix``,
which owns paragraph wrapping, so this module never guesses at line breaks.
"""

import dataclasses
import re

from ortho_config_guide_model import (
    Guide,
    GuideError,
    LinkKind,
    Manifest,
)

SCHEME_PATTERN = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")
INLINE_LINK_PATTERN = re.compile(
    r"(?P<prefix>!?\[[^\]]*\]\()(?P<target>[^)\s]+)"
    r"(?P<suffix>(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\))"
)
REFERENCE_PATTERN = re.compile(
    r"^(?P<prefix> {0,3}\[[^\]]+\]:\s*)(?P<target>\S+)"
    r"(?P<suffix>(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*)$"
)
BACKTICK_RUN_PATTERN = re.compile(r"`+")
HTML_COMMENT_PATTERN = re.compile(r"<!--.*?-->")


@dataclasses.dataclass(frozen=True, slots=True)
class _RewriteContext:
    """Carry the guide, provenance, and filename map for one rewrite pass."""

    guide: Guide
    manifest: Manifest
    local_names: dict[str, str]


@dataclasses.dataclass(slots=True)
class _DocumentState:
    """Hold the mutable document lines and changed indexes for one pass."""

    lines: list[str]
    changed: set[int]


def _is_external(path: str) -> bool:
    """Return whether a destination is absolute and must not be rewritten."""
    if not path:
        return True
    if SCHEME_PATTERN.match(path) is not None:
        return True
    return path.startswith(("/", "//"))


def _is_escaped(line: str, position: int) -> bool:
    """Return whether the character at ``position`` is backslash-escaped."""
    backslashes = 0
    cursor = position - 1
    while cursor >= 0 and line[cursor] == "\\":
        backslashes += 1
        cursor -= 1
    return backslashes % 2 == 1


def _code_span_ranges(line: str) -> list[tuple[int, int]]:
    """Return complete code-span ranges, pairing equal-length backtick runs.

    CommonMark closes a code span at the next run of exactly the opener's
    length; shorter and longer runs inside the span are literal content. An
    escaped first backtick outside a span is literal; the remaining backticks
    in the same run still form an opener.

    Returns
    -------
    list[tuple[int, int]]
        Character ranges to mask, including both delimiters.
    """
    runs = [
        (match.start(), match.end(), match.end() - match.start())
        for match in BACKTICK_RUN_PATTERN.finditer(line)
    ]
    ranges: list[tuple[int, int]] = []
    index = 0
    while index < len(runs):
        start, _end, length = runs[index]
        if _is_escaped(line, start):
            start += 1
            length -= 1
        if length <= 0:
            index += 1
            continue
        closer = next(
            (
                position
                for position in range(index + 1, len(runs))
                if runs[position][2] == length
            ),
            None,
        )
        if closer is None:
            index += 1
            continue
        ranges.append((start, runs[closer][1]))
        index = closer + 1
    return ranges


def _blank_range(characters: list[str], start: int, end: int) -> None:
    """Replace one character range with spaces."""
    for index in range(start, end):
        characters[index] = " "


def _mask_inline(line: str) -> str:
    """Blank inline code and HTML comments while preserving line length."""
    characters = list(line)
    for start, end in _code_span_ranges(line):
        _blank_range(characters, start, end)
    for match in HTML_COMMENT_PATTERN.finditer(line):
        _blank_range(characters, match.start(), match.end())
    return "".join(characters)


def _rewrite_target(
    target: str, line_number: int, context: _RewriteContext
) -> str | None:
    """Return the rewritten destination, or ``None`` when it must not change."""
    path, separator, fragment = target.partition("#")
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
            f"relative link {target!r}"
        )
        raise GuideError(detail)
    template = (
        context.manifest.blob_template
        if destination.kind is LinkKind.FILE
        else context.manifest.tree_template
    )
    url = template.format(commit=context.guide.link_commit, path=destination.path)
    return f"{url}{separator}{fragment}"


def _append_replacement(
    replacements: list[tuple[int, int, str]],
    start: int,
    end: int,
    replacement: str | None,
) -> None:
    """Append a replacement when the rewriter produced one."""
    if replacement is not None:
        replacements.append((start, end, replacement))


def _rewrite_line(line: str, line_number: int, context: _RewriteContext) -> str:
    """Rewrite every link destination on one non-code line."""
    masked = _mask_inline(line)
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
    context = _RewriteContext(
        guide=guide, manifest=manifest, local_names=manifest.local_names()
    )
    state = _DocumentState(lines=lines, changed=set())
    changed = _rewrite_document(state, context)
    return "".join(lines), changed


def _rewrite_document(
    state: _DocumentState, context: _RewriteContext
) -> frozenset[int]:
    """Rewrite every prose line and return the changed indexes."""
    fence_run: str | None = None
    for index, raw in enumerate(state.lines):
        line = raw.rstrip("\n")
        fence_run, is_code = _fence_step(line, fence_run)
        if not is_code and line.strip():
            _rewrite_index(state, index, raw, context)
    return frozenset(state.changed)


def _rewrite_index(
    state: _DocumentState,
    index: int,
    raw: str,
    context: _RewriteContext,
) -> None:
    """Rewrite one prose line in place when a destination changed."""
    line = state.lines[index].rstrip("\n")
    rewritten = _rewrite_line(line, index + 1, context)
    if rewritten == line:
        return
    ending = "\n" if raw.endswith("\n") else ""
    state.lines[index] = f"{rewritten}{ending}"
    state.changed.add(index)


def _closes_fence(line: str, match: re.Match[str], opening: str) -> bool:
    """Return whether a fence line closes the block opened by ``opening``.

    CommonMark closes a fenced block only with the same fence character, a run
    at least as long as the opener, and no trailing text.

    Returns
    -------
    bool
        Whether the line closes the block.
    """
    run = match.group("run")
    if run[0] != opening[0] or len(run) < len(opening):
        return False
    return not line[match.end("run") :].strip()


def _fence_step(line: str, opening: str | None) -> tuple[str | None, bool]:
    """Return the fence state after ``line`` and whether it is code.

    Returns
    -------
    tuple[str | None, bool]
        The opening run still in force, and whether the line is code.
    """
    match = FENCE_PATTERN.match(line)
    if opening is not None:
        closed = match is not None and _closes_fence(line, match, opening)
        return (None if closed else opening), True
    if match is not None:
        return match.group("run"), True
    return None, False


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
