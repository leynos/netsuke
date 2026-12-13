"""Scan Markdown blocks, fences, and code spans for the guide tests.

This half of the independent oracle implements the CommonMark container and
code-span rules the tests need: quote and list containers, fences inside each,
block boundaries, and multiline spans. The link and anchor helpers in
``ortho_config_guide_markdown_test_support`` consume ``scan_lines`` from here.
"""

import dataclasses

from ortho_config_guide_blocks import (
    LIST_MARKER_PATTERN,
    Marker,
    classify,
    content_kind,
    marker_interrupts,
    marker_width,
)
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

INDENTED_CODE_INDENT = 4


type OpenFence = tuple[int, int | None, str]
type ListContext = tuple[int, int]
type Contexts = list[ListContext]
type Inner = tuple[str, int | None]
type FenceStep = tuple[OpenFence | None, int, str, bool] | None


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
    comment_depth: int = 0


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
    if marker.start("content") - marker_width(marker) > INDENTED_CODE_INDENT:
        item_indent = base + marker_width(marker) + 1
        _push_item(state.list_contexts, depth, item_indent)
        state.indented = True
        state.code_context = (depth, item_indent)
        return True
    item_indent = base + marker.start("content")
    _push_item(state.list_contexts, depth, item_indent)
    run = fence_opener(marker.group("content"))
    if run is not None:
        state.open_fence = (depth, item_indent, run)
    return run is not None


def _advance(state: _ScanState, depth: int, inner: str, indent: int | None) -> bool:
    """Record a fence or list opener on the item-relative content."""
    marker = LIST_MARKER_PATTERN.match(inner)
    if marker is not None and marker_interrupts(
        marker, state.current_kind, depth, state.current_depth
    ):
        return _advance_item(state, depth, indent or 0, marker)
    run = fence_opener(inner)
    if run is not None:
        state.open_fence = (depth, indent, run)
    return run is not None


def _reaches_item(line: str, quote_depth: int, indent: int) -> bool:
    """Return whether the line's content reaches the item's indentation."""
    _depth, after_outer = split_quote(line, quote_depth)
    return len(after_outer) - len(after_outer.lstrip(" ")) >= indent


def _continues_paragraph(state: _ScanState, inner: str, depth: int) -> bool:
    """Return whether the item-relative text continues the paragraph."""
    if content_kind(inner) == "leaf" or fence_opener(inner) is not None:
        return False
    marker = LIST_MARKER_PATTERN.match(inner)
    if marker is None:
        return True
    return not marker_interrupts(marker, state.current_kind, depth, 0)


def _is_lazy(state: _ScanState, content: str, depth: int, line: str) -> bool:
    """Return whether a line continues an open paragraph without its indent."""
    contexts = state.list_contexts
    if state.current_kind not in {"paragraph", "list"} or not contexts:
        return False
    quote_depth, indent = contexts[-1]
    if depth > quote_depth:
        return False
    if depth == quote_depth and _reaches_item(line, quote_depth, indent):
        return False
    survivors = _surviving_contexts(list(contexts), depth, line)
    inner, _base = _relative_content(content, survivors, line)
    return _continues_paragraph(state, inner, depth)


def _in_item_code(state: _ScanState, leading: int) -> bool:
    """Return whether the line continues the item's indented code."""
    if state.code_context is None:
        return False
    if state.code_context in state.list_contexts and leading >= INDENTED_CODE_INDENT:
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
    if _in_item_code(state, leading):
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
    kind, starts_new = classify(
        prose.content, state.current_kind, prose.depth, state.current_depth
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
    if split_quote(line)[0] < scan.state.comment_depth:
        return _leave_comment(scan, line)
    _masked_line, still_open = mask_comment_line(line, in_comment=True)
    scan.masked[scan.state.index] = " " * len(line)
    _reset_scan(scan)
    scan.state.in_comment = still_open
    return True


def _leave_comment(scan: _Scan, line: str) -> bool:
    """Rescan a line that left its quoting comment container."""
    scan.state.in_comment = False
    masked_line, open_comment, inline = mask_inline_comments(line, closer_ahead=True)
    scan.masked[scan.state.index] = masked_line
    is_code = _scan_line(scan, masked_line)
    if open_comment and scan.state.open_fence is None:
        scan.state.in_comment = True
        scan.state.comment_inline = inline
        scan.state.comment_depth = split_quote(line)[0]
    return is_code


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
    fenced = [_scan_index(scan, lines, index) for index in range(len(lines))]
    flush_span_block(scan.masked, scan.block)
    return scan.masked, fenced


def _scan_index(scan: _Scan, lines: list[str], index: int) -> bool:
    """Scan one line and return whether it is code or comment text."""
    scan.state.index = index
    line = lines[index]
    if scan.state.in_comment:
        return _comment_line(scan, line)
    if scan.state.open_fence is not None:
        return _scan_fenced(scan, lines, index, line)
    return _scan_prose(scan, lines, index, line)


def _scan_fenced(scan: _Scan, lines: list[str], index: int, line: str) -> bool:
    """Scan a line while a fence is open, rescanning a departing line."""
    before = scan.state.open_fence
    masked_line, _open, _inline = mask_inline_comments(
        line, closer_ahead=inline_comment_closer_ahead(lines, index)
    )
    scan.masked[index] = masked_line
    _scan_line(scan, line)
    if scan.state.open_fence is not None or before is None:
        return True
    opened, _is_code = fence_step(split_quote(line, before[0])[1], before[2])
    return opened is None


def _scan_prose(scan: _Scan, lines: list[str], index: int, line: str) -> bool:
    """Mask comments on a prose line, scan it, and record an open comment."""
    masked_line, open_comment, inline = mask_inline_comments(
        line, closer_ahead=inline_comment_closer_ahead(lines, index)
    )
    scan.masked[index] = masked_line
    is_code = _scan_line(scan, masked_line)
    if open_comment and scan.state.open_fence is None:
        scan.state.in_comment = True
        scan.state.comment_inline = inline
        scan.state.comment_depth = split_quote(line)[0]
    return is_code


def mask_code_spans(lines: list[str]) -> list[str]:
    """Return the lines with every closed code span blanked."""
    return scan_lines(lines)[0]
