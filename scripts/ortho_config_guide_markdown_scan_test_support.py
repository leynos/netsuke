"""Scan Markdown blocks, fences, and code spans for the guide tests.

This half of the independent oracle implements the CommonMark container and
code-span rules the tests need: quote and list containers, fences inside each,
block boundaries, and multiline spans. The link and anchor helpers in
``ortho_config_guide_markdown_test_support`` consume ``scan_lines`` from here.
"""

import dataclasses
import re

from ortho_config_guide_markdown_code_span_test_support import (
    FENCE_PATTERN,
    fence_step,
    flush_span_block,
)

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


type ListContext = tuple[int, int]


def _quote_relative_indent(line: str, count: int) -> int:
    """Return the indentation after ``count`` block-quote markers."""
    _depth, content = _split_quote(line, count)
    return len(content) - len(content.lstrip(" "))


def _context_in_scope(context: ListContext, depth: int, line: str) -> bool:
    """Return whether the line can still belong to the list context."""
    quote_depth, indent = context
    if quote_depth > depth:
        return False
    if quote_depth < depth:
        return _quote_relative_indent(line, quote_depth) >= indent
    return True


def _prune_lists(contexts: list[ListContext], depth: int, line: str) -> None:
    """Drop list contexts the line can no longer belong to."""
    while contexts and not _context_in_scope(contexts[-1], depth, line):
        contexts.pop()


def _surviving_contexts(
    contexts: list[ListContext], depth: int, line: str
) -> list[ListContext]:
    """Drop every context the line has left and return the survivors."""
    _prune_lists(contexts, depth, line)
    while contexts:
        quote_depth, indent = contexts[-1]
        _depth, after_outer = _split_quote(line, quote_depth)
        leading = len(after_outer) - len(after_outer.lstrip(" "))
        if leading >= indent:
            break
        contexts.pop()
    return contexts


def _relative_content(
    content: str, contexts: list[ListContext], line: str
) -> tuple[str, int | None]:
    """Return the content at the innermost surviving item and its fence indent."""
    if not contexts:
        return content, None
    quote_depth, indent = contexts[-1]
    _depth, after_outer = _split_quote(line, quote_depth)
    item_content = after_outer[indent:]
    inner_depth, inner = _split_quote(item_content)
    return inner, indent if inner_depth == 0 else 0


def _item_content(
    state: _ScanState, depth: int, content: str, line: str
) -> tuple[str, int | None]:
    """Return the content at the active item and its fence indentation."""
    contexts = _surviving_contexts(state.list_contexts, depth, line)
    return _relative_content(content, contexts, line)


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
    list_contexts: list[ListContext] = dataclasses.field(default_factory=list)
    current_kind: str | None = None
    current_depth: int = 0
    index: int = 0


def _reset_scan(
    state: _ScanState, masked: list[str], block: list[tuple[int, str]]
) -> None:
    """Flush the span block and clear the open block state."""
    flush_span_block(masked, block)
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


def _push_item(contexts: list[ListContext], depth: int, indent: int) -> None:
    """Record a new item unless it is a sibling at the same level."""
    if not contexts:
        contexts.append((depth, indent))
        return
    quote_depth, current = contexts[-1]
    if depth > quote_depth:
        contexts.append((depth, indent))
        return
    if depth == quote_depth and indent > current:
        contexts.append((depth, indent))


def _advance_item(
    state: _ScanState, depth: int, base: int, marker: re.Match[str]
) -> bool:
    """Record a list item; return whether its first line opens a fence."""
    item_indent = base + marker.start("content")
    _push_item(state.list_contexts, depth, item_indent)
    run = _fence_run(marker.group("content"))
    if run is not None:
        state.open_fence = (depth, item_indent, run)
    return run is not None


def _advance(
    state: _ScanState, depth: int, content: str, line: str
) -> tuple[str, bool]:
    """Return the item-relative content and whether a fence opened."""
    inner, fence_indent = _item_content(state, depth, content, line)
    marker = LIST_MARKER_PATTERN.match(inner)
    if marker is not None and _marker_interrupts(
        marker, state.current_kind, state.current_depth, depth
    ):
        return inner, _advance_item(state, depth, fence_indent or 0, marker)
    run = _fence_run(inner)
    if run is not None:
        state.open_fence = (depth, fence_indent, run)
    return inner, run is not None


def _reaches_indent(line: str, quote_depth: int, indent: int) -> bool:
    """Return whether the line's content after its quotes reaches ``indent``."""
    _depth, after_outer = _split_quote(line, quote_depth)
    leading = len(after_outer) - len(after_outer.lstrip(" "))
    return leading >= indent


def _is_prose(content: str) -> bool:
    """Return whether the content is paragraph continuation text."""
    if _content_kind(content) == "leaf":
        return False
    if _fence_run(content) is not None:
        return False
    return LIST_MARKER_PATTERN.match(content) is None


def _is_lazy(state: _ScanState, content: str, depth: int, line: str) -> bool:
    """Return whether a line continues an open paragraph without its indent."""
    contexts = state.list_contexts
    if state.current_kind not in {"paragraph", "list"} or not contexts:
        return False
    quote_depth, indent = contexts[-1]
    if depth > quote_depth:
        return False
    if depth == quote_depth and _reaches_indent(line, quote_depth, indent):
        return False
    survivors = _surviving_contexts(list(contexts), depth, line)
    inner, _base = _relative_content(content, survivors, line)
    return _is_prose(inner)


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
        _prune_lists(state.list_contexts, depth, line)
        _reset_scan(state, masked, block)
        return True
    if _is_lazy(state, content, depth, line):
        kind, starts_new = _classify(
            content, state.current_kind, state.current_depth, depth
        )
        if starts_new:
            flush_span_block(masked, block)
            state.current_kind = kind
            state.current_depth = depth
        block.append((state.index, line))
        return False
    _prune_lists(state.list_contexts, depth, line)
    remaining, opened = _advance(state, depth, content, line)
    if opened:
        _reset_scan(state, masked, block)
        return True
    kind, starts_new = _classify(
        remaining, state.current_kind, state.current_depth, depth
    )
    if starts_new:
        flush_span_block(masked, block)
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
    flush_span_block(masked, block)
    return masked, fenced


def mask_code_spans(lines: list[str]) -> list[str]:
    """Return the lines with every closed code span blanked.

    Returns
    -------
    list[str]
        The input lines with code-span characters replaced by spaces.
    """
    return scan_lines(lines)[0]
