"""Verify bounded group tracking for saved job logs and its overflow report."""

import pytest
from ci_test_evidence import collect_attempt
from ci_test_evidence_logs import MAX_GROUP_DEPTH, _GroupScopes, parse_log
from hypothesis import given
from hypothesis import strategies as st

#: Lines that open, close or sit inside groups. One title only contains
#: "Runner Image", so it must not open image scope.
GROUP_LINES = st.sampled_from([
    "##[group]Runner Image",
    "##[group]Runner Image setup",
    "##[group]other",
    "##[endgroup]",
    "plain text",
])


def _nested_log(depth: int) -> str:
    """Nest ``depth`` groups inside Runner Image and name an image within."""
    return "\n".join([
        "##[group]Runner Image",
        *(["##[group]nested"] * (depth - 1)),
        "Image: deepest",
    ])


@pytest.mark.parametrize(
    ("depth", "image", "exceeded"),
    [
        pytest.param(MAX_GROUP_DEPTH, "deepest", False, id="at-the-limit"),
        pytest.param(MAX_GROUP_DEPTH + 1, None, True, id="one-past-the-limit"),
        pytest.param(100 * MAX_GROUP_DEPTH, None, True, id="far-past-the-limit"),
    ],
)
def test_the_depth_limit_is_reported(
    depth: int, image: str | None, *, exceeded: bool
) -> None:
    """Follow groups up to the limit, and say so once a log goes past it."""
    evidence = parse_log(_nested_log(depth))
    assert evidence["runner"]["image"] == image, f"wrong image at depth {depth}"
    assert evidence["group_scope_exceeded"] is exceeded, (
        f"wrong overflow report at depth {depth}"
    )


def test_retained_frames_stay_bounded_on_a_deep_log() -> None:
    """However deep a log goes, only ``MAX_GROUP_DEPTH`` frames are kept."""
    groups = _GroupScopes()
    for _ in range(4 * MAX_GROUP_DEPTH):
        groups.advance("##[group]nested")
        assert len(groups.frames) <= MAX_GROUP_DEPTH, "frames grew past the limit"
    assert groups.exceeded, "the overflow was not recorded"


def test_nested_groups_inherit_and_restore_image_scope() -> None:
    """A nested group shares its parent's scope, which survives its end."""
    evidence = parse_log(
        "\n".join([
            "##[endgroup]",
            "##[group]Runner Image",
            "##[group]other",
            "Image: nested",
            "##[endgroup]",
            "Version: outer",
            "##[endgroup]",
            "Image: ignored",
        ])
    )
    assert evidence["runner"]["image"] == "nested", "nested frame lost image scope"
    assert evidence["runner"]["image_version"] == "outer", "outer scope ended early"


def test_the_collector_reports_overflow_and_keeps_earlier_provenance(
    attempt: tuple[dict, dict],
) -> None:
    """Carry the overflow from a job's saved log into its collected record."""
    run, jobs = attempt
    log = "\n".join([
        "##[group]Runner Image",
        "Image: retained",
        "##[endgroup]",
        *(["##[group]nested"] * (MAX_GROUP_DEPTH + 1)),
    ])
    job_id = str(jobs["jobs"][0]["id"])
    overflowed = collect_attempt(run, jobs, {"logs": {job_id: log}})[0]["evidence"]
    assert overflowed["group_scope_exceeded"] is True, "the overflow was not reported"
    assert overflowed["runner"]["image"] == "retained", "earlier provenance was lost"
    ordinary = collect_attempt(run, jobs)[0]["evidence"]
    assert ordinary["group_scope_exceeded"] is False, "reported without an overflow"


def test_overflow_stops_only_group_dependent_extraction() -> None:
    """Keep earlier provenance and unrelated metrics after depth 256."""
    log = "\n".join([
        "##[group]Runner Image",
        *(["##[group]nested"] * 255),
        "Image: retained",
        "##[group]overflow",
        "Version: ignored",
        *(["##[endgroup]"] * 257),
        "##[group]Runner Image",
        "Image: ignored",
        "- memory: 10 MiB on 4 vCPUs",
    ])
    evidence = parse_log(log)
    assert evidence["runner"]["image"] == "retained", (
        "overflow overwrote earlier provenance"
    )
    assert evidence["runner"]["image_version"] is None, (
        "accepted version after overflow"
    )
    assert evidence["resources"]["vcpus"] == 4, "lost independent capacity record"
    assert (
        parse_log("##[group]Runner Image\nImage: fresh")["runner"]["image"] == "fresh"
    ), "overflow leaked to another log"


@given(bodies=st.lists(GROUP_LINES, max_size=40))
def test_image_scope_matches_a_search_of_the_open_titles(bodies: list[str]) -> None:
    """A line is in image scope exactly when an open group is Runner Image."""
    groups = _GroupScopes()
    titles: list[str] = []
    for index, body in enumerate(bodies):
        if body.startswith("##[group]"):
            titles.append(body.removeprefix("##[group]"))
        if body == "##[endgroup]" and titles:
            titles.pop()
        groups.advance(body)
        assert groups.in_runner_image == ("Runner Image" in titles), (
            f"line {index} of {bodies} has the wrong image scope"
        )


def test_a_title_containing_runner_image_does_not_open_image_scope() -> None:
    """Only the exact title marks the runner's own provenance record."""
    evidence = parse_log("##[group]Runner Image setup\nImage: ignored")
    assert evidence["runner"]["image"] is None, "a similar title opened image scope"
