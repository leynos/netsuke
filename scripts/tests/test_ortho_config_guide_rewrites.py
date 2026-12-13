"""Test link rewriting and fence handling for the OrthoConfig guides.

The cases isolate one rewrite rule at a time: local and upstream destinations,
reference definitions, fragments, code fences, and unrelated links. A
real-input contract then proves that only destinations and wrapping differ
from each pristine import.
"""

import pathlib
import re

import pytest
from ortho_config_guide_links import rewrite_links
from ortho_config_guide_manifest import load_manifest
from ortho_config_guide_model import GuideError

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
GENERATED_PAIRS = (
    ("docs/ortho-config-users-guide.md", "docs/ortho-config/users-guide.md"),
    (
        "docs/ortho-config-v0-9-0-migration-guide.md",
        "docs/ortho-config/v0-9-0-migration-guide.md",
    ),
    (
        "docs/ortho-config-v0-10-0-migration-guide.md",
        "docs/ortho-config/v0-10-0-migration-guide.md",
    ),
    (
        "docs/ortho-config-v0-11-0-migration-guide.md",
        "docs/ortho-config/v0-11-0-migration-guide.md",
    ),
    (
        "docs/ortho-config-v0-12-0-migration-guide.md",
        "docs/ortho-config/v0-12-0-migration-guide.md",
    ),
)
INLINE_LINK_PATTERN = re.compile(
    r"(?P<prefix>!?\[[^\]]*\]\()(?P<target>[^)\s]+)"
    r"(?P<suffix>(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\))"
)
REFERENCE_PATTERN = re.compile(
    r"^(?P<prefix> {0,3}\[[^\]]+\]:\s*)(?P<target>\S+)"
    r"(?P<suffix>(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*)$",
    re.MULTILINE,
)
GENERATED_NOTE_PATTERN = re.compile(
    r"(?m)^> \*\*Generated copy\.\*\*.*\n"
    r"^> `make ortho-config-guides`.*\n"
    r"^> \[`[^`]+`\]\(\.\./[^)]+\)\.\n\n"
)
FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")


def _normalized_words(text: str) -> list[str]:
    """Return words with link destinations abstracted and whitespace collapsed."""
    text = INLINE_LINK_PATTERN.sub(
        lambda match: f"{match.group('prefix')}DEST{match.group('suffix')}", text
    )
    text = REFERENCE_PATTERN.sub(
        lambda match: f"{match.group('prefix')}DEST{match.group('suffix')}", text
    )
    return text.split()


def _closes_fence(line: str, opening: str) -> bool:
    """Return whether a line closes a block opened by ``opening``."""
    match = FENCE_PATTERN.match(line)
    if match is None:
        return False
    run = match.group("run")
    if run[0] != opening[0] or len(run) < len(opening):
        return False
    return not line[match.end("run") :].strip()


def _fenced_blocks(text: str) -> list[str]:
    """Return fenced code blocks including their delimiters."""
    blocks: list[str] = []
    current: list[str] | None = None
    opening = ""
    for line in text.splitlines():
        if current is None:
            match = FENCE_PATTERN.match(line)
            if match is not None:
                opening = match.group("run")
                current = [line]
            continue
        current.append(line)
        if _closes_fence(line, opening):
            blocks.append("\n".join(current))
            current = None
    return blocks


def test_unknown_relative_destination_is_rejected() -> None:
    """An unrecognized relative link names the source file and target."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    with pytest.raises(GuideError, match=r"mystery\.md"):
        rewrite_links("[x](mystery.md)\n", guide, manifest)


def test_inline_and_reference_links_preserve_fragments() -> None:
    """Both link styles are rewritten and their fragments survive."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    commit = guide.link_commit
    text = (
        "See [local](users-guide.md#target) and "
        "[upstream](adrs/adr-0004-cargo-external-subcommand-entry-point.md#why).\n"
        "\n"
        "[reference]: ortho-config-users-guide.md#other\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    expected_url = (
        "https://github.com/leynos/ortho-config/blob/"
        f"{commit}/docs/adrs/adr-0004-cargo-external-subcommand-entry-point.md#why"
    )
    assert "users-guide.md#target" in rewritten, "local fragment was lost"
    assert expected_url in rewritten, "upstream fragment was lost"
    assert "[reference]: users-guide.md#other" in rewritten, (
        "reference definition was not rewritten"
    )
    assert len(changed) == 2, "both prose lines should be marked as changed"


@pytest.mark.parametrize(
    "text",
    [
        '[dev](developers-guide.md "Development")\n',
        "[dev](developers-guide.md 'Development')\n",
        "[dev](developers-guide.md (Development))\n",
        r'[dev](developers-guide.md "Developer\"s guide")' + "\n",
        r"[dev](developers-guide.md 'Developer\'s guide')" + "\n",
        r"[dev](developers-guide.md (Developer\)s guide))" + "\n",
        '[dev]: developers-guide.md "Development"\n',
        "[dev]: developers-guide.md 'Development'\n",
        "[dev]: developers-guide.md (Development)\n",
        r'[dev]: developers-guide.md "Developer\"s guide"' + "\n",
        r"[dev]: developers-guide.md 'Developer\'s guide'" + "\n",
        r"[dev]: developers-guide.md (Developer\)s guide)" + "\n",
    ],
)
def test_titled_links_are_rewritten(text: str) -> None:
    """Inline links and reference definitions keep any CommonMark title."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "Develop" in rewritten, "the title was lost"
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the titled link was not rewritten"
    )
    assert changed == {0}, "the link line should change"


def test_titled_unknown_destination_is_rejected() -> None:
    """A titled link with an unknown destination still fails."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    with pytest.raises(GuideError, match=r"mystery\.md"):
        rewrite_links("[x](mystery.md 'Missing')\n", guide, manifest)


def test_escaped_backtick_does_not_hide_a_link() -> None:
    """An escaped backtick outside a span cannot mask a following link."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = r"Literal \` mark, [dev](developers-guide.md), then `code`." + "\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the link was hidden by the escaped backtick"
    )
    assert changed == {0}, "the link line should change"


def test_escaped_backtick_does_not_hide_an_unknown_destination() -> None:
    """An unknown link after an escaped backtick still fails."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = r"Literal \` mark, [x](mystery.md), then `code`." + "\n"
    with pytest.raises(GuideError, match=r"mystery\.md"):
        rewrite_links(text, guide, manifest)


@pytest.mark.parametrize(
    "destination",
    ["developers-guide.md", "mystery.md"],
    ids=["known", "unknown"],
)
def test_escaped_first_backtick_leaves_the_rest_as_an_opener(
    destination: str,
) -> None:
    """A link inside a span opened by the second backtick is preserved."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = f"Example \\``[link]({destination})` end.\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "the code span was rewritten"
    assert not changed, "the code line was marked as changed"


@pytest.mark.parametrize(
    "destination",
    ["developers-guide.md", "mystery.md"],
    ids=["known", "unknown"],
)
def test_code_span_with_escaped_closer_hides_the_link(destination: str) -> None:
    """A backslash before the closing run does not reopen the span."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = f"Example `[link]({destination})\\` end.\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "the code span was rewritten"
    assert not changed, "the code line was marked as changed"


@pytest.mark.parametrize(
    "text",
    [
        "[dev](<developers-guide.md>)\n",
        "[dev]: <developers-guide.md>\n",
    ],
)
def test_angle_delimited_destination_is_rewritten(text: str) -> None:
    """An angle-delimited destination keeps its delimiters around the URL."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "<https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the angle-delimited destination was not wrapped"
    )
    assert changed == {0}, "the link line should change"


def test_backtick_in_a_fence_info_string_prevents_the_fence() -> None:
    """A backtick fence whose info string contains a backtick is not a fence."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "```a`b\n[dev](developers-guide.md)\n```\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the malformed fence hid the following link"
    )
    assert changed == {1}, "only the link line should change"


def test_indented_code_hides_a_link() -> None:
    """A link in an indented code block is not rewritten or diagnosed."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "\n    [x](mystery.md)\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "the indented code was rewritten"
    assert not changed, "an indented code line was marked as changed"


def test_indented_paragraph_continuation_is_prose() -> None:
    """An indented line continuing a paragraph is still prose."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "paragraph\n    [dev](developers-guide.md)\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the indented paragraph link was hidden"
    )
    assert changed == {1}, "only the continuation line should change"


def test_multiline_comment_hides_a_link() -> None:
    """A link on an interior comment line is not rewritten or diagnosed."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "<!--\n[x](mystery.md)\n-->\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "the multiline comment was rewritten"
    assert not changed, "a comment line was marked as changed"


def test_same_line_comment_leaves_surrounding_prose() -> None:
    """A same-line comment hides its own link but not the prose before it."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "[dev](developers-guide.md) <!-- [x](mystery.md) -->\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the prose link was hidden by the comment"
    )
    assert changed == {0}, "the prose line should change"


def test_balanced_parentheses_local_destination_is_rewritten() -> None:
    """A local name with parentheses is captured and rewritten whole."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "[guide](./ortho-config-users-guide.md)\n[alt](./users-guide.md)\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert changed == {0, 1}, "both local destinations should resolve"
    assert rewritten.count("users-guide.md") == 2, "a local name was dropped"


def test_balanced_parentheses_destination_is_rewritten() -> None:
    """A mapped upstream destination with parentheses is rewritten whole."""
    import dataclasses

    from ortho_config_guide_model import LinkKind, UpstreamDestination

    manifest = load_manifest(REPO_ROOT)
    destinations = dict(manifest.destinations)
    destinations["notes(v2).md"] = UpstreamDestination(
        path="docs/notes(v2).md", kind=LinkKind.FILE
    )
    mapped = dataclasses.replace(manifest, destinations=destinations)
    rewritten, changed = rewrite_links(
        "[g](notes(v2).md)\n", manifest.guides[0], mapped
    )
    assert "docs/notes(v2).md" in rewritten, "the parenthesised destination was cut"
    assert changed == {0}, "the destination line should change"


def test_code_span_with_inner_backticks_is_preserved() -> None:
    """A code span with a shorter inner run keeps its link untouched."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = "``[guide](./users-guide.md) ` literal``\n"
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "the code span was rewritten"
    assert not changed, "the code line was marked as changed"


def test_code_fences_and_inline_code_are_preserved() -> None:
    """Link-like text inside code never triggers a rewrite or an error."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = (
        "# Title\n"
        "\n"
        "```\n"
        "[fenced](mystery.md)\n"
        "```\n"
        "\n"
        "Inline `[code](mystery.md)` stays.\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "code content was rewritten"
    assert not changed, "code lines were marked as changed"


def test_longer_fence_is_not_closed_by_a_shorter_run() -> None:
    """A four-backtick block keeps a three-backtick line as code."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = (
        "# Title\n"
        "\n"
        "````\n"
        "```\n"
        "[inside](mystery.md)\n"
        "```\n"
        "````\n"
        "\n"
        "[outside](ortho-config-users-guide.md#install-orthoconfig)\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "[inside](mystery.md)" in rewritten, (
        "the shorter run closed the longer fence"
    )
    assert "users-guide.md#install-orthoconfig" in rewritten, (
        "prose after the longer fence was skipped"
    )
    assert changed == {8}, "only the prose line should change"


def test_unrelated_links_are_preserved() -> None:
    """Absolute, anchor-only, and scheme links are left alone."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = (
        "# Title\n"
        "\n"
        "[web](https://example.com/page) [anchor](#install) "
        "[mail](mailto:dev@example.com)\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "unrelated links were rewritten"
    assert not changed, "unrelated links were marked as changed"


@pytest.mark.parametrize(("pristine", "generated"), GENERATED_PAIRS)
def test_generated_copy_preserves_prose_and_code(pristine: str, generated: str) -> None:
    """Only link destinations and wrapping differ from the pristine import."""
    imported = (REPO_ROOT / pristine).read_text(encoding="utf-8")
    copied = GENERATED_NOTE_PATTERN.sub(
        "", (REPO_ROOT / generated).read_text(encoding="utf-8")
    )
    assert _normalized_words(copied) == _normalized_words(imported), (
        f"{generated}: prose changed beyond link destinations"
    )
    assert _fenced_blocks(copied) == _fenced_blocks(imported), (
        f"{generated}: fenced code changed"
    )
