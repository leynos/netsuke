"""Hold the single-execution rule for Linux tests.

One instrumented run measures coverage and executes the suite together, so the
lane compiles the workspace once per pull request instead of twice. That only
stays honest while the instrumented invocation is as broad as an
uninstrumented one would have been, so these checks pin its flags, pin the
doctest pass that `cargo llvm-cov nextest` cannot perform, and reject a second
Linux job quietly reintroducing `cargo nextest` or `cargo test`.

The Makefile reading those checks lean on lives in ``makefile_recipes.py``, so
this module states the coverage contract and that one owns the file access.

Run via ``make test-workflow-contracts``.
"""

import re
import tomllib
import typing as typ

import makefile_recipes
import pytest
from cache_contract_data import WORKFLOW_DIR
from makefile_recipes import load_makefile, makefile_recipe
from makefile_variables import expand_makefile_variables, makefile_definitions
from workflow_loading import (
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
    workflow_job,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

#: Inputs that make the coverage run as broad as `make test` was. Without
#: `all-features` the `legacy-digests` tests in `src/stdlib/path/hash_utils.rs`
#: and `tests/std_filter_tests/hash_filters.rs` stop running; without
#: `all-targets` the two `benches/` targets stop compiling; without `doctests`
#: nothing runs the doctests, which `cargo llvm-cov nextest` cannot execute.
REQUIRED_COVERAGE_INPUTS = {
    "all-features": "true",
    "all-targets": "true",
    "doctests": "true",
}

#: Every job that measures coverage, and the event it is restricted to. Two
#: coverage runs against one commit pay twice and give the ratchet baseline
#: two writers.
COVERAGE_PRODUCERS = {
    ("ci.yml", "build-test"): "github.event_name == 'pull_request'",
    ("coverage-main.yml", "coverage-upload"): None,
}


def test_definitions_are_substituted_one_level_and_unknown_names_left_alone() -> None:
    """Check the pure expansion against supplied definitions, with no file read.

    The helper is deliberately a plain substitution so that its behaviour can
    be pinned here, and so a recipe's flag is never asserted against a value
    that came from somewhere the test did not name.
    """
    definitions = {"GATE_RUSTFLAGS": 'RUSTFLAGS="$(RUSTFLAGS:+$RUSTFLAGS )-D warnings"'}
    text = "$(GATE_RUSTFLAGS) $(CARGO) nextest run $(UNDEFINED)"

    expanded = expand_makefile_variables(text, definitions)

    assert expanded == (
        'RUSTFLAGS="$(RUSTFLAGS:+$RUSTFLAGS )-D warnings" '
        "$(CARGO) nextest run $(UNDEFINED)"
    ), "one level only: nested references survive for the shell or Make to resolve"
    assert expand_makefile_variables("nothing to do", {}) == "nothing to do", (
        "text naming no variable must pass through untouched"
    )
    assert makefile_definitions("FOO ?= bar\nBAZ = qux\nnot a definition\n") == {
        "FOO": "bar",
        "BAZ": "qux",
    }, "both assignment spellings count, and prose does not"


def test_the_loader_reports_an_unreadable_makefile_with_its_path(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """Fail the loader test, not the assertion, when the Makefile is unreadable.

    The pure helpers take text, so the fallible read is the whole of the
    boundary, and this is where it owes the caller a diagnosis. A missing file
    and undecodable bytes are the two ways in; the second is the one worth
    driving, because it is what a UTF-8 read of a file written by a non-UTF-8
    editor looks like.

    Both readers are driven, not just :func:`load_makefile`: the recipe reader
    reaches the same path, and a contract that only exercised the loader would
    report the recipe reader's own read as covered while it failed with a bare
    ``OSError`` beside an assertion about a gate's flags.
    """
    # Patch the reader's own module: that is where the path is looked up, and a
    # patch against this module's namespace would silently do nothing.
    broken = tmp_path / "Makefile"
    broken.write_bytes(b"\xff\xfe not utf-8")
    monkeypatch.setattr(makefile_recipes, "MAKEFILE_PATH", broken)
    with pytest.raises(
        pytest.fail.Exception, match=re.escape(f"could not read {broken}")
    ):
        load_makefile()
    with pytest.raises(
        pytest.fail.Exception, match=re.escape(f"could not read {broken}")
    ):
        makefile_recipe("test-nextest")

    missing = tmp_path / "absent" / "Makefile"
    monkeypatch.setattr(makefile_recipes, "MAKEFILE_PATH", missing)
    with pytest.raises(
        pytest.fail.Exception, match=re.escape(f"could not read {missing}")
    ):
        load_makefile()
    with pytest.raises(
        pytest.fail.Exception, match=re.escape(f"could not read {missing}")
    ):
        makefile_recipe("test-nextest")


@pytest.mark.parametrize(
    ("workflow_name", "job_name"), sorted(COVERAGE_PRODUCERS, key=str)
)
def test_the_instrumented_run_is_as_broad_as_an_uninstrumented_one(
    workflow_name: str, job_name: str
) -> None:
    """Require every coverage run to execute the whole suite.

    The instrumented run replaced a separate `cargo nextest` execution, so
    narrowing its features or targets would silently retire tests rather than
    remove duplicated work.
    """
    workflow = load_workflow(WORKFLOW_DIR / workflow_name)
    step = named_step(job_steps(workflow, job_name), "Test and Measure Coverage")
    inputs = step.get("with")
    assert isinstance(inputs, dict), f"{workflow_name} {job_name} must pass inputs"
    for name, expected in REQUIRED_COVERAGE_INPUTS.items():
        assert inputs.get(name) == expected, (
            f"{workflow_name} {job_name} must pass {name}={expected!r}, "
            f"got {inputs.get(name)!r}"
        )


@pytest.mark.parametrize(
    ("workflow_name", "job_name"), sorted(COVERAGE_PRODUCERS, key=str)
)
def test_warnings_are_denied_through_the_toolchain_setup(
    workflow_name: str, job_name: str
) -> None:
    """Require `-D warnings` to reach the instrumented run.

    The job declares no `env.RUSTFLAGS`; `tests/polonius_toolchain_contract.rs`
    holds that. `setup-rust` exports the flag instead, and `cargo llvm-cov`
    appends its instrumentation to whatever it finds, so the setting survives.
    """
    workflow = load_workflow(WORKFLOW_DIR / workflow_name)
    setup = named_step(job_steps(workflow, job_name), "Setup Rust")
    inputs = setup.get("with")
    assert isinstance(inputs, dict), "Setup Rust must declare inputs"
    assert inputs.get("rustflags") == "-D warnings", (
        f"{workflow_name} {job_name} must deny warnings through setup-rust"
    )


def test_no_bespoke_doctest_step_shadows_the_action() -> None:
    """Require the doctest pass to come from the coverage action.

    The action runs `cargo test --doc --workspace` under the same feature
    selection as the instrumented run, so a hand-rolled step beside it would
    state that selection twice and let the two drift apart.
    """
    steps = job_steps(load_workflow(WORKFLOW_DIR / "ci.yml"), "build-test")
    assert not [step for step in steps if step.get("name") == "Doctests"], (
        "the coverage action's doctests input replaced the bespoke step"
    )


def test_the_local_test_target_still_runs_both_passes() -> None:
    """Keep `make test` running what CI runs, for local parity.

    CI drives the doctests through the coverage action, but a contributor runs
    `make test`, so the target must still compose both passes with the same
    breadth.
    """
    makefile = load_makefile()
    assert "test: test-nextest doctest" in makefile, (
        "`make test` must compose the nextest and doctest passes"
    )
    definitions = makefile_definitions(makefile)
    nextest = expand_makefile_variables(makefile_recipe("test-nextest"), definitions)
    for flag in ("--workspace", "--all-targets", "--all-features"):
        assert flag in nextest, f"the local nextest pass must pass {flag}"
    doctest = expand_makefile_variables(makefile_recipe("doctest"), definitions)
    for flag in ("--workspace", "--doc", "--all-features"):
        assert flag in doctest, f"the local doctest pass must pass {flag}"
    for recipe, label in ((nextest, "nextest"), (doctest, "doctest")):
        assert "-D warnings" in recipe, f"the local {label} pass must deny warnings"


def test_only_dedicated_profiles_have_extended_budgets() -> None:
    """Keep long allowances scoped to profiles a dedicated target selects.

    Ordinary and coverage profiles retain the five-minute default. The Kani
    profile owns the cold compile allowance, and the mutation-selection
    profile owns the wider exclusion probe, which measured 466.20 s on the
    two-vCPU CI runner. Neither profile is selected by `make test` or the
    coverage lanes.
    """
    config = tomllib.loads(
        (REPO_ROOT / ".config" / "nextest.toml").read_text(encoding="utf-8")
    )
    profiles = config["profile"]
    ordinary = profiles["default"]
    ordinary_timeout = ordinary["slow-timeout"]
    assert ordinary_timeout == {"period": "60s", "terminate-after": 5}, (
        f"the default profile's slow-timeout changed: {ordinary_timeout}"
    )
    assert not any(
        "slow-timeout" in override for override in ordinary.get("overrides", [])
    ), "the default profile must not inherit the Kani compile allowance"

    kani = profiles["kani"]
    kani_whole_run = kani["global-timeout"]
    assert kani_whole_run == "42m", (
        f"the Kani whole-run budget changed: {kani_whole_run}"
    )
    kani_timeout = kani["slow-timeout"]
    assert kani_timeout == {"period": "60s", "terminate-after": 5}, (
        f"the Kani profile's base slow-timeout changed: {kani_timeout}"
    )
    configured = {
        override["filter"]: override["slow-timeout"]
        for override in kani["overrides"]
        if "slow-timeout" in override
    }
    expected = {
        "test(/^prewarm::prewarm_kani_mutation_target($|::)/)": {
            "period": "60s",
            "terminate-after": 15,
        },
        (
            "test(/^negative::"
            "compile_kani_tree_rejects_trees_that_do_not_compile($|::)/)"
        ): {"period": "60s", "terminate-after": 15},
        (
            "test(/^compile_guard::"
            "every_patched_tree_compiles_under_denied_warnings($|::)/)"
        ): {"period": "60s", "terminate-after": 40},
    }
    assert configured == expected, (
        "only the Kani prewarm, its negative control, and the patch sweep may "
        "carry extended allowances"
    )

    mutation_selection = profiles["mutation-selection"]
    assert mutation_selection["inherits"] == "default"
    assert "global-timeout" not in mutation_selection, (
        "the mutation-selection profile is not a whole-run lane"
    )
    mutation_base = mutation_selection["slow-timeout"]
    assert mutation_base == {"period": "60s", "terminate-after": 5}, (
        f"the mutation-selection profile's base slow-timeout changed: {mutation_base}"
    )
    mutation_configured = {
        override["filter"]: override["slow-timeout"]
        for override in mutation_selection["overrides"]
        if "slow-timeout" in override
    }
    mutation_expected = {
        "test(/^the_wider_exclusion_guarantee_holds($|::)/)": {
            "period": "60s",
            "terminate-after": 16,
        }
    }
    assert mutation_configured == mutation_expected, (
        "only the wider exclusion probe may carry an extended allowance"
    )


def test_the_kani_prewarm_is_scheduled_before_its_negative_check() -> None:
    """Keep the prewarm ahead of the negative check in their shared invocation.

    The `nested-cargo-builds` group serializes the two tests but does not order
    them, so the priority is what puts the prewarm first. Without it a cold
    target charges the dependency build to the negative check's allowance,
    which is the cost the split exists to avoid. Both overrides live in the
    Kani profile, which is the one the gate selects.
    """
    config = tomllib.loads(
        (REPO_ROOT / ".config" / "nextest.toml").read_text(encoding="utf-8")
    )
    priorities = {
        override["filter"]: override.get("priority", 0)
        for override in config["profile"]["kani"]["overrides"]
    }
    prewarm = "test(/^prewarm::prewarm_kani_mutation_target($|::)/)"
    negative = (
        "test(/^negative::compile_kani_tree_rejects_trees_that_do_not_compile($|::)/)"
    )
    assert priorities[prewarm] == 1, (
        f"the prewarm must retain priority 1, got {priorities[prewarm]!r}"
    )
    assert priorities[prewarm] > priorities[negative], (
        "the prewarm must be scheduled before the negative check that shares "
        "its invocation"
    )


def test_packaging_list_check_compiles_nothing() -> None:
    """Keep the packaging test to the file list, which spawns no build."""
    source = (REPO_ROOT / "tests" / "packaging_smoke_tests.rs").read_text(
        encoding="utf-8"
    )
    forbidden = (
        r"\b(?:TempDir|tempdir(?:_in)?)\b|"
        r'\.env(?:_remove)?\(\s*"CARGO_(?:TARGET_DIR|BUILD_TARGET_DIR|BUILD_BUILD_DIR)"'
    )
    assert not re.search(forbidden, source), "preserve Cargo's build placement"
    assert '"publish"' not in source, (
        "publish verification compiles the package, so it belongs to "
        "`make test-package-verify`, not to a timed test"
    )
    required = (
        '.args(["package", "--list", "--allow-dirty", "-p", "netsuke-build"])',
        "assert_required_paths_present(&packaged_paths, &readme_paths, &source_paths);",
        "assert_forbidden_roots_absent(&packaged_paths);",
    )
    assert all(fragment in source for fragment in required), (
        "the packaged file-list assertions must remain intact"
    )


def test_package_verification_runs_outside_the_test_suite() -> None:
    """Keep the verification build in a Makefile target the Linux lane runs."""
    recipe = expand_makefile_variables(
        makefile_recipe("test-package-verify"), makefile_definitions(load_makefile())
    )
    for fragment in ("publish --dry-run", "-p netsuke-build", "-D warnings"):
        assert fragment in recipe, f"test-package-verify must pass {fragment!r}"
    assert "--no-verify" not in recipe, (
        "the target exists to run the verification build; skipping it would "
        "leave the packaged crate's compilation untested"
    )
    step = named_step(
        job_steps(load_workflow(WORKFLOW_DIR / "ci.yml"), "build-test"),
        "Package verification",
    )
    assert step.get("run") == "make test-package-verify", (
        "the Linux gate must run the package verification target"
    )


@pytest.mark.parametrize(
    ("workflow_name", "job_name", "expected_condition"),
    [
        (workflow, job, condition)
        for (workflow, job), condition in COVERAGE_PRODUCERS.items()
    ],
)
def test_one_coverage_producer_per_event(
    workflow_name: str, job_name: str, expected_condition: str | None
) -> None:
    """Keep exactly one job measuring coverage for any given commit."""
    workflow = load_workflow(WORKFLOW_DIR / workflow_name)
    step = named_step(job_steps(workflow, job_name), "Test and Measure Coverage")
    assert step.get("if") == expected_condition, (
        f"{workflow_name} {job_name} must measure coverage under "
        f"{expected_condition!r}, got {step.get('if')!r}"
    )


#: The instrumented lanes' budget for one `cargo llvm-cov nextest` invocation,
#: in seconds. The shared coverage action defaults to 600, which was sized
#: against a lane that restored a `target` archive and so never paid for a cold
#: compile.
CARGO_WAIT_TIMEOUT = "1980"


@pytest.mark.parametrize(
    ("workflow_name", "job_name"), sorted(COVERAGE_PRODUCERS, key=str)
)
def test_instrumented_lanes_budget_for_a_cold_build(
    workflow_name: str, job_name: str
) -> None:
    """Require both instrumented lanes to raise the cargo watchdog.

    The shared coverage action wraps `cargo llvm-cov nextest` in a watchdog
    that defaults to 600 seconds. That budget assumed a restored `target`
    archive; this repository archives no build tree, so a cold sccache store
    leaves the whole instrumented build to do inside it. The first trunk run
    after the runner migration failed exactly there: all 2,790 tests passed,
    taking about 512 seconds at 19.42% sccache hits, and the watchdog killed
    cargo 88 seconds later during report generation.

    Held for both producers, not only the lane that failed. The merge gate
    runs the same action on pull requests and meets the same wall whenever its
    store is cold, which is the case a green trunk run would otherwise hide.
    """
    job = workflow_job(load_workflow(WORKFLOW_DIR / workflow_name), job_name)
    env = require_mapping(job.get("env"), f"{job_name} env")
    assert env.get("RUN_RUST_CARGO_WAIT_TIMEOUT") == CARGO_WAIT_TIMEOUT, (
        f"{workflow_name} {job_name} must budget "
        f"{CARGO_WAIT_TIMEOUT}s for one instrumented cargo run, got "
        f"{env.get('RUN_RUST_CARGO_WAIT_TIMEOUT')!r}"
    )
