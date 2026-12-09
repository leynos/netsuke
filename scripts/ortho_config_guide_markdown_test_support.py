"""Parse Markdown links, code spans, and headings for the guide tests.

This module is the independent oracle used by the guide tests. It deliberately
does not import the generator; it implements the CommonMark rules the tests
need, so a generator bug cannot validate itself.
"""

import re

FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")
LINK_PATTERN = re.compile(
    r"!?\[[^\]]*\]\(\s*(?P<target><[^>]*>|[^)\s]+)"
    r"(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*\)"
)
REFERENCE_PATTERN = re.compile(
    r"^ {0,3}\[[^\]]+\]:\s*(?P<target>\S+)"
    r"(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*$"
)
BACKTICK_RUN_PATTERN = re.compile(r"`+")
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


def is_escaped(line: str, position: int) -> bool:
    """Return whether the character at ``position`` is backslash-escaped."""
    backslashes = 0
    cursor = position - 1
    while cursor >= 0 and line[cursor] == "\\":
        backslashes += 1
        cursor -= 1
    return backslashes % 2 == 1


def closes_fence(line: str, opening: str) -> bool:
    """Return whether a line closes a block opened by ``opening``."""
    match = FENCE_PATTERN.match(line)
    if match is None:
        return False
    run = match.group("run")
    if run[0] != opening[0] or len(run) < len(opening):
        return False
    return not line[match.end("run") :].strip()


def fence_step(line: str, opening: str | None) -> tuple[str | None, bool]:
    """Return the fence state after ``line`` and whether it is code."""
    match = FENCE_PATTERN.match(line)
    if opening is not None:
        closed = match is not None and closes_fence(line, opening)
        return (None if closed else opening), True
    if match is not None:
        return match.group("run"), True
    return None, False


def _run_start(line: str, run: tuple[int, int, int]) -> tuple[int, int]:
    """Return the effective opener start and length for one backtick run."""
    start, _end, length = run
    if is_escaped(line, start):
        return start + 1, length - 1
    return start, length


def _next_closer(
    runs: list[tuple[int, int, int]], index: int, length: int
) -> int | None:
    """Return the next run index with ``length`` backticks, if any."""
    return next(
        (
            position
            for position in range(index + 1, len(runs))
            if runs[position][2] == length
        ),
        None,
    )


def code_span_ranges(line: str) -> list[tuple[int, int]]:
    """Return complete code-span ranges using equal-length backtick runs.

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
        start, length = _run_start(line, runs[index])
        closer = _next_closer(runs, index, length) if length > 0 else None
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
    for span in code_span_ranges(text):
        _blank_span(masked, block, offsets, span)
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


def _list_item(content: str) -> tuple[int, str] | None:
    """Return a list item's content indentation and text, if any."""
    marker = LIST_MARKER_PATTERN.match(content)
    if marker is None:
        return None
    return marker.start("content"), marker.group("content")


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


def _open_fence(
    line: str,
) -> tuple[OpenFence | None, int, str, bool]:
    """Return the fence state opened by a line outside any open fence."""
    depth, content = _split_quote(line)
    item = _list_item(content)
    if item is not None:
        indent, item_content = item
        match = FENCE_PATTERN.match(item_content)
        if match is not None:
            return (depth, indent, match.group("run")), depth, content, True
    match = FENCE_PATTERN.match(content)
    if match is None:
        return None, depth, content, False
    return (depth, None, match.group("run")), depth, content, True


def quoted_fence_step(
    line: str, open_fence: OpenFence | None
) -> tuple[OpenFence | None, int, str, bool]:
    """Return the fence state after ``line`` with its quote depth and content.

    A fence belongs to the quote depth and list item that opened it, so only
    the enclosing quote markers and that item's indentation are stripped while
    it is open. Further markers and indentation are literal fenced code. A line
    that leaves either container ends the fence before it is classified.

    Returns
    -------
    tuple[OpenFence | None, int, str, bool]
        The open fence after the line, the quote depth, the content beneath the
        quote markers, and whether the line is fenced code.
    """
    if open_fence is not None:
        continued = _continue_fence(line, open_fence)
        if continued is not None:
            return continued
    return _open_fence(line)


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


def mask_code_spans(lines: list[str]) -> list[str]:
    """Return the lines with every closed code span blanked.

    A span may cross line endings within one Markdown block, but never across
    a block boundary such as a heading, list item, block quote, thematic
    break, setext underline, or HTML block, including boundaries nested inside
    a quote or list item.

    Returns
    -------
    list[str]
        The input lines with code-span characters replaced by spaces.
    """
    masked = list(lines)
    block: list[tuple[int, str]] = []
    open_fence: OpenFence | None = None
    current_kind: str | None = None
    current_depth = 0
    for index, line in enumerate(lines):
        open_fence, depth, content, is_code = quoted_fence_step(line, open_fence)
        if is_code or not content.strip():
            _flush_block(masked, block)
            current_kind = None
            current_depth = 0
            continue
        kind, starts_new = _classify(content, current_kind, current_depth, depth)
        if starts_new:
            _flush_block(masked, block)
            current_kind = kind
            current_depth = depth
        block.append((index, line))
    _flush_block(masked, block)
    return masked


def _line_targets(line: str) -> list[str]:
    """Return the inline and reference destinations on one masked line."""
    targets = [
        line[match.start("target") : match.end("target")]
        for match in LINK_PATTERN.finditer(line)
    ]
    reference = REFERENCE_PATTERN.match(line)
    if reference is not None:
        targets.append(line[reference.start("target") : reference.end("target")])
    return targets


def link_targets(text: str) -> list[str]:
    """Return inline and reference destinations outside fenced code."""
    lines = text.splitlines()
    masked = mask_code_spans(lines)
    targets: list[str] = []
    open_fence: OpenFence | None = None
    for line, masked_line in zip(lines, masked, strict=True):
        open_fence, _depth, _content, is_code = quoted_fence_step(line, open_fence)
        if is_code:
            continue
        targets.extend(_line_targets(masked_line))
    return [target.strip("<>") for target in targets]


def slug(heading: str) -> str:
    """Convert a heading to its GitHub anchor spelling."""
    heading = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    heading = re.sub(r"`([^`]*)`", r"\1", heading)
    heading = heading.lower()
    heading = re.sub(r"[^\w\s-]", "", heading)
    return re.sub(r"\s", "-", heading.strip())


def _heading_anchor(line: str) -> str | None:
    """Return the anchor for a heading line, or ``None`` for other lines."""
    match = re.match(r"^(#{1,6})\s+(.*?)\s*$", line)
    return slug(match.group(2)) if match is not None else None


def anchors(text: str) -> set[str]:
    """Return the GitHub anchors declared outside fenced code."""
    counts: dict[str, int] = {}
    found: set[str] = set()
    open_fence: OpenFence | None = None
    for line in text.splitlines():
        open_fence, _depth, _content, is_code = quoted_fence_step(line, open_fence)
        anchor = None if is_code else _heading_anchor(line)
        if anchor is None:
            continue
        seen = counts.get(anchor, 0)
        found.add(anchor if seen == 0 else f"{anchor}-{seen}")
        counts[anchor] = seen + 1
    return found
