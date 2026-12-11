"""Parse Markdown links and headings for the guide tests.

This module is the independent oracle used by the guide tests. It deliberately
does not import the generator; the block, fence, and code-span scanner it uses
lives in ``ortho_config_guide_markdown_scan_test_support`` so that neither half
imports the code under test.
"""

import re

from ortho_config_guide_markdown_code_span_test_support import mask_comments_lines
from ortho_config_guide_markdown_scan_test_support import scan_lines

LINK_PATTERN = re.compile(
    r"!?\[[^\]]*\]\(\s*(?P<target><[^>]*>|[^)\s]+)"
    r"(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*\)"
)
REFERENCE_PATTERN = re.compile(
    r"^ {0,3}\[[^\]]+\]:\s*(?P<target>\S+)"
    r"(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*$"
)


def merge_masks(span_mask: str, comment_mask: str) -> str:
    """Blank every position masked by either scanner."""
    return "".join(
        " " if left == " " or right == " " else left
        for left, right in zip(span_mask, comment_mask, strict=True)
    )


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
    masked, code = scan_lines(lines)
    comments = mask_comments_lines(lines)
    targets: list[str] = []
    for masked_line, comment_line, is_code in zip(masked, comments, code, strict=True):
        if is_code:
            continue
        targets.extend(_line_targets(merge_masks(masked_line, comment_line)))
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
    lines = text.splitlines()
    _masked, code = scan_lines(lines)
    comments = mask_comments_lines(lines)
    for line, comment_line, is_code in zip(lines, comments, code, strict=True):
        anchor = None if is_code else _heading_anchor(merge_masks(line, comment_line))
        if anchor is None:
            continue
        seen = counts.get(anchor, 0)
        found.add(anchor if seen == 0 else f"{anchor}-{seen}")
        counts[anchor] = seen + 1
    return found
