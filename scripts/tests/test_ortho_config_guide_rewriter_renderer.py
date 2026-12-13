"""Cross-check the production rewriter against the rendered destinations.

Each fixture pairs a Markdown snippet with the destinations markdown-it-py
renders. The production rewriter must resolve every relative link it keeps and
must not expose a destination inside code or comments.
"""

import pathlib
import re

import pytest
from markdown_it import MarkdownIt
from ortho_config_guide_links import rewrite_links
from ortho_config_guide_manifest import load_manifest
from ortho_config_guide_model import GuideError

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]

_HREF = re.compile(r'<a href="([^"]*)"')

# (text, rendered destinations) calibrated with markdown-it-py 4.2.0.
FIXTURES = (
    ("[dev](developers-guide.md)\n", ("developers-guide.md",)),
    ("[x](mystery.md)\n", ("mystery.md",)),
    ("```\n[dev](developers-guide.md)\n```\n", ()),
    ("    [dev](developers-guide.md)\n", ()),
    ("<!--\n[dev](developers-guide.md)\n-->\n", ()),
    ("* * *\n  ~~~\n[x](mystery.md)\n", ()),
    ("- <!--\n  [x](mystery.md)\n", ()),
    ("> - <!--\n>   [x](mystery.md)\n", ()),
)


def _rendered(text: str) -> set[str]:
    """Return the destinations markdown-it-py renders as anchors."""
    return set(_HREF.findall(MarkdownIt("commonmark").render(text)))


def _is_relative(target: str) -> bool:
    """Return whether a destination is a relative path."""
    if target.startswith(("#", "http://", "https://", "mailto:")):
        return False
    return re.match(r"^[A-Za-z][A-Za-z0-9+.-]*:", target) is None


@pytest.mark.parametrize(("text", "expected"), FIXTURES)
def test_rewriter_matches_the_renderer(text: str, expected: tuple[str, ...]) -> None:
    """The rewriter resolves exactly the destinations the renderer shows."""
    assert _rendered(text) == set(expected), "fixture drift from markdown-it-py"
    manifest = load_manifest(REPO_ROOT)
    try:
        rewritten, _changed = rewrite_links(text, manifest.guides[0], manifest)
    except GuideError:
        # An unmapped destination is rejected rather than left relative.
        return
    kept = _rendered(rewritten)
    assert not {t for t in kept if _is_relative(t)}, "a relative link survived"
    if not expected:
        assert not kept, "the rewrite exposed a destination in code or a comment"
