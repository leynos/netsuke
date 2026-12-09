"""Mask fenced blocks, HTML comments, and code spans in Markdown.

The guide rewriter only rewrites prose. This module owns the CommonMark rules
that decide which characters are code: fenced blocks, HTML comments, code spans
with equal-length backtick runs, escaped openers, and spans that cross line
endings within a paragraph.
"""

import re

FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")
BACKTICK_RUN_PATTERN = re.compile(r"`+")
HTML_COMMENT_PATTERN = re.compile(r"<!--.*?-->")
ATX_HEADING_PATTERN = re.compile(r"^ {0,3}#{1,6}(?:[ \t]|$)")
BLOCK_QUOTE_PATTERN = re.compile(r"^ {0,3}>")
BLANK_QUOTE_PATTERN = re.compile(r"^ {0,3}>[ \t]*$")
THEMATIC_BREAK_PATTERN = re.compile(
    r"^ {0,3}(?:(?:\*[ \t]*){3,}|(?:-[ \t]*){3,}|(?:_[ \t]*){3,})$"
)
BULLET_ITEM_PATTERN = re.compile(r"^ {0,3}[-+*][ \t]+\S")
ORDERED_ITEM_PATTERN = re.compile(r"^ {0,3}1[.)][ \t]+\S")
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


def _block_kind(line: str) -> str:
    """Return the kind of Markdown block a line begins."""
    if any(pattern.match(line) is not None for pattern in _LEAF_PATTERNS):
        return "leaf"
    if BLOCK_QUOTE_PATTERN.match(line) is not None:
        return "quote"
    if (
        BULLET_ITEM_PATTERN.match(line) is not None
        or ORDERED_ITEM_PATTERN.match(line) is not None
    ):
        return "list"
    return "paragraph"


def _starts_block(kind: str, current: str | None) -> bool:
    """Return whether a line of ``kind`` starts a new block in ``current``."""
    if kind in {"leaf", "list"}:
        return True
    if kind == "quote":
        return current != "quote"
    return current == "leaf"


def _ends_block(line: str, *, is_code: bool) -> bool:
    """Return whether a line flushes the current Markdown block."""
    if is_code or not line.strip():
        return True
    return BLANK_QUOTE_PATTERN.match(line) is not None


def mask_code_spans(lines: list[str]) -> list[str]:
    """Return the lines with every closed code span blanked.

    A span may cross line endings within one Markdown block, but never across
    a block start such as a heading, list item, block quote, thematic break,
    setext underline, or HTML block.

    Returns
    -------
    list[str]
        The input lines with code-span characters replaced by spaces.
    """
    masked = list(lines)
    block: list[tuple[int, str]] = []
    fence_run: str | None = None
    current_kind: str | None = None
    for index, line in enumerate(lines):
        fence_run, is_code = fence_step(line, fence_run)
        if _ends_block(line, is_code=is_code):
            _flush_block(masked, block)
            current_kind = None
            continue
        kind = _block_kind(line)
        if current_kind is None or _starts_block(kind, current_kind):
            _flush_block(masked, block)
            current_kind = kind
        block.append((index, line))
    _flush_block(masked, block)
    return masked
