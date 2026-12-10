"""Test the guide tests' Markdown scanner against CommonMark cases.

The cases pair the independent scanner with the container, fence, and
code-span rules in the guide rewriter: escaped delimiters, multiline spans,
block boundaries, lazy quote continuations, quoted fences, list fences, and
literal markers inside fences.
"""

import pathlib
import re

import pytest
from markdown_it import MarkdownIt
from ortho_config_guide_markdown_test_support import anchors, link_targets

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
RENDERED_GUIDES: tuple[str, ...] = (
    "docs/ortho-config/users-guide.md",
    "docs/ortho-config/v0-9-0-migration-guide.md",
    "docs/ortho-config/v0-10-0-migration-guide.md",
    "docs/ortho-config/v0-11-0-migration-guide.md",
    "docs/ortho-config/v0-12-0-migration-guide.md",
    "docs/ortho-config-users-guide.md",
    "docs/ortho-config-v0-9-0-migration-guide.md",
    "docs/ortho-config-v0-10-0-migration-guide.md",
    "docs/ortho-config-v0-11-0-migration-guide.md",
    "docs/ortho-config-v0-12-0-migration-guide.md",
)
_HREF_PATTERN = re.compile(r'<a href="([^"]*)"')


def _rendered_targets(text: str) -> set[str]:
    """Return the destinations markdown-it-py renders as anchors."""
    return set(_HREF_PATTERN.findall(MarkdownIt("commonmark").render(text)))


@pytest.mark.parametrize("path", RENDERED_GUIDES)
def test_link_scanner_matches_a_rendered_guide(path: str) -> None:
    """The scanner matches an independent renderer on a committed guide."""
    text = (REPO_ROOT / path).read_text(encoding="utf-8")
    assert set(link_targets(text)) == _rendered_targets(text), (
        "the scanner diverged from markdown-it-py"
    )


def test_link_scanner_treats_escaped_backtick_as_literal() -> None:
    """An escaped backtick does not hide a following link."""
    text = r"Literal \` mark, [guide](./users-guide.md), then `code`." + "\n"
    assert link_targets(text) == ["./users-guide.md"], (
        "the escaped backtick masked the following link"
    )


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


# Outcomes calibrated with markdown-it-py 4.2.0 using its CommonMark preset on
# 2026-12-10. A destination is listed only when the renderer produced an anchor,
# never when the same text rendered as inline or fenced code.
CALIBRATED_CASES: tuple[tuple[str, str, tuple[str, ...]], ...] = (
    (
        "lazy-quoted-prose",
        (
            "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
            "> [dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
    (
        "shallower-ordered-marker",
        "> - item\n2. prose\n>   ~~~\n>   code\n> [x](mystery.md)\n> ~~~\n",
        (),
    ),
    (
        "space-only-blank-ends-quote",
        "> - item\n  \n  ~~~\n  code\n[x](mystery.md)\n~~~\n",
        (),
    ),
    (
        "unmarked-blank-ends-quote",
        "> - item\n\n  ~~~\n  code\n[x](mystery.md)\n~~~\n",
        (),
    ),
    (
        "nested-outer-fence",
        (
            "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n"
            "[dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
    (
        "quoted-list-fence",
        "> - ~~~\n>   [dev](developers-guide.md)\n>   ~~~\n",
        (),
    ),
    (
        "deferred-list-fence",
        "- item\n\n    ~~~\n    [x](mystery.md)\n    ~~~\n",
        (),
    ),
    (
        "lazy-unquoted-link",
        (
            "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
            "[dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
)


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        pytest.param(text, expected, id=case)
        for case, text, expected in CALIBRATED_CASES
    ],
)
def test_link_scanner_matches_calibrated_parser(
    text: str, expected: tuple[str, ...]
) -> None:
    """Container transitions match the independent renderer's anchors."""
    assert tuple(link_targets(text)) == expected, (
        "the scanner diverged from the calibrated parser"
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


def test_anchor_scanner_ignores_quoted_fences() -> None:
    """A heading inside a quoted fence is not an anchor."""
    text = "> ~~~\n> # [dev](developers-guide.md)\n> ~~~\n"
    assert anchors(text) == set(), "a quoted fence heading was anchored"


def test_link_scanner_handles_an_escaped_first_backtick() -> None:
    """A link inside a span opened by the second backtick is hidden."""
    text = "Example \\``[guide](./users-guide.md)` end.\n"
    assert link_targets(text) == [], "a code-span link was scanned"


def test_link_scanner_honours_a_span_with_an_escaped_closer() -> None:
    """A link inside a span whose closer follows a backslash is hidden."""
    text = "Example `[guide](./users-guide.md)\\` end.\n"
    assert link_targets(text) == [], "a code-span link was scanned"


def test_link_scanner_ignores_code_spans_with_inner_backticks() -> None:
    """A multi-backtick code span hides the link inside it."""
    text = "``[guide](./users-guide.md) ` literal``\n"
    assert link_targets(text) == [], "a link inside a code span was scanned"


def test_anchor_collector_ignores_fenced_code() -> None:
    """Headings inside fenced code are not anchors."""
    text = "# Real\n\n```\n# Fake\n```\n\n## Also real\n"
    assert anchors(text) == {"real", "also-real"}, (
        "a fenced heading was counted as an anchor"
    )
