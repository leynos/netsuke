"""Rewrite and reflow the links in a vendored OrthoConfig guide.

The rewrite keeps prose, code, and unrelated links untouched. Inline links and
reference definitions gain a local sibling or an immutable upstream URL, and a
paragraph is rewrapped only when one of its lines changed. The wrapping mirrors
``mdtablefix --wrap``: existing short line breaks are preserved and trailing
words spill from a line that exceeds 80 columns.
"""

import dataclasses
import re
import typing as typ

from ortho_config_guide_manifest import (
    Guide,
    GuideError,
    LinkKind,
    Manifest,
)

if typ.TYPE_CHECKING:
    import pathlib

WRAP_WIDTH = 80
SCHEME_PATTERN = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")
INLINE_LINK_PATTERN = re.compile(
    r"(?P<prefix>!?\[[^\]]*\]\()(?P<target>[^)\s]+)(?P<suffix>(?:\s+\"[^\"]*\")?\))"
)
REFERENCE_PATTERN = re.compile(
    r"^(?P<prefix> {0,3}\[[^\]]+\]:\s*)(?P<target>\S+)(?P<suffix>\s*)$"
)
INLINE_CODE_PATTERN = re.compile(r"(?P<ticks>`+)(?P<body>[^`]*?)(?P=ticks)")
HTML_COMMENT_PATTERN = re.compile(r"<!--.*?-->")
ATOMIC_PATTERN = re.compile(r"!?\[[^\]]*\]\([^)]*\)|`+[^`]*?`+")
THEMATIC_BREAK_PATTERN = re.compile(r"^ {0,3}([-*_])\1{2,}\s*$")
LIST_ITEM_PATTERN = re.compile(r"^ {0,3}(?:[-*+]|\d+[.)])\s+")


@dataclasses.dataclass(frozen=True, slots=True)
class _RewriteContext:
    """Carry the guide, provenance, and filename map for one rewrite pass."""

    guide: Guide
    manifest: Manifest
    local_names: dict[str, str]


def _is_external(path: str) -> bool:
    """Return whether a destination is absolute and must not be rewritten."""
    if not path:
        return True
    if SCHEME_PATTERN.match(path) is not None:
        return True
    return path.startswith(("/", "//"))


def _mask_inline(line: str) -> str:
    """Blank inline code and HTML comments while preserving line length."""
    characters = list(line)
    for pattern in (INLINE_CODE_PATTERN, HTML_COMMENT_PATTERN):
        for match in pattern.finditer(line):
            for index in range(match.start(), match.end()):
                characters[index] = " "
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


def _rewrite_line(line: str, line_number: int, context: _RewriteContext) -> str:
    """Rewrite every link destination on one non-code line."""
    masked = _mask_inline(line)
    replacements: list[tuple[int, int, str]] = []
    for match in INLINE_LINK_PATTERN.finditer(masked):
        target = line[match.start("target") : match.end("target")]
        replacement = _rewrite_target(target, line_number, context)
        if replacement is not None:
            replacements.append((
                match.start("target"),
                match.end("target"),
                replacement,
            ))
    reference = REFERENCE_PATTERN.match(masked)
    if reference is not None:
        target = line[reference.start("target") : reference.end("target")]
        replacement = _rewrite_target(target, line_number, context)
        if replacement is not None:
            replacements.append((
                reference.start("target"),
                reference.end("target"),
                replacement,
            ))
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
    changed: set[int] = set()
    fence_character: str | None = None
    for index, raw in enumerate(lines):
        line = raw.rstrip("\n")
        fence = FENCE_PATTERN.match(line)
        if fence is not None:
            run = fence.group("run")
            if fence_character is None:
                fence_character = run[0]
            elif run[0] == fence_character:
                fence_character = None
            continue
        if fence_character is not None or not line.strip():
            continue
        rewritten = _rewrite_line(line, index + 1, context)
        if rewritten != line:
            ending = "\n" if raw.endswith("\n") else ""
            lines[index] = f"{rewritten}{ending}"
            changed.add(index)
    return "".join(lines), frozenset(changed)


def _is_structural(line: str) -> bool:
    """Return whether a line starts a block the reflow pass must not join."""
    stripped = line.strip()
    if not stripped or stripped.startswith(("#", "|", ">", "<")):
        return True
    if FENCE_PATTERN.match(line) is not None:
        return True
    if THEMATIC_BREAK_PATTERN.match(line) is not None:
        return True
    if LIST_ITEM_PATTERN.match(line) is not None:
        return True
    return REFERENCE_PATTERN.match(line) is not None


def _split_words(text: str) -> list[str]:
    """Split prose into words while keeping links and code spans atomic."""
    masked = ATOMIC_PATTERN.sub(lambda match: match.group(0).replace(" ", "\x00"), text)
    return [word.replace("\x00", " ") for word in masked.split()]


def _reflow_lines(lines: list[str], source: pathlib.Path) -> list[str]:
    """Spill overflowing words down the paragraph, matching mdtablefix."""
    output: list[str] = []
    carry: list[str] = []
    for line in lines:
        if line != line.lstrip():
            detail = (
                f"{source}: cannot reflow an indented paragraph containing a "
                "rewritten link"
            )
            raise GuideError(detail)
        words = [*carry, *_split_words(line)]
        carry = []
        while len(words) > 1 and len(" ".join(words)) > WRAP_WIDTH:
            carry.insert(0, words.pop())
        output.append(" ".join(words))
    if carry:
        output.append(" ".join(carry))
    return output


def _reflow_changed_paragraphs(
    lines: list[str], changed: frozenset[int], source: pathlib.Path
) -> list[str]:
    """Reflow paragraph blocks that contain a rewritten line."""
    output: list[str] = []
    index = 0
    while index < len(lines):
        if _is_structural(lines[index]):
            output.append(lines[index])
            index += 1
            continue
        end = index
        while end < len(lines) and not _is_structural(lines[end]):
            end += 1
        block = lines[index:end]
        if changed.isdisjoint(range(index, end)):
            output.extend(block)
        else:
            output.extend(_reflow_lines(block, source))
        index = end
    return output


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
    """
    source = manifest.root / guide.pristine
    text = source.read_text(encoding="utf-8")
    rewritten, changed = rewrite_links(text, guide, manifest)
    lines = _reflow_changed_paragraphs(rewritten.splitlines(), changed, guide.pristine)
    return "\n".join(_insert_note(lines, guide)) + "\n"
