"""Test the guide tests' Markdown scanner against CommonMark cases.

The cases pair the independent scanner with the container, fence, and
code-span rules in the guide rewriter: escaped delimiters, multiline spans,
block boundaries, lazy continuations, and literal markers inside fences.
"""

import pytest
from ortho_config_guide_markdown_test_support import anchors, link_targets


def test_link_scanner_ignores_multiline_code_spans() -> None:
    """A link between two lines of a code span is hidden."""
    text = "Example `code begins\n[guide](./users-guide.md)\ncode ends` after.\n"
    assert link_targets(text) == [], "a multiline code-span link was scanned"


@pytest.mark.parametrize(
    "text",
    [
        "Unclosed `literal\n# [dev](developers-guide.md) `literal\n",
        "Unclosed `literal\n> [dev](developers-guide.md) `literal\n",
        "Unclosed `literal\n- [dev](developers-guide.md) `literal\n",
    ],
)
def test_link_scanner_respects_block_boundaries(text: str) -> None:
    """A block start ends the span, so its link is scanned."""
    assert link_targets(text) == ["developers-guide.md"], (
        "a block-boundary link was masked"
    )


@pytest.mark.parametrize(
    "text",
    [
        "> Unclosed `literal\n> # [dev](developers-guide.md) `literal\n",
        "1. Unclosed `literal\n2. [dev](developers-guide.md) `literal\n",
    ],
)
def test_link_scanner_respects_nested_block_boundaries(text: str) -> None:
    """A boundary nested in a quote or list item ends the span."""
    assert link_targets(text) == ["developers-guide.md"], (
        "a nested block-boundary link was masked"
    )


def test_link_scanner_keeps_a_span_across_a_non_interrupting_marker() -> None:
    """An ordered marker other than one cannot interrupt a paragraph."""
    text = "Unclosed `literal\n2. [dev](developers-guide.md) `literal\n"
    assert link_targets(text) == [], "a paragraph span was split at a non-item"


def test_link_scanner_keeps_a_lazy_quote_continuation() -> None:
    """A span continues across a quoted paragraph's lazy line."""
    text = "> Example `code begins\n[dev](developers-guide.md)\ncode ends` after.\n"
    assert link_targets(text) == [], "the lazily continued span was scanned"


def test_link_scanner_keeps_a_partially_marked_lazy_continuation() -> None:
    """A nested quote's span continues through an outer marker."""
    text = (
        "> > Example `code begins\n> [dev](developers-guide.md)\n> code ends` after.\n"
    )
    assert link_targets(text) == [], "the partially marked span was scanned"


def test_link_scanner_splits_at_a_deeper_quote_marker() -> None:
    """A deeper marker opens a nested quote and ends the span."""
    text = "> Unclosed `literal\n> > [dev](developers-guide.md) `literal\n"
    assert link_targets(text) == ["developers-guide.md"], (
        "the nested quote link was masked by the span"
    )


def test_link_scanner_ignores_quoted_fences() -> None:
    """A fenced block inside a quote hides its link."""
    text = "> ~~~\n> [dev](developers-guide.md)\n> ~~~\n"
    assert link_targets(text) == [], "a quoted fence link was scanned"


@pytest.mark.parametrize(
    "text",
    [
        "~~~\n> [dev](developers-guide.md)\n~~~\n",
        "> ~~~\n> > [dev](developers-guide.md)\n> ~~~\n",
    ],
)
def test_link_scanner_keeps_literal_markers_inside_fences(text: str) -> None:
    """Markers beyond the enclosing fence depth are literal code."""
    assert link_targets(text) == [], "a literal-marker fenced link was scanned"


@pytest.mark.parametrize(
    "text",
    [
        "~~~\n> [x](mystery.md)\n~~~\n[dev](developers-guide.md)\n",
        "> ~~~\n> > [x](mystery.md)\n> ~~~\n[dev](developers-guide.md)\n",
    ],
)
def test_link_scanner_reads_a_link_after_a_closing_fence(text: str) -> None:
    """A closing fence is not mistaken for a new opener."""
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the closing fence was hidden"
    )


def test_link_scanner_ignores_list_fences() -> None:
    """A fenced block inside a list item hides its link."""
    text = "- ~~~\n  [dev](developers-guide.md)\n  ~~~\n"
    assert link_targets(text) == [], "a list fence link was scanned"


def test_link_scanner_ignores_a_deferred_list_fence() -> None:
    """A fence opened after a blank line still belongs to its list item."""
    text = "- item\n\n    ~~~\n    [dev](developers-guide.md)\n    ~~~\n"
    assert link_targets(text) == [], "a deferred list fence link was scanned"


def test_link_scanner_reads_a_link_after_an_unclosed_list_fence() -> None:
    """A line that leaves the list ends its fence."""
    text = "- item\n\n  ~~~\n  [x](mystery.md)\n[dev](developers-guide.md)\n"
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the unclosed list fence was hidden"
    )


def test_link_scanner_keeps_a_non_interrupting_ordered_fence_as_prose() -> None:
    """A marker that cannot interrupt a paragraph opens no fence."""
    text = "paragraph\n2. ~~~\n   [dev](developers-guide.md)\n   ~~~\n"
    assert link_targets(text) == ["developers-guide.md"], (
        "the paragraph link was treated as fenced code"
    )


def test_link_scanner_keeps_an_outer_list_fence() -> None:
    """A fence in an outer item survives leaving the inner item."""
    text = (
        "- outer\n  - inner\n    text\n\n  ~~~\n  [dev](developers-guide.md)\n  ~~~\n"
    )
    assert link_targets(text) == [], "the outer list fence link was scanned"


def test_link_scanner_reads_a_link_after_an_outer_list_fence() -> None:
    """A line that leaves every item ends the outer fence."""
    text = (
        "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n  ~~~\n"
        "[dev](developers-guide.md)\n"
    )
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the outer list fence was hidden"
    )


def test_link_scanner_keeps_a_quoted_list_context_in_its_quote() -> None:
    """A list inside a quote ends when the quote does."""
    text = "> - item\n\n  ~~~\n  code\n[dev](developers-guide.md)\n~~~\n"
    assert link_targets(text) == [], "the top-level fence link was scanned"


def test_link_scanner_reads_a_link_after_an_unclosed_outer_list_fence() -> None:
    """A line that leaves every item ends an unclosed outer fence."""
    text = (
        "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n"
        "[dev](developers-guide.md)\n"
    )
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the unclosed outer fence was hidden"
    )


def test_link_scanner_keeps_a_lazy_quoted_list_context() -> None:
    """A lazy line does not end a quoted list item's fence."""
    text = (
        "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
        "[dev](developers-guide.md)\n"
    )
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the lazy list context was hidden"
    )


def test_link_scanner_ends_a_quoted_list_on_a_space_only_blank() -> None:
    """A space-only blank line still ends the quoted list context."""
    text = "> - item\n  \n  ~~~\n  code\n[x](mystery.md)\n~~~\n"
    assert link_targets(text) == [], "the fenced link was scanned"


def test_link_scanner_keeps_an_outer_list_under_a_nested_quote() -> None:
    """A nested quote's blank line does not drop the outer list."""
    text = "- outer\n  > quote\n  >\n  ~~~\n  code\n[dev](developers-guide.md)\n"
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the nested quote was hidden"
    )


@pytest.mark.parametrize(
    "text",
    [
        "> - outer\n>   > ~~~\n>   > [dev](developers-guide.md)\n>   > ~~~\n",
        "> - outer\n>   > ~~~\n>   > [x](mystery.md)\n>   > ~~~\n",
    ],
)
def test_link_scanner_ignores_a_nested_quote_fence(text: str) -> None:
    """A fence inside a nested quote hides its link."""
    assert link_targets(text) == [], "the nested-quote fence link was scanned"


def test_link_scanner_reads_a_link_after_a_nested_quote_fence() -> None:
    """A real link after the nested-quote fence remains a destination."""
    text = (
        "> - outer\n>   > ~~~\n>   > [x](mystery.md)\n>   > ~~~\n"
        "> [dev](developers-guide.md)\n"
    )
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the nested-quote fence was hidden"
    )


@pytest.mark.parametrize(
    "text",
    [
        "- outer\n  - inner\n    ~~~\n    [dev](developers-guide.md)\n    ~~~\n",
        "- outer\n  - inner\n    ~~~\n    [x](mystery.md)\n    ~~~\n",
    ],
)
def test_link_scanner_ignores_a_nested_list_fence(text: str) -> None:
    """A fence in an inner item hides its link."""
    assert link_targets(text) == [], "the nested-list fence link was scanned"


def test_link_scanner_reads_a_link_after_a_nested_list_fence() -> None:
    """A link in the outer item remains a destination."""
    text = "- outer\n  - inner\n    ~~~\n    code\n  [dev](developers-guide.md)\n"
    assert link_targets(text) == ["developers-guide.md"], (
        "the outer-item link was hidden"
    )


@pytest.mark.parametrize(
    "text",
    [
        "- outer\n  - inner\n    text\n\n~~~\n[dev](developers-guide.md)\n~~~\n",
        "- outer\n  - inner\n    text\n\n~~~\n[x](mystery.md)\n~~~\n",
    ],
)
def test_link_scanner_ignores_a_fence_after_leaving_two_items(text: str) -> None:
    """A top-level fence after leaving both items hides its link."""
    assert link_targets(text) == [], "the top-level fence link was scanned"


def test_link_scanner_reads_an_unknown_outer_item_link() -> None:
    """An unknown link in the outer item remains a destination."""
    text = "- outer\n  - inner\n    ~~~\n    code\n  [x](mystery.md)\n"
    assert link_targets(text) == ["mystery.md"], "the outer-item link was hidden"


@pytest.mark.parametrize(
    "text",
    [
        (
            "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
            "    [dev](developers-guide.md)\n    ~~~\n"
        ),
        (
            "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
            "    [x](mystery.md)\n    ~~~\n"
        ),
    ],
)
def test_link_scanner_ignores_a_lazy_nested_list_fence(text: str) -> None:
    """A lazy line keeps the nested item's fence context."""
    assert link_targets(text) == [], "the lazy nested-list fence link was scanned"


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        (
            (
                "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
                "    [x](mystery.md)\n    ~~~\n  [dev](developers-guide.md)\n"
            ),
            ["developers-guide.md"],
        ),
        (
            (
                "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
                "    [x](mystery.md)\n    ~~~\n  [x](mystery.md)\n"
            ),
            ["mystery.md"],
        ),
    ],
)
def test_link_scanner_reads_a_link_after_a_lazy_nested_fence(
    text: str, expected: list[str]
) -> None:
    """A link in the outer item after the lazy fence is a destination."""
    assert link_targets(text) == expected, "the outer-item link was hidden"


def test_link_scanner_keeps_a_quoted_outer_list() -> None:
    """A nested quote inside a quoted list keeps the outer item."""
    text = (
        "> - outer\n>   > quote\n>   >\n>   ~~~\n>   code\n"
        "> [dev](developers-guide.md)\n"
    )
    assert link_targets(text) == ["developers-guide.md"], (
        "the quoted outer-list link was hidden"
    )


def test_link_scanner_keeps_a_quoted_outer_list_unknown() -> None:
    """An unknown link after that nested quote remains a destination."""
    text = "> - outer\n>   > quote\n>   >\n>   ~~~\n>   code\n> [x](mystery.md)\n"
    assert link_targets(text) == ["mystery.md"], "the unknown link was hidden"


def test_link_scanner_keeps_a_nested_quote_unknown_destination() -> None:
    """An unknown link after the top-level nested quote remains a destination."""
    text = "- outer\n  > quote\n  >\n  ~~~\n  code\n[x](mystery.md)\n"
    assert link_targets(text) == ["mystery.md"], "the unknown link was hidden"


def test_link_scanner_keeps_the_lazy_quoted_list_context() -> None:
    """A quoted lazy line keeps the item's fence and quoted prose link."""
    text = (
        "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
        "> [dev](developers-guide.md)\n"
    )
    assert link_targets(text) == ["developers-guide.md"], (
        "the quoted prose link was hidden"
    )


def test_link_scanner_splits_a_shallower_ordered_marker() -> None:
    """A shallower ordered marker ends the quoted list context."""
    text = "> - item\n2. prose\n>   ~~~\n>   code\n> [x](mystery.md)\n> ~~~\n"
    assert link_targets(text) == [], "the fenced link was scanned"


def test_link_scanner_reads_a_link_after_a_list_fence() -> None:
    """A closing list fence is not mistaken for a new opener."""
    text = "- ~~~\n  [x](mystery.md)\n  ~~~\n[dev](developers-guide.md)\n"
    assert link_targets(text) == ["developers-guide.md"], (
        "the link after the list fence was hidden"
    )


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("Example \\``[guide](./users-guide.md)` end.\n", []),
        ("Example `[guide](./users-guide.md)\\` end.\n", []),
        ("``[guide](./users-guide.md) ` literal``\n", []),
        (
            r"Literal \` mark, [guide](./users-guide.md), then `code`." + "\n",
            ["./users-guide.md"],
        ),
    ],
)
def test_link_scanner_handles_code_spans(text: str, expected: list[str]) -> None:
    """A code span hides its link, but an escaped backtick does not."""
    assert link_targets(text) == expected, "a code-span link was mis-scanned"


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("paragraph\n>     [x](mystery.md)\n", []),
        (
            "<!--\n```\n[x](mystery.md)\n-->\n[dev](developers-guide.md)\n",
            ["developers-guide.md"],
        ),
        ("~~~\n<!--\n~~~\n[dev](developers-guide.md)\n", ["developers-guide.md"]),
        ("`<!--`\n[dev](developers-guide.md)\n", ["developers-guide.md"]),
        (
            "prefix <!--\n[x](mystery.md)\n--> [dev](developers-guide.md)\n",
            ["developers-guide.md"],
        ),
        ("<!--\n[x](mystery.md)\n--> [dev](developers-guide.md)\n", []),
    ],
)
def test_link_scanner_keeps_comment_and_fence_boundaries(
    text: str, expected: list[str]
) -> None:
    """A comment and a fence never mask or open across each other's boundary."""
    assert link_targets(text) == expected, "a boundary crossing changed the scan"


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("> ~~~\n> # [dev](developers-guide.md)\n> ~~~\n", set()),
        ("# Real\n\n```\n# Fake\n```\n\n## Also real\n", {"real", "also-real"}),
    ],
    ids=["quoted-fence", "fenced-code"],
)
def test_anchor_collector_ignores_fenced_code(text: str, expected: set[str]) -> None:
    """Headings inside fenced code, quoted or not, are not anchors."""
    assert anchors(text) == expected, "a fenced heading was counted as an anchor"
