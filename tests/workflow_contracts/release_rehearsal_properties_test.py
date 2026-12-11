"""Property-test the release-rehearsal ref contract.

The parameter table in ``release_rehearsal_test`` is the readable contract;
these properties exercise arbitrary refs in the two classes the target
defines. Non-whitespace text must reach both workflow inputs unchanged, and
text containing whitespace must fail before ``gh`` runs.
"""

import typing as typ

from hypothesis import given, settings
from hypothesis import strategies as st
from release_rehearsal_support import (
    captured_argv,
    create_gh_stub,
    expected_argv,
    invocation_count,
    run_rehearsal,
)

if typ.TYPE_CHECKING:
    import pytest

#: Characters meaningful to Git refs, Make, or the shell, excluding whitespace.
_REF_CHARACTERS = "abXYZ019/._-+=:;,&|#'\"`$(){}[]<>?*\\~^%!@"

#: Any non-whitespace ref, excluding the reserved ``auto`` value.
_NON_WHITESPACE_REF = st.text(alphabet=_REF_CHARACTERS, min_size=1, max_size=24).filter(
    lambda ref: ref != "auto"
)

#: A ref with whitespace between two non-whitespace runs.
_WHITESPACE_REF = st.builds(
    lambda head, separator, tail: f"{head}{separator}{tail}",
    st.text(alphabet=_REF_CHARACTERS, min_size=1, max_size=8),
    st.sampled_from((" ", "\t", "\n")),
    st.text(alphabet=_REF_CHARACTERS, min_size=1, max_size=8),
)


@settings(max_examples=20, derandomize=True, deadline=None)
@given(ref=_NON_WHITESPACE_REF)
def test_any_non_whitespace_ref_reaches_both_inputs(
    tmp_path_factory: pytest.TempPathFactory, ref: str
) -> None:
    """Pass any non-whitespace ref literally to both workflow inputs."""
    case_dir = tmp_path_factory.mktemp("rehearsal")
    stub = create_gh_stub(case_dir)

    result = run_rehearsal(stub, case_dir, f"RELEASE_REF={ref}")

    assert result.returncode == 0, (
        f"ref {ref!r} must dispatch, got {result.returncode}: {result.stderr!r}"
    )
    assert invocation_count(stub) == 1, f"ref {ref!r} must dispatch exactly once"
    assert captured_argv(stub) == expected_argv(ref), (
        f"ref {ref!r} must reach both workflow inputs unchanged"
    )


@settings(max_examples=20, derandomize=True, deadline=None)
@given(ref=_WHITESPACE_REF)
def test_any_whitespace_ref_fails_before_dispatch(
    tmp_path_factory: pytest.TempPathFactory, ref: str
) -> None:
    """Refuse any ref containing whitespace without invoking ``gh``."""
    case_dir = tmp_path_factory.mktemp("rehearsal")
    stub = create_gh_stub(case_dir)

    result = run_rehearsal(stub, case_dir, f"RELEASE_REF={ref}")

    assert result.returncode != 0, f"ref {ref!r} must fail the target"
    assert "must not contain whitespace" in result.stderr, (
        f"ref {ref!r} must be refused for whitespace, got {result.stderr!r}"
    )
    assert "usage: make release-rehearsal" in result.stderr, (
        f"ref {ref!r} must print the usage hint, got {result.stderr!r}"
    )
    assert invocation_count(stub) == 0, f"ref {ref!r} must not reach gh"
