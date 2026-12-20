"""Verify bounded, constant-work group bookkeeping for saved job logs."""

from collections import UserList

import pytest
from ci_test_evidence_logs import _NativeLogContext, parse_log
from ci_test_evidence_types import empty_evidence


class _NoScan(UserList[bool]):
    """Fail on a whole-stack membership query even for small inputs."""

    def __contains__(self, item: object) -> bool:
        """Reject a search in place of reading the current frame."""
        pytest.fail(f"searched open groups for {item!r}")


def test_tracking_never_searches_open_frames() -> None:
    """Each line needs only the top frame, including nested image groups."""
    bodies = [
        "##[endgroup]",
        "##[group]Runner Image",
        "##[group]Runner Image",
        "##[endgroup]",
        "##[group]other",
        "Image: nested",
        "##[endgroup]",
        "Version: outer",
        "##[endgroup]",
        "Image: ignored",
    ]
    context = _NativeLogContext(
        lines=[(None, body) for body in bodies],
        evidence=empty_evidence(),
        groups=_NoScan(),
    )
    for index in range(len(bodies)):
        context.consume(index)
    assert context.evidence["runner"]["image"] == "nested", (
        "nested frame lost image scope"
    )
    assert context.evidence["runner"]["image_version"] == "outer", (
        "outer scope ended early"
    )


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
