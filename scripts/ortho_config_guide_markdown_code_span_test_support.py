"""Mask fenced spans and code spans for the guide tests.

This module owns the low-level CommonMark rules used by the independent
scanner: fenced runs, escaped backticks, equal-length backtick spans, and the
blank-line blocks that bound them. The container scan in
``ortho_config_guide_markdown_scan_test_support`` decides where they apply.
"""

import re

FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")
BACKTICK_RUN_PATTERN = re.compile(r"`+")

QUOTE_MARKER_PATTERN = re.compile(r"^ {0,3}>[ \t]?")


def indentation(text: str) -> int:
    """Return the leading indentation of ``text`` in four-column tab stops."""
    columns = 0
    for character in text:
        match character:
            case " ":
                columns += 1
            case "\t":
                columns += 4 - columns % 4
            case _:
                break
    return columns


def split_quote(line: str, limit: int | None = None) -> tuple[int, str]:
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


def quote_relative_indent(line: str, count: int) -> int:
    """Return the indentation after ``count`` block-quote markers."""
    _depth, content = split_quote(line, count)
    return len(content) - len(content.lstrip(" "))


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
    return not line[match.end("run") :].strip(" \t")


def fence_opener(line: str) -> str | None:
    """Return the valid opening run, or ``None`` for a non-opener."""
    match = FENCE_PATTERN.match(line)
    if match is None:
        return None
    run = match.group("run")
    if run[0] == "`" and "`" in line[match.end() :]:
        return None
    return run


def fence_step(line: str, opening: str | None) -> tuple[str | None, bool]:
    """Return the fence state after ``line`` and whether it is code."""
    match = FENCE_PATTERN.match(line)
    if opening is not None:
        closed = match is not None and closes_fence(line, opening)
        return (None if closed else opening), True
    run = fence_opener(line)
    if run is not None:
        return run, True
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


def flush_span_block(masked: list[str], block: list[tuple[int, str]]) -> None:
    """Mask the block's code spans in the shared buffer and clear the block.

    ``masked`` is modified in place at the spans' original offsets; ``block``
    is emptied.
    """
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


def _close_comment(characters: list[str], line: str, index: int) -> int:
    """Blank an open comment's tail; return the next index or ``-1``."""
    end = line.find("-->", index)
    if end == -1:
        _blank_range(characters, index, len(line))
        return -1
    _blank_range(characters, index, end + 3)
    return end + 3


def _next_opener(line: str, index: int) -> int:
    """Return the next unescaped opener outside a code span, or ``-1``."""
    spans = _code_span_positions(line)
    start = line.find("<!--", index)
    while start != -1 and _skip_opener(line, start, spans):
        start = line.find("<!--", start + 1)
    return start


def _skip_opener(line: str, start: int, spans: set[int]) -> bool:
    """Return whether the opener at ``start`` is escaped or inside a span."""
    return start in spans or is_escaped(line, start)


def _code_span_positions(line: str) -> set[int]:
    """Return the character positions covered by complete code spans."""
    return {
        position
        for start, end in code_span_ranges(line)
        for position in range(start, end)
    }


def mask_comment_line(line: str, *, in_comment: bool) -> tuple[str, bool]:
    """Blank every comment part on one line, preserving character offsets.

    ``in_comment`` reports whether an earlier line left a comment open. The
    returned flag reports whether a comment is still open after this line.

    Returns
    -------
    tuple[str, bool]
        The line with comment characters blanked and the open-comment flag.
    """
    characters = list(line)
    index = 0
    while index < len(line):
        if in_comment:
            closed = _close_comment(characters, line, index)
            if closed < 0:
                return "".join(characters), True
            in_comment = False
            index = closed
            continue
        start = _next_opener(line, index)
        if start == -1:
            break
        end = line.find("-->", start + 4)
        if end == -1:
            _blank_range(characters, start, len(line))
            return "".join(characters), True
        _blank_range(characters, start, end + 3)
        index = end + 3
    return "".join(characters), in_comment


def mask_line_code_spans(line: str) -> str:
    """Blank complete code spans on one line, preserving its length."""
    characters = list(line)
    for start, end in code_span_ranges(line):
        _blank_range(characters, start, end)
    return "".join(characters)


def _comment_opener(line: str) -> int:
    """Return the first unescaped ``<!--``, or ``-1``."""
    index = line.find("<!--")
    while index != -1 and is_escaped(line, index):
        index = line.find("<!--", index + 1)
    return index


def _is_inline_prefix(before: str) -> bool:
    """Return whether prose (not a list marker) precedes an opener."""
    stripped = before.strip()
    if not stripped:
        return False
    return re.fullmatch(r"[-+*]|[0-9]{1,9}[.)]", stripped) is None


def mask_inline_comments(line: str, *, closer_ahead: bool) -> tuple[str, bool, bool]:
    """Mask comments outside code spans, preserving character offsets.

    ``closer_ahead`` reports whether a ``-->`` appears later in the same
    paragraph; it decides whether an unterminated inline opener is a comment
    or literal text.

    Returns
    -------
    tuple[str, bool, bool]
        The line with comment characters blanked at their original offsets,
        whether a comment is open, and whether that comment is inline.
    """
    opener = _comment_opener(mask_line_code_spans(line))
    if opener == -1:
        return line, False, False
    _depth, before = split_quote(line[:opener])
    head = line[:opener]
    suffix = mask_line_code_spans(line[opener:])
    masked_line, open_comment = mask_comment_line(suffix, in_comment=False)
    inline = _is_inline_prefix(before)
    unterminated = inline and open_comment
    if unterminated and not closer_ahead:
        return line, False, False
    # Positions the suffix search blanked are real comments; keep them blank.
    result = [
        " " if searched == " " else current
        for searched, current in zip(suffix, masked_line, strict=True)
    ]
    return head + "".join(result), open_comment, inline


PARAGRAPH_BREAK_PATTERN = re.compile(
    r"^ {0,3}(?:#{1,6}(?:[ \t]|$)|>|[-+*][ \t]|[0-9]{1,9}[.)][ \t]"
    r"|(?:\*[ \t]*){3,}$|(?:-[ \t]*){3,}$|(?:_[ \t]*){3,}$|<)"
)


def _interrupts_paragraph(content: str) -> bool:
    """Return whether the content ends the paragraph without a blank line."""
    breaker = PARAGRAPH_BREAK_PATTERN.match(content)
    if breaker is None:
        return False
    return not _ordered_continuation(content)


def _ordered_continuation(content: str) -> bool:
    """Return whether an ordered marker cannot interrupt a paragraph."""
    marker = re.match(r"^ {0,3}([0-9]{1,9})[.)][ \t]", content)
    return marker is not None and int(marker.group(1)) != 1


def inline_comment_closer_ahead(lines: list[str], index: int) -> bool:
    """Return whether an inline closer appears before the paragraph ends.

    A fence, heading, quote, list marker, thematic break, or HTML block can
    interrupt a paragraph without a blank line, so the search stops there.

    Returns
    -------
    bool
        Whether a ``-->`` closer appears in the same paragraph.
    """
    for line in lines[index + 1 :]:
        content = split_quote(line)[1]
        if not content.strip(" \t"):
            return False
        if fence_opener(content) is not None:
            return False
        if _interrupts_paragraph(content):
            return False
        if "-->" in line:
            return True
    return False


def close_inline_comment(line: str) -> tuple[bool, str]:
    """Mask through an inline comment closer and return the prose remainder."""
    _depth, content = split_quote(line)
    prefix_length = len(line) - len(content)
    end = content.find("-->")
    if end == -1:
        return False, " " * len(line)
    closer = end + 3
    return True, line[:prefix_length] + " " * closer + content[closer:]


def mask_comments_lines(lines: list[str]) -> list[str]:
    """Blank HTML comments across lines while preserving line lengths.

    Returns
    -------
    list[str]
        The input lines with comment characters replaced by spaces.
    """
    masked: list[str] = []
    in_comment = False
    for line in lines:
        masked_line, in_comment = mask_comment_line(line, in_comment=in_comment)
        masked.append(masked_line)
    return masked
