"""Prove the workflow toolchain plumbing follows rust-toolchain.toml.

Every check here evaluates data flow rather than comparing a workflow literal
with the file's current channel. The fixture matrix runs the resolver with two
different channels, renders every cache family for each, and requires the
selected input and each key prefix to follow the channel that was supplied.
The negative controls live in ``toolchain_data_flow_controls_test.py``.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

import pytest
from toolchain_consumer_scan import check_unlisted_consumers
from toolchain_data_flow import violations
from toolchain_data_flow_support import (
    CHANNEL_A,
    CHANNEL_B,
    load_definitions,
    render_request,
    rendered_value,
    run_resolver,
)
from toolchain_expectations import SETUP_RUST
from toolchain_renderers import RenderOptions, render_all, renderer_scripts

if typ.TYPE_CHECKING:
    import pathlib

#: Source-to-key pairs that must change with Cargo.lock while the prefix does
#: not: the source hash is in the key, and the lane-plus-channel prefix is not.
SOURCE_KEY_PAIRS = (
    ("linux", "registry-prefix", "registry"),
    ("coverage", "CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),
    ("netsukefile", "CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),
    ("windows-gate", "registry-prefix", "registry"),
    ("windows-lint", "registry-prefix", "registry"),
)


@pytest.mark.parametrize("channel", [CHANNEL_A, CHANNEL_B])
def test_every_input_follows_the_resolved_channel(
    tmp_path: pathlib.Path, channel: str
) -> None:
    """Both channels flow into every input, not merely today's pin."""
    definitions = load_definitions()
    assert run_resolver(tmp_path, definitions, channel) == channel, (
        "the resolver must export the channel the file declares"
    )
    rendered = render_all(tmp_path, render_request(definitions, channel))
    found = violations(definitions, rendered, channel)
    assert not found, f"the toolchain data flow must follow {channel}: {found}"


def test_prefixes_stay_stable_while_source_hashes_move(
    tmp_path: pathlib.Path,
) -> None:
    """The prefix is lane plus channel; the key also hashes the sources."""
    definitions = load_definitions()
    scripts = renderer_scripts(definitions)
    first = render_all(
        tmp_path,
        render_request(
            definitions,
            CHANNEL_A,
            scripts=scripts,
            options=RenderOptions(extra={"GITHUB_RUN_ID": "1"}),
        ),
    )
    second = render_all(
        tmp_path,
        render_request(
            definitions,
            CHANNEL_A,
            scripts=scripts,
            options=RenderOptions(extra={"GITHUB_RUN_ID": "2"}),
        ),
    )
    assert first == second, (
        "an environment variable no renderer reads must not change a key"
    )
    changed = render_all(
        tmp_path,
        render_request(
            definitions,
            CHANNEL_A,
            scripts=scripts,
            options=RenderOptions(overrides={"Cargo.lock": "version = 5\n"}),
        ),
    )
    for renderer, prefix_name, key_name in SOURCE_KEY_PAIRS:
        assert rendered_value(first, renderer, prefix_name) == rendered_value(
            changed, renderer, prefix_name
        ), f"{renderer} {prefix_name} must not depend on the sources"
        assert rendered_value(first, renderer, key_name) != rendered_value(
            changed, renderer, key_name
        ), f"{renderer} {key_name} must change with Cargo.lock"
    assert rendered_value(first, "linux", "registry") == rendered_value(
        first, "coverage", "CARGO_CACHE_KEY"
    ), "the Linux gate and coverage must render the same Cargo key"
    assert rendered_value(first, "linux", "registry-prefix") == rendered_value(
        first, "coverage", "CARGO_CACHE_PREFIX"
    ), "the Linux gate and coverage must render the same Cargo prefix"


def test_an_unlisted_consumer_is_named() -> None:
    """A job using setup-rust but absent from the table is rejected."""
    definitions = {
        "ci.yml": {
            "jobs": {
                "unlisted": {"steps": [{"uses": f"{SETUP_RUST}abc"}]},
            }
        }
    }
    found = check_unlisted_consumers(definitions, set())
    assert [violation.name for violation in found] == ["unlisted-toolchain-consumer"], (
        f"an unlisted consumer must be named: {found}"
    )


def test_a_yaml_workflow_reaches_the_omission_scan(tmp_path: pathlib.Path) -> None:
    """A `.yaml` workflow is discovered and its unlisted consumer rejected."""
    (tmp_path / "ci.yml").write_text("jobs: {}\n", encoding="utf-8")
    (tmp_path / "extra.yaml").write_text(
        "jobs:\n  unlisted:\n    steps:\n      - uses: " + SETUP_RUST + "abc\n",
        encoding="utf-8",
    )
    definitions = load_definitions(tmp_path)
    assert "extra.yaml" in definitions, (
        f"the inventory must include .yaml workflows: {sorted(definitions)}"
    )
    found = check_unlisted_consumers(definitions, set())
    assert [violation.name for violation in found] == ["unlisted-toolchain-consumer"], (
        f"the .yaml consumer must be rejected: {found}"
    )
    assert "extra.yaml" in found[0].detail, (
        f"the violation must name the .yaml workflow: {found[0]}"
    )
