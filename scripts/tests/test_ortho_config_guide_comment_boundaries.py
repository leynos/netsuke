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
from ortho_config_guide_model import Guide, LinkKind, Manifest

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
    ("-     first\n    [dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    ("1.    [dev](developers-guide.md)\n", 0, ["developers-guide.md"]),
    ("1.     [x](mystery.md)\n", None, []),
    ("prefix <!-- [dev](developers-guide.md)\n~~~\n-->\n", 0, ["developers-guide.md"]),
    ("> <!--\n[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    (
        "-     first\n      [x](mystery.md)\n\nprose [dev](developers-guide.md)\n",
        3,
        ["developers-guide.md"],
    ),
    ("<!--\n[x](mystery.md)\n", None, []),
    ("prefix <!--\n[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    (
        "prefix <!--\n\n[dev](developers-guide.md)\n-->\n",
        2,
        ["developers-guide.md"],
    ),
    ("paragraph\n01. ~~~\n    [x](mystery.md)\n", None, []),
    ("prefix <!-- [x](mystery.md)\n2. continuation\n-->\n", None, []),
    (
        "text <!-- open\n# [guide](developers-guide.md) -->\n",
        1,
        ["developers-guide.md"],
    ),
    ("> <!--\n<!--\n[x](mystery.md)\n-->\n", None, []),
    ("* * *\n  ~~~\n[x](mystery.md)\n", None, []),
    ("prefix \\<!-- [dev](developers-guide.md) -->\n", 0, ["developers-guide.md"]),
    ("\t[x](mystery.md)\n", None, []),
    ("paragraph\n\t[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    ("- <!--\n[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    ("- <!--\n  [x](mystery.md)\n", None, []),
    ("> - <!--\n>   [x](mystery.md)\n", None, []),
    ("123. item\n     <!--\n     [dev](developers-guide.md)\n", None, []),
    ("    <!--\n[dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    ("> <!--\nprefix <!-- [dev](developers-guide.md)\n", 1, ["developers-guide.md"]),
    (
        "prefix <!-- first\n--> prefix <!-- [dev](developers-guide.md)\n",
        1,
        ["developers-guide.md"],
    ),
    (
        "prefix <!-- ok --> \\<!-- [dev](developers-guide.md) -->\n",
        0,
        ["developers-guide.md"],
    ),
    ("- ~~~\n\t[x](mystery.md)\n\t~~~\n", None, []),
    ("prefix <!-- [x](mystery.md) --> `<!--`\n", None, []),
)


def _expected_rewrite(
    text: str, destination: str, manifest: Manifest, guide: Guide
) -> str:
    """Replace one relative destination with its exact manifest URL."""
    upstream = manifest.destinations[destination]
    template = (
        manifest.blob_template
        if upstream.kind is LinkKind.FILE
        else manifest.tree_template
    )
    url = template.format(commit=guide.link_commit, path=upstream.path)
    return text.replace(f"]({destination})", f"]({url})")


@pytest.mark.parametrize(("text", "changed_line", "expected"), BOUNDARY_CASES)
def test_boundary_rewrites_only_the_prose_link(
    text: str, changed_line: int | None, expected: list[str]
) -> None:
    """The rewriter changes exactly the prose destinations and nothing else."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    rewritten, changed = rewrite_links(text, guide, manifest)
    if changed_line is None:
        assert rewritten == text, "the boundary text was rewritten"
        assert not changed, "a boundary line was marked as changed"
        return
    wanted = text
    for destination in expected:
        wanted = _expected_rewrite(wanted, destination, manifest, guide)
    assert rewritten == wanted, "the rewrite changed more than the destination"
    assert changed == {changed_line}, "an unexpected line changed"


@pytest.mark.parametrize(("text", "changed_line", "expected"), BOUNDARY_CASES)
def test_boundary_scanner_finds_only_prose_links(
    text: str, changed_line: int | None, expected: list[str]
) -> None:
    """The independent scanner agrees with the rewriter on every boundary."""
    assert link_targets(text) == expected, "a boundary crossing changed the scan"


def test_nbsp_does_not_close_a_fence() -> None:
    """A NBSP after a closing fence keeps the fence open."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "~~~\n[x](mystery.md)\n~~~" + chr(0xA0) + "\n[dev](developers-guide.md)\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "a NBSP suffix closed the fence"
    assert not changed, "a fenced line was marked as changed"
