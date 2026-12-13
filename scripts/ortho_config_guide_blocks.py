"""Classify a Markdown line's block kind for the guide scanners.

The container scan decides which characters are code; this module decides
whether a line starts a leaf block, a list item, or continues a paragraph, so
fences, indented code, and lazy continuations can be judged against it.
"""

import re

ATX_HEADING_PATTERN = re.compile(r"^ {0,3}#{1,6}(?:[ \t]|$)")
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
HTML_COMMENT_PATTERN = re.compile(r"^ {0,3}<!--")

_LEAF_PATTERNS = (
    ATX_HEADING_PATTERN,
    THEMATIC_BREAK_PATTERN,
    SETEXT_UNDERLINE_PATTERN,
    HTML_BLOCK_PATTERN,
)


type Marker = re.Match[str]


def marker_width(marker: Marker) -> int:
    """Return the marker's end offset from the start of the matched line.

    The value counts the bullet or the ordinal digits plus its delimiter, so
    ``- `` and ``1.`` report their full extent rather than a run length.

    Returns
    -------
    int
        The end offset of the marker from the start of the matched line.
    """
    if marker.group("number") is not None:
        return marker.end("number") + 1
    return marker.end("bullet")


def content_kind(content: str) -> str:
    """Return ``leaf`` for a single-line block, otherwise ``paragraph``."""
    is_leaf = any(pattern.match(content) is not None for pattern in _LEAF_PATTERNS)
    return "leaf" if is_leaf else "paragraph"


def starts_html_comment(content: str) -> bool:
    """Return whether the content starts an HTML comment block."""
    return HTML_COMMENT_PATTERN.match(content) is not None


def marker_interrupts(
    marker: Marker, current_kind: str | None, depth: int, current_depth: int
) -> bool:
    """Return whether a list marker begins a new block.

    Parameters
    ----------
    marker
        The matched list marker.
    current_kind
        The block kind currently open, or ``None``.
    depth
        The line's block-quote depth.
    current_depth
        The open block's block-quote depth.

    Returns
    -------
    bool
        Whether the marker starts a new block rather than continuing prose.
    """
    if depth > current_depth:
        return True
    if marker.group("bullet") is not None:
        return True
    number = marker.group("number")
    if number is not None and int(number) == 1:
        return True
    return current_kind in {None, "leaf", "list"}


def classify(
    content: str, current_kind: str | None, depth: int, current_depth: int
) -> tuple[str, bool]:
    """Return the block kind to start and whether a boundary was crossed.

    The kind is ``leaf`` for a heading, thematic break, setext underline, HTML
    block, or a list item whose content is one of those; ``list`` for a list
    item with paragraph content; otherwise ``paragraph``. ``depth`` is the
    line's block-quote depth and ``current_depth`` the open block's depth. The
    flag is true when the line begins a new block rather than continuing the
    open paragraph.

    Returns
    -------
    tuple[str, bool]
        The block kind to start and whether the line begins a new block.
    """
    if THEMATIC_BREAK_PATTERN.match(content) is not None:
        return "leaf", True
    marker = LIST_MARKER_PATTERN.match(content)
    if marker is not None:
        if not marker_interrupts(marker, current_kind, depth, current_depth):
            return "paragraph", False
        kind = content_kind(marker.group("content"))
        return ("leaf" if kind == "leaf" else "list"), True
    if content_kind(content) == "leaf":
        return "leaf", True
    starts_new = current_kind in {None, "leaf"} or depth > current_depth
    return "paragraph", starts_new
