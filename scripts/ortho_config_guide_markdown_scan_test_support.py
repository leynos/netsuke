"""Scan Markdown blocks, fences, and code spans for the guide tests.

This half of the independent oracle implements the CommonMark container and
code-span rules the tests need: quote and list containers, fences inside each,
block boundaries, and multiline spans. The link and anchor helpers in
``ortho_config_guide_markdown_test_support`` consume ``scan_lines`` from here.
"""

import dataclasses
import re

from ortho_config_guide_markdown_code_span_test_support import (
    close_inline_comment,
    fence_opener,
    fence_step,
    flush_span_block,
    inline_comment_closer_ahead,
    mask_comment_line,
    mask_inline_comments,
    quote_relative_indent,
    split_quote,
)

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
INDENTED_CODE_INDENT = 4

_LEAF_PATTERNS = (
    ATX_HEADING_PATTERN,
    THEMATIC_BREAK_PATTERN,
    SETEXT_UNDERLINE_PATTERN,
    HTML_BLOCK_PATTERN,
)


type OpenFence = tuple[int, int | None, str]
type ListContext = tuple[int, int]
type Contexts = list[ListContext]
type Inner = tuple[str, int | None]
type FenceStep = tuple[OpenFence | None, int, str, bool] | None
type Marker = re.Match[str]


def _context_in_scope(context: ListContext, depth: int, line: str) -> bool:
    """Return whether the line can still belong to the list context."""
    quote_depth, indent = context
    if quote_depth == depth:
        return True
    return quote_depth < depth and quote_relative_indent(line, quote_depth) >= indent


def _prune_lists(contexts: Contexts, depth: int, line: str) -> None:
    """Drop list contexts the line can no longer belong to."""
    while contexts and not _context_in_scope(contexts[-1], depth, line):
        contexts.pop()


def _surviving_contexts(contexts: Contexts, depth: int, line: str) -> list[ListContext]:
    """Drop every context the line has left and return the survivors."""
    _prune_lists(contexts, depth, line)
    while contexts:
        quote_depth, indent = contexts[-1]
        _depth, after_outer = split_quote(line, quote_depth)
        leading = len(after_outer) - len(after_outer.lstrip(" "))
        if leading >= indent:
            break
        contexts.pop()
    return contexts


def _relative_content(content: str, contexts: Contexts, line: str) -> Inner:
    """Return the content at the innermost surviving item and its fence indent."""
    if not contexts:
        return content, None
    quote_depth, indent = contexts[-1]
    _depth, after_outer = split_quote(line, quote_depth)
    item_content = after_outer[indent:]
    inner_depth, inner = split_quote(item_content)
    return inner, indent if inner_depth == 0 else 0


def _continue_fence(line: str, open_fence: OpenFence) -> FenceStep:
    """Return the continued fence state, or ``None`` if its container ended."""
    quote_depth, list_indent, run = open_fence
    depth, content = split_quote(line, quote_depth)
    if depth != quote_depth:
        return None
    if not content.strip():
        return open_fence, depth, content, True
    target = content
    if list_indent is not None:
        leading = len(content) - len(content.lstrip(" "))
        if leading < list_indent:
            return None
        target = content[list_indent:]
    opened, _is_code = fence_step(target, run)
    return (None if opened is None else open_fence), depth, content, True


def _content_kind(content: str) -> str:
    """Return ``leaf`` for a single-line block, otherwise ``paragraph``."""
    is_leaf = any(pattern.match(content) is not None for pattern in _LEAF_PATTERNS)
    return "leaf" if is_leaf else "paragraph"


def _marker_interrupts(
    marker: Marker, current_kind: str | None, current_depth: int, depth: int
) -> bool:
    """Return whether a list marker begins a new block."""
    if depth > current_depth:
        return True
    if marker.group("bullet") is not None or marker.group("number") == "1":
        return True
    return current_kind in {None, "leaf", "list"}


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
        kind = _content_kind(marker.group("content"))
        return ("leaf" if kind == "leaf" else "list"), True
    if _content_kind(content) == "leaf":
        return "leaf", True
    starts_new = current_kind in {None, "leaf"} or depth > current_depth
    return "paragraph", starts_new


@dataclasses.dataclass(frozen=True, slots=True)
class _ProseLine:
    """One source line with its de-indented content and container depth."""

    line: str
    content: str
    depth: int


@dataclasses.dataclass(slots=True)
class _ScanState:
    """Track the open containers and block kind while scanning lines."""

    open_fence: OpenFence | None = None
    list_contexts: Contexts = dataclasses.field(default_factory=list)
    current_kind: str | None = None
    current_depth: int = 0
    index: int = 0
    indented: bool = False
    code_context: ListContext | None = None
    in_comment: bool = False
    comment_inline: bool = False


def _reset_scan(scan: _Scan) -> None:
    """Flush the span block and clear the open block state."""
    flush_span_block(scan.masked, scan.block)
    scan.state.current_kind = None
    scan.state.current_depth = 0


@dataclasses.dataclass(slots=True)
class _Scan:
    """Hold one scan's line buffers and mutable container state."""

    masked: list[str]
    block: list[tuple[int, str]] = dataclasses.field(default_factory=list)
    state: _ScanState = dataclasses.field(default_factory=_ScanState)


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


def _push_item(contexts: Contexts, depth: int, indent: int) -> None:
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


def _advance_item(state: _ScanState, depth: int, base: int, marker: Marker) -> bool:
    """Record a list item; return whether its first line is code."""
    item_indent = base + marker.start("content")
    _push_item(state.list_contexts, depth, item_indent)
    marker_width = (
        marker.end("number") if marker.group("number") else marker.end("bullet")
    )
    if marker.start("content") - marker_width > INDENTED_CODE_INDENT:
        state.indented = True
        state.code_context = (depth, item_indent)
        return True
    run = fence_opener(marker.group("content"))
    if run is not None:
        state.open_fence = (depth, item_indent, run)
    return run is not None


def _advance(state: _ScanState, depth: int, inner: str, indent: int | None) -> bool:
    """Record a fence or list opener on the item-relative content."""
    marker = LIST_MARKER_PATTERN.match(inner)
    if marker is not None and _marker_interrupts(
        marker, state.current_kind, state.current_depth, depth
    ):
        return _advance_item(state, depth, indent or 0, marker)
    run = fence_opener(inner)
    if run is not None:
        state.open_fence = (depth, indent, run)
    return run is not None


def _is_lazy(state: _ScanState, content: str, depth: int, line: str) -> bool:
    """Return whether a line continues an open paragraph without its indent."""
    contexts = state.list_contexts
    if state.current_kind not in {"paragraph", "list"} or not contexts:
        return False
    quote_depth, indent = contexts[-1]
    if depth > quote_depth:
        return False
    if depth == quote_depth:
        _depth, after_outer = split_quote(line, quote_depth)
        leading = len(after_outer) - len(after_outer.lstrip(" "))
        if leading >= indent:
            return False
    survivors = _surviving_contexts(list(contexts), depth, line)
    inner, _base = _relative_content(content, survivors, line)
    if _content_kind(inner) == "leaf" or fence_opener(inner) is not None:
        return False
    return LIST_MARKER_PATTERN.match(inner) is None


def _in_item_code(state: _ScanState) -> bool:
    """Return whether the line continues the item's indented code."""
    if state.code_context is None:
        return False
    if state.code_context in state.list_contexts:
        return True
    state.code_context = None
    state.indented = False
    return False


def _starts_indented_code(state: _ScanState, depth: int, leading: int) -> bool:
    """Return whether the line opens an indented code block."""
    if leading < INDENTED_CODE_INDENT:
        return False
    return depth > state.current_depth or state.current_kind in {None, "leaf"}


def _indented(scan: _Scan, depth: int, leading: int) -> bool:
    """Return whether the line belongs to an indented code block."""
    state = scan.state
    if _in_item_code(state):
        return True
    if state.indented and leading >= INDENTED_CODE_INDENT:
        return True
    state.indented = False
    if _starts_indented_code(state, depth, leading):
        state.indented = True
        _reset_scan(scan)
        return True
    return False


def _blank_line(scan: _Scan, prose: _ProseLine) -> None:
    """Apply a blank line, keeping an open indented code block."""
    if scan.state.indented:
        return
    _prune_lists(scan.state.list_contexts, prose.depth, prose.line)
    _reset_scan(scan)


def _append_prose(scan: _Scan, prose: _ProseLine) -> None:
    """Classify and append one prose line to the span block."""
    state = scan.state
    kind, starts_new = _classify(
        prose.content, state.current_kind, state.current_depth, prose.depth
    )
    if starts_new:
        flush_span_block(scan.masked, scan.block)
        state.current_kind = kind
        state.current_depth = prose.depth
    scan.block.append((state.index, prose.line))


def _scan_line(scan: _Scan, line: str) -> bool:
    """Apply one line; return whether it is code or blank."""
    state = scan.state
    if _fence_line(state, line):
        state.indented = False
        _reset_scan(scan)
        return True
    depth, content = split_quote(line)
    prose = _ProseLine(line, content, depth)
    if not content.strip():
        _blank_line(scan, prose)
        return True
    if _is_lazy(state, content, depth, line):
        _append_prose(scan, prose)
        return False
    contexts = _surviving_contexts(state.list_contexts, depth, line)
    inner, indent = _relative_content(content, contexts, line)
    leading = len(inner) - len(inner.lstrip(" "))
    if _indented(scan, depth, leading):
        return True
    if _advance(state, depth, inner, indent):
        _reset_scan(scan)
        return True
    _append_prose(scan, _ProseLine(line, inner, depth))
    return False


def _comment_line(scan: _Scan, line: str) -> bool:
    """Apply one line inside a comment; return whether it is code."""
    if scan.state.comment_inline:
        closed, remainder = close_inline_comment(line)
        scan.state.in_comment = not closed
        if closed:
            remainder, open_again, inline = mask_inline_comments(
                remainder, closer_ahead=True
            )
            scan.state.in_comment = open_again
            scan.state.comment_inline = inline
            scan.masked[scan.state.index] = remainder
            return _scan_line(scan, remainder)
        scan.masked[scan.state.index] = " " * len(line)
        return True
    _masked_line, still_open = mask_comment_line(line, in_comment=True)
    scan.masked[scan.state.index] = " " * len(line)
    _reset_scan(scan)
    scan.state.in_comment = still_open
    return True


def scan_lines(lines: list[str]) -> tuple[list[str], list[bool]]:
    """Return the masked lines and which lines the rewriter must skip.

    A fence belongs to the quote depth and list item that opened it. Fences
    and comments are opaque to each other. A code span may cross line endings
    within one Markdown block, but never across a block boundary.

    Returns
    -------
    tuple[list[str], list[bool]]
        The masked lines and a flag per line that marks code or comment text.
    """
    scan = _Scan(masked=list(lines))
    fenced = [False] * len(lines)
    for index, line in enumerate(lines):
        scan.state.index = index
        if scan.state.in_comment:
            fenced[index] = _comment_line(scan, line)
            continue
        if scan.state.open_fence is not None:
            fenced[index] = _scan_line(scan, line)
            continue
        masked_line, open_comment, inline = mask_inline_comments(
            line, closer_ahead=inline_comment_closer_ahead(lines, index)
        )
        scan.masked[index] = masked_line
        fenced[index] = _scan_line(scan, masked_line)
        if open_comment and scan.state.open_fence is None:
            scan.state.in_comment = True
            scan.state.comment_inline = inline
    flush_span_block(scan.masked, scan.block)
    return scan.masked, fenced


def mask_code_spans(lines: list[str]) -> list[str]:
    """Return the lines with every closed code span blanked."""
    return scan_lines(lines)[0]
