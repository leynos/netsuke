"""Mask fenced blocks, HTML comments, and code spans in Markdown.

The guide rewriter only rewrites prose. This module owns the CommonMark rules
that decide which characters are code: fenced blocks, HTML comments, code spans
with equal-length backtick runs, escaped openers, and spans that cross line
endings within a paragraph.
"""

import dataclasses
import re

FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")
BACKTICK_RUN_PATTERN = re.compile(r"`+")
HTML_COMMENT_PATTERN = re.compile(r"<!--.*?-->")
ATX_HEADING_PATTERN = re.compile(r"^ {0,3}#{1,6}(?:[ \t]|$)")
QUOTE_MARKER_PATTERN = re.compile(r"^ {0,3}>[ \t]?")
LIST_MARKER_PATTERN = re.compile(
    r"^ {0,3}(?:(?P<bullet>[-+*])|(?P<number>[0-9]{1,9})[.)])"
    r"[ \t]+(?P<content>\S.*)$"
)
THEMATIC_BREAK_PATTERN = re.compile(
    r"^ {0,3}(?:(?:\*[ \t]*){3,}|(?:-[ \t]*){3,}|(?:_[ \t]*){3,})$"
)
SETEXT_UNDERLINE_PATTERN = re.compile(r"^ {0,3}(?:=+|-+)[ \t]*$")
HTML_BLOCK_PATTERN = re.compile(
    r"^ {0,3}<(?:!--|\?|!\[CDATA\[|!|/?[A-Za-z][A-Za-z0-9-]*(?:[ \t>]|/>|$))"
)
_LEAF_PATTERNS = (
    ATX_HEADING_PATTERN,
    THEMATIC_BREAK_PATTERN,
    SETEXT_UNDERLINE_PATTERN,
    HTML_BLOCK_PATTERN,
)


def _is_escaped(line: str, position: int) -> bool:
    """Return whether the character at ``position`` is backslash-escaped."""
    backslashes = 0
    cursor = position - 1
    while cursor >= 0 and line[cursor] == "\\":
        backslashes += 1
        cursor -= 1
    return backslashes % 2 == 1


def _closes_fence(line: str, match: re.Match[str], opening: str) -> bool:
    """Return whether a fence line closes the block opened by ``opening``."""
    run = match.group("run")
    if run[0] != opening[0] or len(run) < len(opening):
        return False
    return not line[match.end("run") :].strip()


def fence_step(line: str, opening: str | None) -> tuple[str | None, bool]:
    """Return the fence state after ``line`` and whether it is code."""
    match = FENCE_PATTERN.match(line)
    if opening is not None:
        closed = match is not None and _closes_fence(line, match, opening)
        return (None if closed else opening), True
    if match is not None:
        return match.group("run"), True
    return None, False


def _code_span_ranges(text: str) -> list[tuple[int, int]]:
    """Return complete code-span ranges, pairing equal-length backtick runs.

    CommonMark closes a code span at the next run of exactly the opener's
    length; shorter and longer runs inside the span are literal content. An
    escaped first backtick outside a span is literal; the remaining backticks
    in the same run still form an opener. A span may cross line endings within
    its block.

    Returns
    -------
    list[tuple[int, int]]
        Character ranges to mask, including both delimiters.
    """
    runs = [
        (match.start(), match.end(), match.end() - match.start())
        for match in BACKTICK_RUN_PATTERN.finditer(text)
    ]
    ranges: list[tuple[int, int]] = []
    index = 0
    while index < len(runs):
        start, _end, length = runs[index]
        if _is_escaped(text, start):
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


def mask_comments(line: str) -> str:
    """Blank HTML comments while preserving line length."""
    characters = list(line)
    for match in HTML_COMMENT_PATTERN.finditer(line):
        _blank_range(characters, match.start(), match.end())
    return "".join(characters)


def _blank_span(
    masked: list[str],
    block: list[tuple[int, str]],
    offsets: list[int],
    span: tuple[int, int],
) -> None:
    """Blank a code-span range across the lines it covers."""
    start, end = span
    for (index, line), line_start in zip(block, offsets, strict=True):
        line_end = line_start + len(line)
        if end <= line_start or start >= line_end:
            continue
        left = max(start, line_start) - line_start
        right = min(end, line_end) - line_start
        blank = " " * (right - left)
        masked[index] = f"{masked[index][:left]}{blank}{masked[index][right:]}"


def _flush_block(masked: list[str], block: list[tuple[int, str]]) -> None:
    """Mask the code spans in one block and clear the block."""
    if not block:
        return
    text = "\n".join(line for _, line in block)
    offsets: list[int] = []
    position = 0
    for _, line in block:
        offsets.append(position)
        position += len(line) + 1
    for start, end in _code_span_ranges(text):
        _blank_span(masked, block, offsets, (start, end))
    block.clear()


def _split_quote(line: str, limit: int | None = None) -> tuple[int, str]:
    """Return the block-quote depth, capped at ``limit``, and the content."""
    depth = 0
    rest = line
    while limit is None or depth < limit:
        match = QUOTE_MARKER_PATTERN.match(rest)
        if match is None:
            break
        depth += 1
        rest = rest[match.end() :]
    return depth, rest


type OpenFence = tuple[int, int | None, str]


def _list_base(content: str, list_indents: list[int]) -> int:
    """Return the item content start, dropping items the line leaves."""
    leading = len(content) - len(content.lstrip(" "))
    while list_indents and leading < list_indents[-1]:
        list_indents.pop()
    return list_indents[-1] if list_indents else 0


def _strip_indent(content: str, indent: int) -> tuple[bool, str]:
    """Return whether the content reaches ``indent`` and its remainder."""
    leading = len(content) - len(content.lstrip(" "))
    if leading < indent:
        return False, content
    return True, content[indent:]


def _continue_fence(
    line: str, open_fence: OpenFence
) -> tuple[OpenFence | None, int, str, bool] | None:
    """Return the continued fence state, or ``None`` if its container ended."""
    quote_depth, list_indent, run = open_fence
    depth, content = _split_quote(line, quote_depth)
    if depth != quote_depth:
        return None
    if not content.strip():
        return open_fence, depth, content, True
    if list_indent is None:
        opened, _is_code = fence_step(content, run)
        return (None if opened is None else open_fence), depth, content, True
    indented, item_content = _strip_indent(content, list_indent)
    if not indented:
        return None
    opened, _is_code = fence_step(item_content, run)
    return (None if opened is None else open_fence), depth, content, True


def _fence_run(content: str) -> str | None:
    """Return the fence run opened by the content, if any."""
    match = FENCE_PATTERN.match(content)
    if match is None:
        return None
    return match.group("run")


def _content_kind(content: str) -> str:
    """Return ``leaf`` for a single-line block, otherwise ``paragraph``."""
    if any(pattern.match(content) is not None for pattern in _LEAF_PATTERNS):
        return "leaf"
    return "paragraph"


def _marker_interrupts(
    marker: re.Match[str],
    current_kind: str | None,
    current_depth: int,
    depth: int,
) -> bool:
    """Return whether a list marker begins a new block."""
    if depth > current_depth:
        return True
    if marker.group("bullet") is not None or marker.group("number") == "1":
        return True
    return current_kind in {None, "leaf", "list"}


def _marker_kind(marker: re.Match[str]) -> str:
    """Return the block kind for a list item's first line."""
    if _content_kind(marker.group("content")) == "leaf":
        return "leaf"
    return "list"


def _paragraph_starts_new(
    current_kind: str | None, current_depth: int, depth: int
) -> bool:
    """Return whether a paragraph line begins a new block."""
    if current_kind in {None, "leaf"}:
        return True
    return depth > current_depth


def _classify(
    content: str,
    current_kind: str | None,
    current_depth: int,
    depth: int,
) -> tuple[str, bool]:
    """Return the block kind to start and whether a boundary was crossed."""
    marker = LIST_MARKER_PATTERN.match(content)
    if marker is not None:
        if not _marker_interrupts(marker, current_kind, current_depth, depth):
            return "paragraph", False
        return _marker_kind(marker), True
    if _content_kind(content) == "leaf":
        return "leaf", True
    return "paragraph", _paragraph_starts_new(current_kind, current_depth, depth)


@dataclasses.dataclass(slots=True)
class _ScanState:
    """Track the open containers and block kind while scanning lines."""

    open_fence: OpenFence | None = None
    list_indents: list[int] = dataclasses.field(default_factory=list)
    current_kind: str | None = None
    current_depth: int = 0
    index: int = 0


def _reset_scan(
    state: _ScanState, masked: list[str], block: list[tuple[int, str]]
) -> None:
    """Flush the span block and clear the open block state."""
    _flush_block(masked, block)
    state.current_kind = None
    state.current_depth = 0


def _fence_line(state: _ScanState, line: str) -> bool:
    """Return whether the line continues the open fence."""
    if state.open_fence is None:
        return False
    continued = _continue_fence(line, state.open_fence)
    if continued is None:
        state.open_fence = None
        return False
    state.open_fence = continued[0]
    return True


def _advance_item(
    state: _ScanState, depth: int, base: int, marker: re.Match[str]
) -> bool:
    """Record a list item; return whether its first line opens a fence."""
    item_indent = base + marker.start("content")
    if not state.list_indents or item_indent > state.list_indents[-1]:
        state.list_indents.append(item_indent)
    run = _fence_run(marker.group("content"))
    if run is not None:
        state.open_fence = (depth, item_indent, run)
    return run is not None


def _advance(state: _ScanState, depth: int, content: str) -> tuple[str, bool]:
    """Return the item-relative content and whether a fence opened."""
    base = _list_base(content, state.list_indents)
    remaining = content[base:]
    marker = LIST_MARKER_PATTERN.match(remaining)
    if marker is not None and _marker_interrupts(
        marker, state.current_kind, state.current_depth, depth
    ):
        return remaining, _advance_item(state, depth, base, marker)
    run = _fence_run(remaining)
    if run is not None:
        list_indent = state.list_indents[-1] if state.list_indents else None
        state.open_fence = (depth, list_indent, run)
    return remaining, run is not None


def _scan_line(
    state: _ScanState,
    masked: list[str],
    block: list[tuple[int, str]],
    line: str,
) -> bool:
    """Apply one line; return whether it is fenced code or blank."""
    if _fence_line(state, line):
        _reset_scan(state, masked, block)
        return True
    depth, content = _split_quote(line)
    if not content.strip():
        _reset_scan(state, masked, block)
        return True
    remaining, opened = _advance(state, depth, content)
    if opened:
        _reset_scan(state, masked, block)
        return True
    kind, starts_new = _classify(
        remaining, state.current_kind, state.current_depth, depth
    )
    if starts_new:
        _flush_block(masked, block)
        state.current_kind = kind
        state.current_depth = depth
    block.append((state.index, line))
    return False


def scan_lines(lines: list[str]) -> tuple[list[str], list[bool]]:
    """Return the masked lines and which lines are fenced code.

    A fence belongs to the quote depth and list item that opened it, so the
    scan keeps the active list item's content indentation as well as an open
    fence. A code span may cross line endings within one Markdown block, but
    never across a block boundary.

    Returns
    -------
    tuple[list[str], list[bool]]
        The masked lines and a flag per line that marks fenced code.
    """
    masked = list(lines)
    fenced = [False] * len(lines)
    block: list[tuple[int, str]] = []
    state = _ScanState()
    for index, line in enumerate(lines):
        state.index = index
        fenced[index] = _scan_line(state, masked, block, line)
    _flush_block(masked, block)
    return masked, fenced


def mask_code_spans(lines: list[str]) -> list[str]:
    """Return the lines with every closed code span blanked.

    Returns
    -------
    list[str]
        The input lines with code-span characters replaced by spaces.
    """
    return scan_lines(lines)[0]
