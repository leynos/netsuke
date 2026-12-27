"""Property tests for the RPM argv boundary and staged-copy invariants.

The named regression tests pin the issue #989 examples. These properties cover
the open input spaces behind them: arbitrary caller names must never reach the
RPM argument vector, the lead-magic gate must accept exactly binary packages,
and the staged copy must stay byte-identical and read-only.
"""

import pathlib
import stat
import tempfile

import pytest
from hypothesis import HealthCheck, given, settings
from hypothesis import strategies as st
from linux_package_validation_fixtures import (
    RPM_TAGS,
    FakePackageCommands,
    expected_rpm_argv,
    load_rpm_copy,
    load_validator,
    rpm_queries,
    write_package_inputs,
)

_RPM_LEAD_MAGIC = b"\xed\xab\xee\xdb"
# Keep generated names usable as POSIX filenames while exercising RPM syntax,
# shell punctuation and whitespace.
_NAME_ALPHABET = "abAB01%{}()$-_. "
_DIST_NAMES = st.text(alphabet=_NAME_ALPHABET, min_size=1, max_size=10).filter(
    lambda value: value not in {".", ".."} and not value.startswith("-")
)
_STEMS = st.text(alphabet=_NAME_ALPHABET, min_size=1, max_size=10)


def _assert_hardened_rpm_calls(
    dist: pathlib.Path,
    rpm_name: str,
    runner: FakePackageCommands,
) -> None:
    """Assert every recorded RPM call uses the fixed operand and clean names."""
    tool = str(pathlib.Path("/usr/bin/rpm").absolute())
    queries = rpm_queries(runner)
    assert len(queries) == len(RPM_TAGS), "every RPM tag should be queried"
    for call, tag in zip(queries, RPM_TAGS, strict=True):
        assert list(call.argv) == expected_rpm_argv(tool, tag), (
            "RPM must receive only the fixed operand and hardened flags"
        )
        rendered = " ".join(call.argv)
        assert str(dist) not in rendered, "the dist path must not reach RPM"
        assert rpm_name not in rendered, "the basename must not reach RPM"


@given(dist_name=_DIST_NAMES, stem=_STEMS)
@settings(
    max_examples=15,
    deadline=None,
    suppress_health_check=[HealthCheck.function_scoped_fixture],
)
def test_rpm_argv_never_carries_caller_syntax(
    dist_name: str,
    stem: str,
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Keep every generated dist path and basename out of the RPM argv."""
    module = load_validator()
    monkeypatch.setattr(module.shutil, "which", lambda name: f"/usr/bin/{name}")
    rpm_name = f"pkg-{stem}.rpm"
    with tempfile.TemporaryDirectory() as raw:
        root = pathlib.Path(raw)
        dist, manifest, licence = write_package_inputs(
            root, dist_name=dist_name, rpm_name=rpm_name
        )
        runner = FakePackageCommands()
        status = module.main(
            [
                "--dist",
                str(dist),
                "--manifest",
                str(manifest),
                "--package-name",
                "netsuke",
                "--license-file",
                str(licence),
            ],
            runner=runner,
            launcher=runner.launch,
        )

    assert status == 0, (
        f"the fake package should validate for {dist_name!r}/{rpm_name!r}"
    )
    _assert_hardened_rpm_calls(dist, rpm_name, runner)


@given(content=st.binary(max_size=64))
@settings(
    max_examples=40,
    deadline=None,
    suppress_health_check=[HealthCheck.function_scoped_fixture],
)
def test_staged_copy_accepts_exactly_the_lead_magic(
    content: bytes,
    tmp_path: pathlib.Path,
) -> None:
    """Accept the staged copy if and only if it starts with the lead magic."""
    module = load_rpm_copy()
    source = tmp_path / "source.rpm"
    source.write_bytes(content)
    if content.startswith(_RPM_LEAD_MAGIC):
        with module.staged_rpm_copy(source) as directory:
            assert (directory / "package.rpm").read_bytes() == content, (
                "an accepted copy must carry the original bytes"
            )
    else:
        with (
            pytest.raises(module.PackageValidationError) as excinfo,
            module.staged_rpm_copy(source),
        ):
            pytest.fail("content without the lead magic must be refused")
        assert excinfo.value.issue is module.PackageValidationIssue.PACKAGE_LEAD, (
            "non-RPM content must stay a lead-magic refusal"
        )


@given(suffix=st.binary(max_size=128))
@settings(
    max_examples=30,
    deadline=None,
    suppress_health_check=[HealthCheck.function_scoped_fixture],
)
def test_staged_copy_is_byte_identical_and_read_only(
    suffix: bytes,
    tmp_path: pathlib.Path,
) -> None:
    """Keep arbitrary package bytes identical and the copy read-only."""
    content = _RPM_LEAD_MAGIC + suffix
    module = load_rpm_copy()
    source = tmp_path / "source.rpm"
    source.write_bytes(content)

    with module.staged_rpm_copy(source) as directory:
        copy = directory / "package.rpm"
        assert copy.read_bytes() == content, (
            "the staged copy must keep the source bytes"
        )
        assert stat.S_IMODE(copy.stat().st_mode) == 0o400, (
            "the staged copy must remain read-only"
        )
