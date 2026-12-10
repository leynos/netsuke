"""Test code spans across line endings and Markdown block boundaries.

A span may cross line endings within one block, but it must not pair across a
heading, list item, block quote, thematic break, setext underline, HTML block,
or a boundary nested inside a container. The cases cover known and unknown
destinations so a masked link is caught both as a missed rewrite and as a
missed diagnostic.
"""

import pathlib

import pytest
from ortho_config_guide_links import rewrite_links
from ortho_config_guide_manifest import load_manifest
from ortho_config_guide_model import GuideError

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]


def _rewrite(text: str) -> tuple[str, frozenset[int]]:
    """Rewrite ``text`` using the first manifest guide."""
    manifest = load_manifest(REPO_ROOT)
    return rewrite_links(text, manifest.guides[0], manifest)


def test_multiline_code_span_hides_a_known_destination() -> None:
    """A link inside a multiline code span is not rewritten."""
    text = "Example `code begins\n[dev](developers-guide.md)\ncode ends` after.\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the multiline span was rewritten"
    assert not changed, "a code line was marked as changed"


def test_multiline_code_span_hides_an_unknown_destination() -> None:
    """An unknown link inside a multiline code span is not diagnosed."""
    text = "Example `code begins\n[x](mystery.md)\ncode ends` after.\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the multiline span was rewritten"
    assert not changed, "a code line was marked as changed"


@pytest.mark.parametrize(
    "interrupter",
    [
        "# [dev](developers-guide.md) `literal",
        "> [dev](developers-guide.md) `literal",
        "- [dev](developers-guide.md) `literal",
    ],
)
def test_block_start_ends_a_code_span(interrupter: str) -> None:
    """A link on a new Markdown block is rewritten, not hidden by a span."""
    text = f"Unclosed `literal\n{interrupter}\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "a block-boundary link was hidden by a span"
    )
    assert changed == {1}, "only the link line should change"


@pytest.mark.parametrize(
    "interrupter",
    [
        "# [x](mystery.md) `literal",
        "> [x](mystery.md) `literal",
        "- [x](mystery.md) `literal",
    ],
)
def test_block_start_exposes_an_unknown_destination(interrupter: str) -> None:
    """An unknown destination on a new Markdown block is diagnosed."""
    text = f"Unclosed `literal\n{interrupter}\n"
    with pytest.raises(GuideError, match=r"mystery\.md"):
        _rewrite(text)


def test_nested_heading_in_quote_ends_a_code_span() -> None:
    """A heading inside a block quote hides no link from the next line."""
    text = "> Unclosed `literal\n> # [dev](developers-guide.md) `literal\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the nested heading link was hidden by a span"
    )
    assert changed == {1}, "only the heading line should change"


def test_nested_heading_in_quote_exposes_an_unknown_destination() -> None:
    """An unknown link in a quoted heading is diagnosed."""
    text = "> Unclosed `literal\n> # [x](mystery.md) `literal\n"
    with pytest.raises(GuideError, match=r"mystery\.md"):
        _rewrite(text)


def test_subsequent_ordered_item_ends_a_code_span() -> None:
    """A later ordered-list item begins a new block."""
    text = "1. Unclosed `literal\n2. [dev](developers-guide.md) `literal\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the second item's link was hidden by a span"
    )
    assert changed == {1}, "only the second item should change"


def test_subsequent_ordered_item_exposes_an_unknown_destination() -> None:
    """An unknown link in a later ordered-list item is diagnosed."""
    text = "1. Unclosed `literal\n2. [x](mystery.md) `literal\n"
    with pytest.raises(GuideError, match=r"mystery\.md"):
        _rewrite(text)


def test_ordered_marker_other_than_one_does_not_interrupt_a_paragraph() -> None:
    """A marker that cannot interrupt a paragraph leaves the span intact."""
    text = "Unclosed `literal\n2. [dev](developers-guide.md) `literal\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the paragraph span was split at a non-item"
    assert not changed, "a paragraph line was marked as changed"


@pytest.mark.parametrize(
    "text",
    [
        "> code begins `literal\n> [dev](developers-guide.md)\n> code ends` after.\n",
        "- code begins `literal\n  [dev](developers-guide.md)\n  code ends` after.\n",
    ],
)
def test_span_crosses_wrapped_container_lines(text: str) -> None:
    """A span may cross lines within one block quote or list item."""
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the container-aware span was rewritten"
    assert not changed, "a container code line was marked as changed"


def test_lazy_quote_paragraph_hides_a_known_destination() -> None:
    """A quoted paragraph continues on a line without a marker."""
    text = "> Example `code begins\n[dev](developers-guide.md)\ncode ends` after.\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the lazily continued span was rewritten"
    assert not changed, "a lazily continued line was marked as changed"


def test_lazy_quote_paragraph_hides_an_unknown_destination() -> None:
    """An unknown link in a lazily continued quote is not diagnosed."""
    text = "> Example `code begins\n[x](mystery.md)\ncode ends` after.\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the lazily continued span was rewritten"
    assert not changed, "a lazily continued line was marked as changed"


def test_partially_marked_lazy_quote_hides_a_known_destination() -> None:
    """A nested quote's paragraph continues through an outer marker."""
    text = (
        "> > Example `code begins\n> [dev](developers-guide.md)\n> code ends` after.\n"
    )
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the partially marked span was rewritten"
    assert not changed, "a lazily continued line was marked as changed"


def test_partially_marked_lazy_quote_hides_an_unknown_destination() -> None:
    """An unknown link in a partially marked lazy line is not diagnosed."""
    text = "> > Example `code begins\n> [x](mystery.md)\n> code ends` after.\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the partially marked span was rewritten"
    assert not changed, "a lazily continued line was marked as changed"


def test_quoted_fence_hides_a_known_destination() -> None:
    """A fence inside a block quote hides its link."""
    text = "> ~~~\n> [dev](developers-guide.md)\n> ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the quoted fence was rewritten"
    assert not changed, "a quoted fence line was marked as changed"


def test_quoted_fence_hides_an_unknown_destination() -> None:
    """An unknown link inside a quoted fence is not diagnosed."""
    text = "> ~~~\n> [x](mystery.md)\n> ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the quoted fence was rewritten"
    assert not changed, "a quoted fence line was marked as changed"


def test_nested_quoted_fence_hides_its_link() -> None:
    """A fence in a nested quote hides its link."""
    text = "> > ~~~\n> > [dev](developers-guide.md)\n> > ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the nested quoted fence was rewritten"
    assert not changed, "a nested quoted fence line was marked as changed"


def test_fence_content_may_begin_with_a_quote_marker() -> None:
    """A leading marker inside a top-level fence is literal code."""
    text = "~~~\n> [dev](developers-guide.md)\n~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the literal marker line was rewritten"
    assert not changed, "a fenced line was marked as changed"


def test_fenced_quote_marker_hides_an_unknown_destination() -> None:
    """An unknown link after a literal marker inside a fence is not diagnosed."""
    text = "~~~\n> [x](mystery.md)\n~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the literal marker line was rewritten"
    assert not changed, "a fenced line was marked as changed"


def test_quoted_fence_content_keeps_an_extra_marker() -> None:
    """An extra marker inside a quoted fence is literal code."""
    text = "> ~~~\n> > [dev](developers-guide.md)\n> ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the extra-marker line was rewritten"
    assert not changed, "a quoted fence line was marked as changed"


def test_quoted_fence_extra_marker_hides_an_unknown_destination() -> None:
    """An unknown link after an extra marker is not diagnosed."""
    text = "> ~~~\n> > [x](mystery.md)\n> ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the extra-marker line was rewritten"
    assert not changed, "a quoted fence line was marked as changed"


@pytest.mark.parametrize(
    "text",
    [
        "~~~\n> [x](mystery.md)\n~~~\n[dev](developers-guide.md)\n",
        "> ~~~\n> > [x](mystery.md)\n> ~~~\n[dev](developers-guide.md)\n",
    ],
)
def test_link_after_a_closing_fence_is_rewritten(text: str) -> None:
    """A closing fence is not mistaken for a new opener."""
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the link after the closing fence was hidden"
    )
    assert changed == {3}, "only the prose line should change"


def test_list_fence_hides_a_known_destination() -> None:
    """A fence inside a list item hides its link."""
    text = "- ~~~\n  [dev](developers-guide.md)\n  ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the list fence was rewritten"
    assert not changed, "a list fence line was marked as changed"


def test_list_fence_hides_an_unknown_destination() -> None:
    """An unknown link inside a list fence is not diagnosed."""
    text = "- ~~~\n  [x](mystery.md)\n  ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the list fence was rewritten"
    assert not changed, "a list fence line was marked as changed"


def test_link_after_a_list_fence_is_rewritten() -> None:
    """A closing list fence is not mistaken for a new opener."""
    text = "- ~~~\n  [x](mystery.md)\n  ~~~\n[dev](developers-guide.md)\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the link after the list fence was hidden"
    )
    assert changed == {3}, "only the prose line should change"


def test_quoted_list_fence_hides_its_link() -> None:
    """A fence in a list item inside a quote hides its link."""
    text = "> - ~~~\n>   [dev](developers-guide.md)\n>   ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the quoted list fence was rewritten"
    assert not changed, "a quoted list fence line was marked as changed"


def test_fence_opened_later_in_a_list_item_hides_a_known_destination() -> None:
    """A fence opened after a blank line still belongs to its list item."""
    text = "- item\n\n    ~~~\n    [dev](developers-guide.md)\n    ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the deferred list fence was rewritten"
    assert not changed, "a deferred list fence line was marked as changed"


def test_fence_opened_later_in_a_list_item_hides_an_unknown_destination() -> None:
    """An unknown link in a deferred list fence is not diagnosed."""
    text = "- item\n\n    ~~~\n    [x](mystery.md)\n    ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the deferred list fence was rewritten"
    assert not changed, "a deferred list fence line was marked as changed"


def test_link_after_an_unclosed_list_fence_is_rewritten() -> None:
    """A line that leaves the list ends its fence."""
    text = "- item\n\n  ~~~\n  [x](mystery.md)\n[dev](developers-guide.md)\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the link after the unclosed list fence was hidden"
    )
    assert changed == {4}, "only the prose line should change"


def test_non_interrupting_ordered_fence_marker_is_prose() -> None:
    """A marker that cannot interrupt a paragraph opens no fence."""
    text = "paragraph\n2. ~~~\n   [dev](developers-guide.md)\n   ~~~\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the paragraph link was treated as fenced code"
    )
    assert changed == {2}, "only the link line should change"


def test_outer_list_fence_survives_leaving_an_inner_item() -> None:
    """A line that leaves an inner item stays in the outer item's fence."""
    text = (
        "- outer\n  - inner\n    text\n\n  ~~~\n  [dev](developers-guide.md)\n  ~~~\n"
    )
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the outer list fence was rewritten"
    assert not changed, "an outer list fence line was marked as changed"


def test_outer_list_fence_hides_an_unknown_destination() -> None:
    """An unknown link in the outer item's fence is not diagnosed."""
    text = "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n  ~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the outer list fence was rewritten"
    assert not changed, "an outer list fence line was marked as changed"


def test_link_after_outer_list_fence_is_rewritten() -> None:
    """A line that leaves every item ends the outer fence."""
    text = (
        "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n  ~~~\n"
        "[dev](developers-guide.md)\n"
    )
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the link after the outer list fence was hidden"
    )
    assert changed == {7}, "only the prose line should change"


def test_quoted_list_context_ends_with_its_quote() -> None:
    """A list inside a quote ends when the quote does."""
    text = "> - item\n\n  ~~~\n  code\n[dev](developers-guide.md)\n~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the top-level fence was rewritten"
    assert not changed, "a top-level fence line was marked as changed"


def test_quoted_list_unknown_destination_stays_in_the_fence() -> None:
    """An unknown link in that top-level fence is not diagnosed."""
    text = "> - item\n\n  ~~~\n  code\n[x](mystery.md)\n~~~\n"
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the top-level fence was rewritten"
    assert not changed, "a top-level fence line was marked as changed"


def test_link_after_unclosed_outer_list_fence_is_rewritten() -> None:
    """A line that leaves every item ends an unclosed outer fence."""
    text = (
        "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n"
        "[dev](developers-guide.md)\n"
    )
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the link after the unclosed outer fence was hidden"
    )
    assert changed == {6}, "only the prose line should change"


def test_unquoted_line_ends_a_quoted_fence() -> None:
    """A line outside the quote is not part of its fence."""
    text = "> ~~~\n[dev](developers-guide.md)\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the unquoted line was treated as fenced code"
    )
    assert changed == {1}, "only the unquoted line should change"


def test_deeper_quote_marker_starts_a_new_block() -> None:
    """A deeper marker opens a nested quote and ends the paragraph."""
    text = "> Unclosed `literal\n> > [dev](developers-guide.md) `literal\n"
    rewritten, changed = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the nested quote link was hidden by a span"
    )
    assert changed == {1}, "only the nested quote line should change"
