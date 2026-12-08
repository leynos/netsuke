"""Prove the workflow toolchain plumbing follows rust-toolchain.toml.

Every check here evaluates data flow rather than comparing a workflow literal
with the file's current channel. The fixture matrix runs the resolver with two
different channels, renders every cache family for each, and requires the
selected input and each key prefix to follow the channel that was supplied.
The negative controls mutate copies of the real definitions and require the
named violation, so a checker that stopped detecting the defect cannot pass.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import os
import typing as typ

import pytest
import yaml
from release_mutation_support import replace_once
from toolchain_consumer_scan import check_unlisted_consumers
from toolchain_data_flow import (
    Violation,
    check_rendered,
    check_renderer_wiring,
    check_restore_wiring,
    check_toolchain_jobs,
    check_windows_cache_inputs,
    violations,
)
from toolchain_expectations import SETUP_RUST
from toolchain_renderers import (
    RendererCommandError,
    RenderOptions,
    render_all,
    renderer_scripts,
    run_bash,
    stage_workspace,
)
from workflow_loading import REPO_ROOT, WORKFLOW_DIR, load_workflow

if typ.TYPE_CHECKING:
    import collections.abc as cabc
    import pathlib

ACTION_DIR = REPO_ROOT / ".github" / "actions"
WORKFLOW_SUFFIXES = {".yml", ".yaml"}
ACTIONS = ("resolve-toolchain", "linux-gate-cache", "windows-gate-cache")


def _workflow_names(directory: pathlib.Path) -> tuple[str, ...]:
    """Return the workflow file names in ``directory``."""
    return tuple(
        sorted(
            path.name
            for path in directory.iterdir()
            if path.suffix in WORKFLOW_SUFFIXES
        )
    )


WORKFLOWS = _workflow_names(WORKFLOW_DIR)

CHANNEL_A = "nightly-2030-01-02"
CHANNEL_B = "nightly-2031-03-04"

#: Source-to-key pairs that must change with Cargo.lock while the prefix does
#: not: the source hash is in the key, and the lane-plus-channel prefix is not.
SOURCE_KEY_PAIRS = (
    ("linux", "registry-prefix", "registry"),
    ("coverage", "CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),
    ("netsukefile", "CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),
    ("windows-gate", "registry-prefix", "registry"),
    ("windows-lint", "registry-prefix", "registry"),
)


def load_definitions(workflow_dir: pathlib.Path | None = None) -> dict[str, object]:
    """Load every workflow and composite action the checks read."""
    directory = workflow_dir or WORKFLOW_DIR
    definitions: dict[str, object] = {
        name: load_workflow(directory / name) for name in _workflow_names(directory)
    }
    for name in ACTIONS:
        text = (ACTION_DIR / name / "action.yml").read_text(encoding="utf-8")
        definitions[name] = yaml.safe_load(text)
    return definitions


def resolver_script(definitions: dict[str, object]) -> str:
    """Return the resolver action's shell body."""
    action = typ.cast("dict[str, object]", definitions["resolve-toolchain"])
    runs = typ.cast("dict[str, object]", action["runs"])
    steps = typ.cast("list[dict[str, object]]", runs["steps"])
    return next(str(step["run"]) for step in steps if "run" in step)


def run_resolver(
    root: pathlib.Path, definitions: dict[str, object], channel: str
) -> str:
    """Run the resolver against ``channel`` and return its exported value."""
    stage_workspace(root)
    (root / "rust-toolchain.toml").write_text(
        f'[toolchain]\nchannel = "{channel}"\n', encoding="utf-8"
    )
    (root / "scripts").mkdir(parents=True, exist_ok=True)
    reader = (REPO_ROOT / "scripts" / "read-toolchain-channel.sh").read_text(
        encoding="utf-8"
    )
    (root / "scripts" / "read-toolchain-channel.sh").write_text(
        reader, encoding="utf-8"
    )
    github_env = root / "github-env"
    github_env.write_text("", encoding="utf-8")
    completed = run_bash(
        resolver_script(definitions),
        root,
        {
            "PATH": os.environ.get("PATH", ""),
            "HOME": str(root),
            "GITHUB_ENV": str(github_env),
        },
        check=False,
    )
    exported = {}
    for line in github_env.read_text(encoding="utf-8").splitlines():
        name, separator, value = line.partition("=")
        if separator:
            exported[name] = value
    if completed.returncode != 0:
        raise RendererCommandError(
            completed.returncode, completed.stdout, completed.stderr
        )
    return exported["NETSUKE_RUST_TOOLCHAIN"]


@pytest.mark.parametrize("channel", [CHANNEL_A, CHANNEL_B])
def test_every_input_follows_the_resolved_channel(
    tmp_path: pathlib.Path, channel: str
) -> None:
    """Both channels flow into every input, not merely today's pin."""
    definitions = load_definitions()
    assert run_resolver(tmp_path, definitions, channel) == channel, (
        "the resolver must export the channel the file declares"
    )
    rendered = render_all(tmp_path, channel, renderer_scripts(definitions))
    found = violations(definitions, rendered, channel)
    assert not found, f"the toolchain data flow must follow {channel}: {found}"


def test_prefixes_stay_stable_while_source_hashes_move(
    tmp_path: pathlib.Path,
) -> None:
    """The prefix is lane plus channel; the key also hashes the sources."""
    definitions = load_definitions()
    scripts = renderer_scripts(definitions)
    first = render_all(
        tmp_path, CHANNEL_A, scripts, RenderOptions(extra={"GITHUB_RUN_ID": "1"})
    )
    second = render_all(
        tmp_path, CHANNEL_A, scripts, RenderOptions(extra={"GITHUB_RUN_ID": "2"})
    )
    assert first == second, (
        "an environment variable no renderer reads must not change a key"
    )
    changed = render_all(
        tmp_path,
        CHANNEL_A,
        scripts,
        RenderOptions(overrides={"Cargo.lock": "version = 5\n"}),
    )
    for renderer, prefix_name, key_name in SOURCE_KEY_PAIRS:
        assert first[renderer][prefix_name] == changed[renderer][prefix_name], (
            f"{renderer} {prefix_name} must not depend on the sources"
        )
        assert first[renderer][key_name] != changed[renderer][key_name], (
            f"{renderer} {key_name} must change with Cargo.lock"
        )
    assert first["linux"]["registry"] == first["coverage"]["CARGO_CACHE_KEY"], (
        "the Linux gate and coverage must render the same Cargo key"
    )
    assert (
        first["linux"]["registry-prefix"] == first["coverage"]["CARGO_CACHE_PREFIX"]
    ), "the Linux gate and coverage must render the same Cargo prefix"


def _reparse(text: str) -> object:
    """Parse a mutated workflow or action fixture afresh."""
    return yaml.safe_load(text)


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
    definitions[control.workflow] = _reparse(mutation)
    found = control.check(definitions, CHANNEL_A)
    assert any(v.name == control.expected for v in found), (
        f"the {control.name} literal must be named {control.expected}: {found}"
    )


def test_a_disconnected_restore_field_is_named() -> None:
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
    definitions["linux-gate-cache"] = _reparse(mutation)
    found = check_restore_wiring(definitions)
    assert any(v.name == "disconnected-restore-field" for v in found), (
        f"the disconnected restore field must be named: {found}"
    )


def _hardcoded_scripts(definitions: dict[str, object], renderer: str) -> dict[str, str]:
    """Return renderer bodies with one prefix channel hardcoded to today's pin."""
    scripts = dict(renderer_scripts(definitions))
    # Hardcode the prefix only: the key still follows, which is exactly the
    # partial defect a literal-comparison contract would miss.
    scripts[renderer] = replace_once(
        scripts[renderer],
        r'"\$\{NETSUKE_RUST_TOOLCHAIN\}"\n',
        f'"{CHANNEL_A}"\n',
    )
    return scripts


@pytest.mark.parametrize("renderer", ["linux", "coverage"])
def test_a_hardcoded_prefix_is_exposed_by_a_second_channel(
    tmp_path: pathlib.Path, renderer: str
) -> None:
    """A literal that matches channel A still fails for channel B."""
    definitions = load_definitions()
    scripts = _hardcoded_scripts(definitions, renderer)
    matching = render_all(tmp_path, CHANNEL_A, scripts)
    assert not check_rendered(matching, CHANNEL_A), (
        "a literal equal to the supplied channel renders cleanly, which is the trap"
    )
    found = check_rendered(render_all(tmp_path, CHANNEL_B, scripts), CHANNEL_B)
    assert any(
        v.name == "renderer-missing-channel" and v.detail.startswith(renderer)
        for v in found
    ), f"the second channel must expose the hardcoded {renderer} prefix: {found}"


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
    definitions["linux-gate-cache"] = _reparse(mutation)
    found = check_renderer_wiring(definitions)
    assert any(
        isinstance(v, Violation) and v.name == "renderer-missing-channel" for v in found
    ), f"the structural check must name the hardcoded renderer: {found}"
