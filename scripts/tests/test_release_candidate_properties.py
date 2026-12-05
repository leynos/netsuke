r"""Check the release-candidate resolver's SemVer ordering against generated tags.

The resolver chooses which Netsuke commit the downstream canaries build, and
its ``auto`` rule depends on ``latest_version_tag`` returning the highest
version tag. The properties here generate version tags in the shapes that
``VERSION_TAG`` accepts and check the ordering that ``version_key`` induces.

The ordering properties draw SemVer-canonical pre-release identifiers, meaning
numeric identifiers carry no leading zero, because that is the form SemVer 2.0
defines precedence for. ``VERSION_TAG`` refuses a zero-padded numeric
identifier, and the leading-zero property holds it to that: such a tag is not a
version tag, so it cannot share a key with the tag it pads. Two further
properties hold every generated version tag to the ``\Z`` anchor and to ASCII
digits.

The ``auto`` rule orders release candidates by their numeric sequence rather
than by SemVer's text comparison of ``rcN``, and prefers the ``rc.N`` spelling
at equal sequence. The final two properties check that rule against an
independent model, and check that a release of the same or a later version
sends ``auto`` to ``main``.
"""

import importlib.util
import sys
from pathlib import Path

from hypothesis import given, settings
from hypothesis import strategies as st

SCRIPT = (
    Path(__file__).resolve().parents[2]
    / ".github"
    / "scripts"
    / "resolve_release_candidate.py"
)
_SPEC = importlib.util.spec_from_file_location("resolve_release_candidate", SCRIPT)
if _SPEC is None or _SPEC.loader is None:
    message = f"cannot load {SCRIPT}"
    raise ImportError(message)
resolver = importlib.util.module_from_spec(_SPEC)
sys.modules[_SPEC.name] = resolver
_SPEC.loader.exec_module(resolver)

#: Small core numbers keep the generated tags readable in failure reports.
CORE_NUMBER = st.integers(min_value=0, max_value=999)
#: A numeric pre-release identifier, spelled without a leading zero.
NUMERIC_IDENTIFIER = st.integers(min_value=0, max_value=999).map(str)
#: An alphanumeric identifier. The mandatory non-digit in the first or second
#: position keeps it out of the numeric form, whose ordering rules differ.
ALPHANUMERIC_IDENTIFIER = st.from_regex(
    r"[0-9]{0,2}[A-Za-z-][0-9A-Za-z-]{0,3}", fullmatch=True
)
PRERELEASE = st.lists(
    st.one_of(NUMERIC_IDENTIFIER, ALPHANUMERIC_IDENTIFIER),
    min_size=1,
    max_size=3,
).map(".".join)


def _spell_tag(major: int, minor: int, patch: int, prerelease: str | None) -> str:
    """Spell a version tag from its core numbers and optional pre-release."""
    core = f"v{major}.{minor}.{patch}"
    return core if prerelease is None else f"{core}-{prerelease}"


#: Version tags that ``version_key`` must treat as version tags.
VERSION_TAGS = st.builds(
    _spell_tag,
    CORE_NUMBER,
    CORE_NUMBER,
    CORE_NUMBER,
    st.one_of(st.none(), PRERELEASE),
)
#: Tag names that are not version tags and must be ignored by the resolver.
NON_VERSION_TAG = st.sampled_from(["vTEST", "v1.2", "main", "v01.0.0", "1.0.0"])


def _key(tag: str) -> resolver.VersionKey:
    """Return the precedence key of a generated tag, which must be a version tag."""
    key = resolver.version_key(tag)
    assert key is not None, f"generated tag {tag!r} must be a version tag"
    return key


@settings(max_examples=200, deadline=None, derandomize=True)
@given(left=VERSION_TAGS, right=VERSION_TAGS)
def test_version_order_is_total(left: str, right: str) -> None:
    """Every pair of version tags is ordered one way or the other."""
    left_key, right_key = _key(left), _key(right)
    assert left_key <= right_key or right_key <= left_key, (
        f"{left!r} and {right!r} must be comparable under version_key"
    )


@settings(max_examples=200, deadline=None, derandomize=True)
@given(tags=st.lists(VERSION_TAGS, min_size=3, max_size=3))
def test_version_order_is_transitive(tags: list[str]) -> None:
    """Three version tags in a chain by key satisfy the transitive ordering."""
    # Sorting makes the premise hold for every example, so no input is wasted.
    first, second, third = sorted(tags, key=_key)
    assert _key(first) <= _key(second) <= _key(third), (
        f"sorted tags {first!r}, {second!r}, {third!r} must form a chain"
    )
    assert _key(first) <= _key(third), (
        f"{first!r} <= {second!r} <= {third!r} must imply {first!r} <= {third!r}"
    )


@settings(max_examples=200, deadline=None, derandomize=True)
@given(left=VERSION_TAGS, right=VERSION_TAGS)
def test_equal_keys_only_arise_from_equal_tags(left: str, right: str) -> None:
    """Two canonical version tags with equal keys are the same tag."""
    if _key(left) == _key(right):
        assert left == right, (
            f"{left!r} and {right!r} share a version_key but are different tags"
        )


@settings(max_examples=200, deadline=None, derandomize=True)
@given(
    tags=st.lists(VERSION_TAGS, min_size=1, max_size=8),
    noise=st.lists(NON_VERSION_TAG, max_size=3),
)
def test_latest_version_tag_has_maximal_key(tags: list[str], noise: list[str]) -> None:
    """The tag returned for a non-empty set has a key no other version tag exceeds."""
    candidates = [*tags, *noise]
    latest = resolver.latest_version_tag(candidates)
    assert latest is not None, "a set with a version tag must have a latest tag"
    assert latest in candidates, f"latest tag {latest!r} must come from the input"
    latest_key = _key(latest)
    for tag in tags:
        assert _key(tag) <= latest_key, (
            f"{tag!r} must not outrank the latest tag {latest!r}"
        )


@settings(max_examples=200, deadline=None, derandomize=True)
@given(
    majors=st.lists(CORE_NUMBER, min_size=2, max_size=2, unique=True).map(sorted),
    minor=CORE_NUMBER,
    patch=CORE_NUMBER,
    prerelease=st.one_of(st.none(), PRERELEASE),
)
def test_a_higher_major_version_wins(
    majors: list[int], minor: int, patch: int, prerelease: str | None
) -> None:
    """With everything else equal, the larger major version is the newer tag.

    The ordering properties above hold for any total order, including one
    that ignores or reverses the major number; this pins its direction.
    """
    lower, higher = (_spell_tag(major, minor, patch, prerelease) for major in majors)

    assert _key(lower) < _key(higher), f"{higher!r} must outrank {lower!r}"
    assert resolver.latest_version_tag([higher, lower]) == higher, (
        f"latest of {lower!r} and {higher!r} must be {higher!r}"
    )
    assert resolver.latest_version_tag([lower, higher]) == higher, (
        "the input order must not decide the latest tag"
    )


@settings(max_examples=100, deadline=None, derandomize=True)
@given(tags=st.lists(NON_VERSION_TAG, max_size=5))
def test_latest_version_tag_is_none_without_version_tags(
    tags: list[str],
) -> None:
    """A set holding no version tag yields no latest tag."""
    assert resolver.latest_version_tag(tags) is None, (
        f"non-version tags {tags!r} must not yield a latest tag"
    )


@settings(max_examples=50, deadline=None, derandomize=True)
@given(number=st.integers(min_value=0, max_value=99))
def test_leading_zero_identifier_is_not_a_version_tag(number: int) -> None:
    """A zero-padded numeric pre-release identifier is not SemVer, so not a tag."""
    assert resolver.version_key(f"v1.0.0-rc.{number}") is not None, (
        f"rc.{number} must be a version tag"
    )
    assert resolver.version_key(f"v1.0.0-rc.0{number}") is None, (
        f"rc.0{number} has a leading zero and must not be read as a version"
    )


#: Unicode decimal digits other than ASCII ``0``-``9``: ``\d`` and ``int``
#: both accept them, and SemVer does not.
NON_ASCII_DIGIT = st.characters(categories=["Nd"]).filter(lambda c: not c.isascii())


@settings(max_examples=200, deadline=None, derandomize=True)
@given(tag=VERSION_TAGS)
def test_a_trailing_newline_is_never_a_version_tag(tag: str) -> None:
    """A version tag followed by a newline is not a version tag."""
    assert resolver.version_key(f"{tag}\n") is None, (
        f"{tag!r} with a trailing newline must not be read as a version"
    )


@settings(max_examples=200, deadline=None, derandomize=True)
@given(tag=VERSION_TAGS, digit=NON_ASCII_DIGIT, data=st.data())
def test_a_non_ascii_digit_is_never_part_of_a_version(
    tag: str, digit: str, data: st.DataObject
) -> None:
    """Replacing any ASCII digit of a version tag with a non-ASCII one refuses it."""
    positions = [index for index, char in enumerate(tag) if char.isdigit()]
    position = data.draw(st.sampled_from(positions), label="position")
    damaged = f"{tag[:position]}{digit}{tag[position + 1 :]}"
    assert resolver.version_key(damaged) is None, (
        f"{damaged!r} carries a non-ASCII digit and must not be read as a version"
    )


#: A release-candidate sequence number. The range crosses digit-count
#: boundaries, where text ordering (``rc10`` before ``rc2``) and numeric
#: ordering disagree.
RC_SEQUENCE = st.integers(min_value=0, max_value=10_000)
#: A version core as ``(major, minor, patch)``; tuples compare as SemVer cores.
type Core = tuple[int, int, int]
CORE = st.tuples(CORE_NUMBER, CORE_NUMBER, CORE_NUMBER)
#: Which spellings a sequence number appears in: ``rc.N`` (``True``),
#: ``rcN`` (``False``), or both, so equal-sequence ties are routine.
SPELLING_CHOICES = st.sampled_from([(True,), (False,), (True, False)])
#: Distinct release-candidate spellings of one version: a sequence number and
#: whether the tag spells it ``rc.N`` (``True``) or ``rcN`` (``False``).
RC_SPELLINGS = st.dictionaries(
    RC_SEQUENCE, SPELLING_CHOICES, min_size=1, max_size=6
).map(
    lambda choices: [
        (sequence, is_dotted)
        for sequence, spellings in choices.items()
        for is_dotted in spellings
    ]
)


def _rc_tag(core: Core, sequence: int, *, is_dotted: bool) -> str:
    """Spell a release-candidate tag as ``vX.Y.Z-rc.N`` or ``vX.Y.Z-rcN``."""
    separator = "." if is_dotted else ""
    return f"{_spell_tag(*core, None)}-rc{separator}{sequence}"


def _expected_latest_rc(core: Core, spellings: list[tuple[int, bool]]) -> str:
    """Model the numeric rule: the highest sequence, then the dotted spelling."""
    # Tuples order by sequence first, and ``True`` outranks ``False``, so the
    # maximum pair is the dotted tag whenever both spellings share a sequence.
    sequence, is_dotted = max(spellings)
    return _rc_tag(core, sequence, is_dotted=is_dotted)


@settings(max_examples=200, deadline=None, derandomize=True)
@given(core=CORE, spellings=RC_SPELLINGS, data=st.data())
def test_numeric_rc_order_picks_the_highest_sequence(
    core: Core, spellings: list[tuple[int, bool]], data: st.DataObject
) -> None:
    """Numeric RC ordering chooses the highest sequence, dotted at a tie."""
    tags = [_rc_tag(core, sequence, is_dotted=dotted) for sequence, dotted in spellings]
    shuffled = data.draw(st.permutations(tags), label="shuffled")
    expected = _expected_latest_rc(core, spellings)

    assert resolver.latest_version_tag(tags, numeric_rc=True) == expected, (
        f"latest numeric RC of {tags!r} must be {expected!r}"
    )
    assert resolver.latest_version_tag(shuffled, numeric_rc=True) == expected, (
        f"the input order {shuffled!r} must not decide the latest RC"
    )


@settings(max_examples=200, deadline=None, derandomize=True)
@given(rc_core=CORE, spellings=RC_SPELLINGS, data=st.data())
def test_auto_selects_the_rc_only_while_no_release_matches_or_follows_it(
    rc_core: Core, spellings: list[tuple[int, bool]], data: st.DataObject
) -> None:
    """``auto`` picks the newest RC unless a release of its version or later exists."""
    # Drawing the release core from the RC's own core as well as at random
    # makes the same-version boundary a routine case rather than a rare one.
    release_core = data.draw(
        st.one_of(st.none(), st.just(rc_core), CORE), label="release_core"
    )
    tags = [
        _rc_tag(rc_core, sequence, is_dotted=dotted) for sequence, dotted in spellings
    ]
    if release_core is not None:
        tags.append(_spell_tag(*release_core, None))
    shuffled = data.draw(st.permutations(tags), label="shuffled")

    if release_core is not None and release_core >= rc_core:
        expected = (resolver.MAIN_REF, "main")
    else:
        latest_rc = _expected_latest_rc(rc_core, spellings)
        expected = (f"refs/tags/{latest_rc}", "rc-tag")
    assert resolver.select_auto_ref(shuffled) == expected, (
        f"auto over {shuffled!r} must select {expected!r}"
    )
