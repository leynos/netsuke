"""Track a Markdown line's list containers and item-relative content.

The guide scanners decide which characters are code; this module answers which
list item a line still belongs to and what content remains after its quote and
item indentation are removed.
"""

from ortho_config_guide_blocks import (
    LIST_MARKER_PATTERN,
    content_kind,
    marker_interrupts,
)
from ortho_config_guide_code_span_masking import (
    fence_opener,
    indentation,
    quote_relative_indent,
    split_quote,
)

INDENTED_CODE_INDENT = 4

type ListContext = tuple[int, int]

type Contexts = list[ListContext]

type Inner = tuple[str, int | None]


def _context_in_scope(context: ListContext, depth: int, line: str) -> bool:
    """Return whether the line can still belong to the list context."""
    quote_depth, indent = context
    if quote_depth == depth:
        return True
    return quote_depth < depth and quote_relative_indent(line, quote_depth) >= indent


def prune_lists(contexts: Contexts, depth: int, line: str) -> None:
    """Drop list contexts the line can no longer belong to."""
    while contexts and not _context_in_scope(contexts[-1], depth, line):
        contexts.pop()


def surviving_contexts(contexts: Contexts, depth: int, line: str) -> list[ListContext]:
    """Drop every context the line has left and return the survivors."""
    prune_lists(contexts, depth, line)
    while contexts:
        quote_depth, indent = contexts[-1]
        _depth, after_outer = split_quote(line, quote_depth)
        leading = indentation(after_outer)
        if leading >= indent:
            break
        contexts.pop()
    return contexts


def relative_content(content: str, contexts: Contexts, line: str) -> Inner:
    """Return the content at the innermost surviving item and its fence indent."""
    if not contexts:
        return content, None
    quote_depth, indent = contexts[-1]
    _depth, after_outer = split_quote(line, quote_depth)
    item_content = remove_indent(after_outer, indent)
    inner_depth, inner = split_quote(item_content)
    return inner, indent if inner_depth == 0 else 0


def _indent_step(text: str, consumed: int, width: int) -> int:
    """Return the column advance of the whitespace character at ``consumed``."""
    if text[consumed] == "\t":
        return 4 - width % 4
    return 1


def remove_indent(text: str, columns: int) -> str:
    """Remove ``columns`` of indentation, splitting a tab at the boundary."""
    consumed = 0
    width = 0
    while width < columns and consumed < len(text):
        if text[consumed] not in " \t":
            break
        width += _indent_step(text, consumed, width)
        consumed += 1
    return " " * max(0, width - columns) + text[consumed:]


def item_column(line: str) -> int:
    """Return a leading list item's content column, or 0 when none."""
    marker = LIST_MARKER_PATTERN.match(split_quote(line)[1])
    return marker.start("content") if marker is not None else 0


def opens_block(state: object, line: str, *, inline: bool) -> bool:
    """Return whether an unclosed opener begins a real block comment."""
    open_fence = getattr(state, "open_fence", None)
    if open_fence is not None:
        return False
    if inline:
        return True
    contexts = list(getattr(state, "list_contexts", []))
    depth, content = split_quote(line)
    survivors = surviving_contexts(contexts, depth, line)
    inner, _indent = relative_content(content, survivors, line)
    return indentation(inner) < INDENTED_CODE_INDENT


def reaches_item(line: str, quote_depth: int, indent: int) -> bool:
    """Return whether the line's content reaches the item's indentation."""
    _depth, after_outer = split_quote(line, quote_depth)
    return len(after_outer) - len(after_outer.lstrip(" ")) >= indent


def continues_paragraph(state: object, inner: str, depth: int) -> bool:
    """Return whether the item-relative text continues the paragraph."""
    if content_kind(inner) == "leaf" or fence_opener(inner) is not None:
        return False
    marker = LIST_MARKER_PATTERN.match(inner)
    if marker is None:
        return True
    current_kind = getattr(state, "current_kind", None)
    return not marker_interrupts(marker, current_kind, depth, 0)
