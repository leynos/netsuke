"""Test where comments, fences, code spans, and list padding meet.

Each case pairs the rewriter and the independent scanner with one boundary:
a quote that opens indented code, a fence inside a comment, a comment inside
a fence or code span, an inline or block closer, a second comment on a closing
line, and list padding that starts or continues indented code.
"""

import pathlib

import pytest
from ortho_config_guide_links import rewrite_links
from ortho_config_guide_manifest import load_manifest
from ortho_config_guide_markdown_test_support import link_targets

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]

# Each case pairs the text with the only line the rewriter may change; ``None``
# means the whole text must stay byte-identical.
BOUNDARY_CASES = (
    ("paragraph\n>     [x](mystery.md)\n", None, []),
    (
        "<!--\n```\n[x](mystery.md)\n-->\n[dev](developers-guide.md)\n",
        4,
        ["developers-guide.md"],
    ),
    ("~~~\n<!--\n~~~\n[dev](developers-guide.md)\n", 3, ["developers-guide.md"]),
    ("`<!--`\n[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    ("-     [x](mystery.md)\n", None, []),
    ("-    [dev](developers-guide.md)\n", 0, ["developers-guide.md"]),
    (
        "prefix <!--\n[x](mystery.md)\n--> [dev](developers-guide.md)\n",
        2,
        ["developers-guide.md"],
    ),
    ("<!--\n[x](mystery.md)\n--> [dev](developers-guide.md)\n", None, []),
    (
        "> prefix <!--\n> [x](mystery.md)\n> --> [dev](developers-guide.md)\n",
        2,
        ["developers-guide.md"],
    ),
    (
        (
            "prefix <!--\n[x](mystery.md)\n"
            "--> <!-- [hidden](mystery.md) --> [dev](developers-guide.md)\n"
        ),
        2,
        ["developers-guide.md"],
    ),
    ("-     first\n      [x](mystery.md)\n", None, []),
    (
        "-     first\n      [x](mystery.md)\n\nprose [dev](developers-guide.md)\n",
        3,
        ["developers-guide.md"],
    ),
    ("<!--\n[x](mystery.md)\n", None, []),
    ("prefix <!--\n[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    ("- <!--\n[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    (
        "prefix <!--\n\n[dev](developers-guide.md)\n-->\n",
        2,
        ["developers-guide.md"],
    ),
)


@pytest.mark.parametrize(("text", "changed_line", "expected"), BOUNDARY_CASES)
def test_boundary_rewrites_only_the_prose_link(
    text: str, changed_line: int | None, expected: list[str]
) -> None:
    """The rewriter changes the prose link and leaves boundary text alone."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    rewritten, changed = rewrite_links(text, guide, manifest)
    if changed_line is None:
        assert rewritten == text, "the boundary text was rewritten"
        assert not changed, "a boundary line was marked as changed"
    else:
        assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
            "a link after the boundary was hidden"
        )
        assert changed == {changed_line}, "an unexpected line changed"


@pytest.mark.parametrize(("text", "changed_line", "expected"), BOUNDARY_CASES)
def test_boundary_scanner_finds_only_prose_links(
    text: str, changed_line: int | None, expected: list[str]
) -> None:
    """The independent scanner agrees with the rewriter on every boundary."""
    assert link_targets(text) == expected, "a boundary crossing changed the scan"
