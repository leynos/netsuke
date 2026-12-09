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
        start, _end, length = runs[index]
        if is_escaped(line, start):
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


def mask_inline(line: str) -> str:
    """Blank inline code spans while preserving character positions."""
    characters = list(line)
    for start, end in code_span_ranges(line):
        for index in range(start, end):
            characters[index] = " "
    return "".join(characters)


def link_targets(text: str) -> list[str]:
    """Return inline and reference destinations outside fenced code."""
    targets: list[str] = []
    fence_run: str | None = None
    for line in text.splitlines():
        if fence_run is not None:
            if closes_fence(line, fence_run):
                fence_run = None
            continue
        match = FENCE_PATTERN.match(line)
        if match is not None:
            fence_run = match.group("run")
            continue
        masked = mask_inline(line)
        targets.extend(
            line[match.start("target") : match.end("target")]
            for match in LINK_PATTERN.finditer(masked)
        )
        reference = REFERENCE_PATTERN.match(masked)
        if reference is not None:
            targets.append(line[reference.start("target") : reference.end("target")])
    return [target.strip("<>") for target in targets]


def slug(heading: str) -> str:
    """Convert a heading to its GitHub anchor spelling."""
    heading = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    heading = re.sub(r"`([^`]*)`", r"\1", heading)
    heading = heading.lower()
    heading = re.sub(r"[^\w\s-]", "", heading)
    return re.sub(r"\s", "-", heading.strip())


def anchors(text: str) -> set[str]:
    """Return the GitHub anchors declared outside fenced code."""
    counts: dict[str, int] = {}
    found: set[str] = set()
    fence_run: str | None = None
    for line in text.splitlines():
        if fence_run is not None:
            if closes_fence(line, fence_run):
                fence_run = None
            continue
        fence = FENCE_PATTERN.match(line)
        if fence is not None:
            fence_run = fence.group("run")
            continue
        match = re.match(r"^(#{1,6})\s+(.*?)\s*$", line)
        if match is None:
            continue
        anchor = slug(match.group(2))
        seen = counts.get(anchor, 0)
        found.add(anchor if seen == 0 else f"{anchor}-{seen}")
        counts[anchor] = seen + 1
    return found
