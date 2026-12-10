"""Negative controls for the workflow toolchain data flow.

Each case rewrites a copy of a real workflow or composite action and requires
the checker to name the defect that rewrite introduces. Without these controls
a checker that silently stopped inspecting a connection could keep passing the
core data-flow tests over the unchanged definitions.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import re
import typing as typ

import pytest
from release_mutation_support import replace_once
from toolchain_data_flow import (
    Violation,
    check_rendered,
    check_renderer_wiring,
    check_restore_wiring,
    check_toolchain_jobs,
    check_windows_cache_inputs,
)
from toolchain_data_flow_support import (
    ACTION_DIR,
    CHANNEL_A,
    CHANNEL_B,
    WORKFLOW_DIR,
    load_definitions,
    render_request,
    reparse,
)
from toolchain_renderers import RenderOptions, render_all, renderer_scripts

if typ.TYPE_CHECKING:
    import collections.abc as cabc
    import pathlib


@dataclasses.dataclass(frozen=True, slots=True)
class LiteralControl:
    """One negative control that injects a literal toolchain value.

    Attributes
    ----------
    name
        The pytest case identifier.
    workflow
        Workflow file the literal is injected into.
    pattern
        The unique regex the injection replaces.
    replacement
        The literal-bearing text substituted for the pattern.
    expected
        The violation the checker must name.
    check
        The checker that inspects the mutated definitions.
    """

    name: str
    workflow: str
    pattern: str
    replacement: str
    expected: str
    check: cabc.Callable[[dict[str, object], str], list[Violation]]


#: The three literal shapes the contract refuses even when they equal today's
#: channel: a setup input, a Windows cache input and the release smoke cache.
LITERAL_CONTROLS: typ.Final[tuple[LiteralControl, ...]] = (
    LiteralControl(
        "setup",
        "ci.yml",
        (
            r"toolchain: \$\{\{ env\.NETSUKE_RUST_TOOLCHAIN \}\}\n"
            r"          # Preserve warnings-as-errors through toolchain setup\."
        ),
        "toolchain: nightly-2030-01-02\n"
        "          # Preserve warnings-as-errors through toolchain setup.",
        "literal-toolchain-input",
        check_toolchain_jobs,
    ),
    LiteralControl(
        "windows-cache",
        "ci-windows.yml",
        (
            r"toolchain: \$\{\{ env\.NETSUKE_RUST_TOOLCHAIN \}\}\n"
            r"          mode: restore\n          profile: gate"
        ),
        "toolchain: nightly-2030-01-02\n"
        "          mode: restore\n          profile: gate",
        "cache-input-literal",
        check_windows_cache_inputs,
    ),
    LiteralControl(
        "release-smoke",
        "release.yml",
        (
            r"toolchain: \$\{\{ env\.NETSUKE_RUST_TOOLCHAIN \}\}\n"
            r"          mode: restore\n          profile: smoke"
        ),
        "toolchain: nightly-2030-01-02\n"
        "          mode: restore\n          profile: smoke",
        "cache-input-literal",
        check_windows_cache_inputs,
    ),
)


@pytest.mark.parametrize("control", LITERAL_CONTROLS, ids=lambda item: item.name)
def test_a_literal_toolchain_input_is_named(control: LiteralControl) -> None:
    """An injected literal is a named violation even when it matches today."""
    text = (WORKFLOW_DIR / control.workflow).read_text(encoding="utf-8")
    mutation = replace_once(text, control.pattern, control.replacement)
    definitions = load_definitions()
    definitions[control.workflow] = reparse(mutation)
    found = control.check(definitions, CHANNEL_A)
    assert any(v.name == control.expected for v in found), (
        f"the {control.name} literal must be named {control.expected}: {found}"
    )


def test_a_disconnected_restore_field_is_named(tmp_path: pathlib.Path) -> None:
    """A restore field naming the wrong output is a named violation."""
    definitions = load_definitions()
    linux_text = (ACTION_DIR / "linux-gate-cache" / "action.yml").read_text(
        encoding="utf-8"
    )
    mutation = replace_once(
        linux_text,
        r"restore-keys: \$\{\{ steps\.keys\.outputs\['registry-prefix'\] \}\}",
        "restore-keys: ${{ steps.keys.outputs.registry }}",
    )
    definitions["linux-gate-cache"] = reparse(mutation)
    rendered = render_all(tmp_path, render_request(definitions, CHANNEL_A))
    found = check_restore_wiring(definitions, rendered)
    assert any(v.name == "disconnected-restore-field" for v in found), (
        f"the disconnected restore field must be named: {found}"
    )


def test_a_disconnected_renderer_id_is_named(tmp_path: pathlib.Path) -> None:
    """A restore field naming a different step identifier is a named violation."""
    definitions = load_definitions()
    linux_text = (ACTION_DIR / "linux-gate-cache" / "action.yml").read_text(
        encoding="utf-8"
    )
    mutation = replace_once(linux_text, r"id: keys", "id: cache-keys")
    definitions["linux-gate-cache"] = reparse(mutation)
    rendered = render_all(tmp_path, render_request(definitions, CHANNEL_A))
    found = check_restore_wiring(definitions, rendered)
    assert any(
        v.name == "disconnected-restore-field"
        and v.detail.startswith("linux-gate-cache")
        for v in found
    ), f"the renamed renderer identifier must be named: {found}"


def test_a_restore_before_its_renderer_is_named(tmp_path: pathlib.Path) -> None:
    """A restore step ordered before the renderer cannot read its outputs."""
    definitions = load_definitions()
    action = typ.cast("dict[str, object]", definitions["linux-gate-cache"])
    runs = typ.cast("dict[str, object]", action["runs"])
    steps = typ.cast("list[dict[str, object]]", runs["steps"])
    renderer = next(
        index
        for index, step in enumerate(steps)
        if step.get("name") == "Render cache keys"
    )
    restore = next(
        index
        for index, step in enumerate(steps)
        if step.get("name") == "Restore Cargo download store"
    )
    steps[renderer], steps[restore] = steps[restore], steps[renderer]
    rendered = render_all(tmp_path, render_request(definitions, CHANNEL_A))
    found = check_restore_wiring(definitions, rendered)
    assert any(
        v.name == "restore-before-renderer" and v.detail.startswith("linux-gate-cache")
        for v in found
    ), f"the reversed renderer and restore order must be named: {found}"


def _hardcoded_scripts(
    definitions: dict[str, object], renderers: cabc.Iterable[str]
) -> dict[str, str]:
    """Return renderer bodies with each prefix hardcoded to today's pin."""
    scripts = dict(renderer_scripts(definitions))
    # Hardcode the prefix only: the key still follows, which is exactly the
    # partial defect a literal-comparison contract would miss.
    for renderer in renderers:
        scripts[renderer] = replace_once(
            scripts[renderer],
            r'"\$\{NETSUKE_RUST_TOOLCHAIN\}"\n',
            f'"{CHANNEL_A}"\n',
        )
    return scripts


@pytest.mark.parametrize(
    "renderers",
    [("linux",), ("coverage",), ("linux", "coverage")],
    ids=["linux", "coverage", "linux-and-coverage"],
)
def test_a_hardcoded_prefix_is_exposed_by_a_second_channel(
    tmp_path: pathlib.Path, renderers: tuple[str, ...]
) -> None:
    """A literal that matches channel A still fails for channel B."""
    definitions = load_definitions()
    scripts = _hardcoded_scripts(definitions, renderers)
    matching = render_all(
        tmp_path, render_request(definitions, CHANNEL_A, scripts=scripts)
    )
    assert not check_rendered(matching, CHANNEL_A), (
        "a literal equal to the supplied channel renders cleanly, which is the trap"
    )
    found = check_rendered(
        render_all(tmp_path, render_request(definitions, CHANNEL_B, scripts=scripts)),
        CHANNEL_B,
    )
    for renderer in renderers:
        assert any(
            v.name == "renderer-missing-channel" and v.detail.startswith(renderer)
            for v in found
        ), f"the second channel must expose the hardcoded {renderer} prefix: {found}"


def test_a_hardcoded_windows_env_mapping_is_exposed(tmp_path: pathlib.Path) -> None:
    """A literal in the composite env mapping fails for a second channel."""
    definitions = load_definitions()
    action_text = (ACTION_DIR / "windows-gate-cache" / "action.yml").read_text(
        encoding="utf-8"
    )
    mutation = replace_once(
        action_text,
        re.escape("NETSUKE_RUST_TOOLCHAIN: ${{ inputs.toolchain }}"),
        "NETSUKE_RUST_TOOLCHAIN: nightly-2030-01-02",
    )
    rendered = render_all(
        tmp_path,
        render_request(
            definitions,
            CHANNEL_B,
            options=RenderOptions(windows_action=reparse(mutation)),
        ),
    )
    found = check_rendered(rendered, CHANNEL_B)
    assert any(
        v.name == "renderer-missing-channel" and v.detail.startswith("windows-gate")
        for v in found
    ), f"the hardcoded composite mapping must be exposed: {found}"


def test_a_renderer_writing_to_the_wrong_destination_is_named(
    tmp_path: pathlib.Path,
) -> None:
    """A value written to the wrong file leaves its restore scope empty."""
    definitions = load_definitions()
    text = (WORKFLOW_DIR / "coverage-main.yml").read_text(encoding="utf-8")
    mutation = replace_once(
        text,
        re.escape('} >> "$GITHUB_ENV"'),
        '} >> "$GITHUB_OUTPUT"',
    )
    definitions["coverage-main.yml"] = reparse(mutation)
    rendered = render_all(tmp_path, render_request(definitions, CHANNEL_A))
    found = check_rendered(rendered, CHANNEL_A)
    assert any(
        v.name == "renderer-missing-channel" and v.detail.startswith("coverage")
        for v in found
    ), f"the wrong output destination must be exposed: {found}"


def test_the_renderer_wiring_check_names_a_hardcoded_script() -> None:
    """The structural check also refuses a renderer that dropped the variable."""
    definitions = load_definitions()
    linux_text = (ACTION_DIR / "linux-gate-cache" / "action.yml").read_text(
        encoding="utf-8"
    )
    prefix = r'"\$\{NETSUKE_RUST_TOOLCHAIN\}"\n'
    key = r'"\$\{NETSUKE_RUST_TOOLCHAIN\}" '
    once = replace_once(linux_text, prefix, f'"{CHANNEL_A}"\n')
    mutation = replace_once(once, key, f'"{CHANNEL_A}" ')
    definitions["linux-gate-cache"] = reparse(mutation)
    found = check_renderer_wiring(definitions)
    assert any(
        isinstance(v, Violation) and v.name == "renderer-missing-channel" for v in found
    ), f"the structural check must name the hardcoded renderer: {found}"
