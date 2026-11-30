"""Property-test the non-publishing invariant of a manual rehearsal dispatch.

The dispatch scenarios are a finite table; this property exercises the same
caller-owned policy over a range of refs and caller requests, so a change that
let a dispatch publish would fail beyond the named rows.

Run via ``make test-workflow-contracts``.
"""

import authorize_release_writes as adapter
import release_write_policy as policy
from hypothesis import given, settings
from hypothesis import strategies as st
from release_publish_path_scenario_model import (
    BRANCH_REF,
    CALLER_WORKFLOW_REF,
    RC_TAG_REF,
    REPOSITORY,
)

_DISPATCH_REFS = st.sampled_from([BRANCH_REF, RC_TAG_REF, "refs/heads/feature"])
_DISPATCH_PUBLISH = st.sampled_from(["", "true"])
_DISPATCH_DRY_RUN = st.sampled_from(["", "true"])


@given(
    ref=_DISPATCH_REFS,
    publish=_DISPATCH_PUBLISH,
    dry_run=_DISPATCH_DRY_RUN,
)
@settings(max_examples=100)
def test_a_dispatch_can_never_publish(ref: str, publish: str, dry_run: str) -> None:
    """Every dispatch request yields the forced non-publishing modes."""
    context = adapter.WorkflowInputs(
        publish=publish,
        dry_run=dry_run,
        event_name="workflow_dispatch",
        ref=ref,
        workflow_ref=CALLER_WORKFLOW_REF,
        repository=REPOSITORY,
        resolver_should_publish="false",
        resolver_dry_run="true",
        resolver_should_upload_workflow_artifacts="false",
    ).as_context()

    decision = policy.authorize_release_writes(context)

    assert decision.should_publish is False, (
        f"a dispatch on {ref} with publish={publish!r} must not publish"
    )
    assert decision.dry_run is True, (
        f"a dispatch on {ref} must stay a dry run, got {decision!r}"
    )
    assert decision.should_upload_workflow_artifacts is False, (
        f"a dispatch on {ref} must not upload workflow artefacts, got {decision!r}"
    )
