"""Contract tests for the mutation-testing caller workflow.

The executable logic lives in the ``leynos/shared-actions`` reusable
workflow, which carries its own unit and integration tests; netsuke's
caller is declarative configuration. These tests parse the caller through
the shared workflow loader and pin the contract it must uphold, so drift
(repointing the reference at a branch, widening permissions, dropping the
feature args or the mold provisioning, or assigning a compiler-flag
variable) fails CI on the pull request rather than surfacing in a scheduled
or manual run.

The values of ``exclude-globs`` are deliberately not pinned here. The lane's
selection is observed where it has an effect: ``make test-mutation-selection``
feeds the caller's own arguments to the pinned cargo-mutants and checks
fourteen designated implementations in ``src/ir/graph/mod.rs``. That contract
covers those fourteen, not the whole exclusion policy: an exclusion naming
some other file is not detected here. This test checks the shape of each
entry — one literal, repository-relative ``.rs`` path — and nothing more.
The replacement is narrower than the whole-set assertion it removed; #1240
tracks the lost coverage.

The mixed production/Kani file is why the values cannot be pinned as a
whole-file set: ``exclude-globs`` is path-scoped, so excluding
``src/ir/graph/mod.rs`` would take its ``cfg(not(kani))`` counterparts with
it. Its proof-only implementations carry item-level ``#[mutants::skip]``
attributes instead. See issue #1038 and ``docs/developers-guide.md``.

The caller's reusable workflow must be pinned to a full commit SHA;
Dependabot owns the value, so only the shape is asserted.

Two inputs provision the build toolchain rather than the mutation run, and
they are asserted as a pair. ``install-mold`` asks the shared ``setup-rust``
action to put the pinned mold on ``PATH``, which ``check-build-tools``
requires before any build target runs. ``setup-commands`` re-runs that
preflight inside the worker, so a missing, unrunnable, or wrong-version mold
says so before the baseline compiles rather than failing later as an opaque
linker error. A linker installed on another CI job provisions that job's
worker, not this one.

The two assertions are independent of each other and of the version.
``install-mold`` is the *string* ``"true"`` because the shared workflow
declares it ``type: string``; no mold version is passed, because the
repository's pin lives in ``tools/mold/VERSION`` and the preflight reads it.

Run via ``make test-workflow-contracts``.
"""

import copy

from mutation_caller_support import mutation_with_block, require_str
from workflow_loading import (
    MUTATION_TESTING_WORKFLOW_PATH,
    load_workflow,
    require_mapping,
)

EXPECTED_USES_PATH = "leynos/shared-actions/.github/workflows/mutation-cargo.yml"

#: The shared workflow input carrying the lane's ``--exclude`` globs.
#:
#: Its *value* is deliberately not pinned here. Listing the exclusions would
#: compare configuration against a copy of itself. What the lane actually
#: excludes is observed instead: `make test-mutation-selection` feeds these
#: inputs to the pinned cargo-mutants and fails when the inventory loses one of
#: the fourteen designated implementations the ordinary lane must keep
#: mutating. It does not observe the whole exclusion policy; see issue #1240.
EXCLUDE_GLOBS_INPUT = "exclude-globs"

#: The shared workflow input that installs the pinned linker.
INSTALL_MOLD_INPUT = "install-mold"

#: The shared workflow input that runs caller commands before cargo-mutants.
SETUP_COMMANDS_INPUT = "setup-commands"

#: The repository target that verifies every build-tool pin.
BUILD_TOOLS_TARGET = "make check-build-tools"

#: The flag names the setup commands print for the run log.
FLAG_VARIABLES = ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")


# Both variables are printed because Cargo gives `CARGO_ENCODED_RUSTFLAGS`
# precedence and falls back to `RUSTFLAGS` only when the encoded form is unset,
# so a run where just one is set is visible in the log. An unset variable is
# not an error: the shared workflow's guide documents that `setup-rust` may
# leave `RUSTFLAGS` such that the project's own Cargo configuration decides the
# linker.
def _flag_report_lines() -> str:
    """Return one setup command per linker-flag variable, for the run log."""
    return "".join(
        f'printf "{name}=%s\\n" "${{{name}-<unset>}}"\n' for name in FLAG_VARIABLES
    )


#: The caller configuration other than the observed exclusion value; assert
#: the rest of the block so an added or dropped input fails loudly.
EXPECTED_WITH = {
    "extra-args": "--all-features",
    INSTALL_MOLD_INPUT: "true",
    SETUP_COMMANDS_INPUT: BUILD_TOOLS_TARGET + "\n" + _flag_report_lines(),
}


def _triggers(workflow: dict[str, object]) -> dict[str, object]:
    """Return the workflow's ``on:`` mapping."""
    return require_mapping(workflow.get("on"), "the workflow on mapping")


def _mutation_job(workflow: dict[str, object]) -> dict[str, object]:
    """Return the single calling job."""
    jobs = require_mapping(workflow.get("jobs"), "the workflow jobs mapping")
    assert jobs, "the workflow must declare at least one job"
    assert list(jobs) == ["mutation"], (
        f"expected a single job named 'mutation', found {sorted(jobs)}"
    )
    return require_mapping(jobs["mutation"], "jobs.mutation")


def test_uses_reference_is_pinned_to_a_commit_sha() -> None:
    """The job must call mutation-cargo.yml, pinned to a full commit SHA.

    Dependabot owns the SHA value, so this asserts the shape of the pin
    (the correct reusable-workflow path, at a 40-character lowercase hex
    commit SHA) rather than a specific commit.
    """
    uses = _mutation_job(load_workflow(MUTATION_TESTING_WORKFLOW_PATH)).get("uses")
    assert isinstance(uses, str), f"jobs.mutation.uses must be a string, got {uses!r}"
    path, _, ref = uses.partition("@")
    assert path == EXPECTED_USES_PATH, (
        f"jobs.mutation.uses must reference mutation-cargo.yml, got {path!r}"
    )
    assert len(ref) == 40, (
        f"jobs.mutation.uses must pin a full 40-character commit SHA, "
        f"not a branch or tag: {ref!r}"
    )
    assert all(c in "0123456789abcdef" for c in ref), (
        f"jobs.mutation.uses must pin a lowercase hex commit SHA, "
        f"not a branch or tag: {ref!r}"
    )


def test_job_permissions_are_exactly_least_privilege() -> None:
    """The job grants contents: read and id-token: write, nothing broader."""
    permissions = _mutation_job(load_workflow(MUTATION_TESTING_WORKFLOW_PATH)).get(
        "permissions"
    )
    assert permissions == {"contents": "read", "id-token": "write"}, (
        "jobs.mutation.permissions must be exactly "
        f"{{'contents': 'read', 'id-token': 'write'}}, got {permissions!r}"
    )


def test_workflow_default_permissions_are_empty() -> None:
    """The workflow-level default token scope is empty."""
    workflow = load_workflow(MUTATION_TESTING_WORKFLOW_PATH)
    assert workflow.get("permissions") == {}, (
        f"top-level permissions must be an empty mapping, got "
        f"{workflow.get('permissions')!r}"
    )


def test_concurrency_serializes_per_ref_without_cancelling() -> None:
    """Runs queue per ref instead of cancelling one another."""
    concurrency = require_mapping(
        load_workflow(MUTATION_TESTING_WORKFLOW_PATH).get("concurrency"),
        "the workflow concurrency mapping",
    )
    assert concurrency.get("group") == "mutation-testing-${{ github.ref }}", (
        f"concurrency.group must key on the triggering ref, got "
        f"{concurrency.get('group')!r}"
    )
    assert concurrency.get("cancel-in-progress") is False, (
        f"concurrency.cancel-in-progress must be false, got "
        f"{concurrency.get('cancel-in-progress')!r}"
    )


def test_triggers_keep_schedule_and_plain_dispatch() -> None:
    """The daily schedule stays; dispatch has no legacy branch input."""
    triggers = _triggers(load_workflow(MUTATION_TESTING_WORKFLOW_PATH))
    schedule = triggers.get("schedule")
    assert schedule == [{"cron": "5 3 * * *"}], (
        f"on.schedule must be the daily 03:05 UTC cron, got {schedule!r}"
    )
    assert "workflow_dispatch" in triggers, "on.workflow_dispatch is missing"
    # A bodiless ``workflow_dispatch:`` parses as ``None``, which is a valid
    # trigger declaring no inputs; only a mapping can carry an input table.
    inputs: dict[str, object] = {}
    match triggers.get("workflow_dispatch"):
        case {"inputs": dict() as declared}:
            inputs = declared
    assert "branch" not in inputs, (
        "on.workflow_dispatch must not declare a branch input; the Actions "
        "run-workflow control selects the ref"
    )


def _flag_override_problems(workflow: dict[str, object]) -> list[str]:
    """Return every place the caller sets a compiler-flag variable.

    Invariant I1 of the ExecPlan forbids the caller from setting
    ``RUSTFLAGS`` or ``CARGO_ENCODED_RUSTFLAGS`` anywhere, because Cargo takes
    an assigned ``RUSTFLAGS`` over every ``rustflags`` table in
    ``.cargo/config.toml``: an ``env:`` block here would silently displace the
    project configuration the build standard is defined by. The whole-workflow
    walk is deliberate — the prohibition is on *any* scope, so a future job,
    step, or reusable-workflow argument cannot introduce the override in a
    corner this test never looks at.

    Kept separate from the assertion itself so a seeded edit can be checked
    against the same predicate: that is the negative control the ExecPlan
    promises, and it cannot be run by re-reading only the file on disk.

    Returns
    -------
    list[str]
        One entry per offending key, naming the dotted path and the variable,
        or an empty list when the caller satisfies the invariant. An empty
        result is the passing outcome, so the caller asserts on truthiness
        rather than on a sentinel.
    """
    found: list[str] = []

    def walk(node: object, path: str) -> None:
        """Record each flag-variable key under ``node``, recursing into children."""
        match node:
            case dict():
                for key, child in node.items():
                    child_path = f"{path}.{key}"
                    if key in FLAG_VARIABLES:
                        found.append(f"{child_path} (a {key} key)")
                    walk(child, child_path)
            case list():
                for index, child in enumerate(node):
                    walk(child, f"{path}[{index}]")

    walk(workflow, "workflow")
    return found


def test_no_compiler_flag_variable_is_set_anywhere_in_the_caller() -> None:
    """The caller never assigns a compiler-flag variable, at any scope.

    ``setup-rust`` already exports ``RUSTFLAGS`` in the worker, and Cargo
    prefers an assigned ``RUSTFLAGS`` over the ``rustflags`` table in
    ``.cargo/config.toml``. Setting it here — to "help" with the linker, or to
    override anything else — would displace the build standard rather than
    configure it, so the prohibition is asserted over the whole parsed
    workflow and not only over the job's ``with:`` block. Printing the
    variables in ``setup-commands`` is unaffected: a ``printf`` reads them, it
    does not assign them.
    """
    problems = _flag_override_problems(load_workflow(MUTATION_TESTING_WORKFLOW_PATH))
    assert not problems, (
        "the caller must not set a compiler-flag variable anywhere, because "
        "Cargo takes an assigned RUSTFLAGS over the project's rustflags table; "
        f"found {problems}"
    )


def test_flag_guard_rejects_a_seeded_override() -> None:
    """The I1 guard fails on a caller that sets ``RUSTFLAGS``.

    This is the ExecPlan's promised negative control, kept as a test rather
    than a one-off manual edit so it stays runnable: a guard that cannot fail
    on the defect it names is not a guard. The fixture mirrors the shape the
    real caller could grow — an ``env:`` block on the calling job — and the
    control would also catch it at workflow, step, or argument scope.
    """
    workflow = load_workflow(MUTATION_TESTING_WORKFLOW_PATH)
    seeded = copy.deepcopy(workflow)
    job = require_mapping(
        require_mapping(seeded.get("jobs"), "jobs")["mutation"], "jobs.mutation"
    )
    job["env"] = {"RUSTFLAGS": "-D warnings"}

    assert _flag_override_problems(seeded), (
        "the I1 guard must reject a caller that seeds an env.RUSTFLAGS "
        "override; it accepted one"
    )
    assert not _flag_override_problems(workflow), (
        "the unmodified caller must satisfy the I1 guard"
    )


def test_with_block_carries_the_caller_configuration() -> None:
    """The caller passes exactly the documented configuration.

    The exclusion list and the pinned cargo-mutants version are excluded from
    this comparison on purpose. The former is observed by the selection run;
    the latter is checked by the support helper. Every other input is pinned
    exactly, so an added or dropped one fails.
    """
    with_block = dict(mutation_with_block())
    with_block.pop(EXCLUDE_GLOBS_INPUT, None)
    with_block.pop("cargo-mutants-version", None)
    assert with_block == EXPECTED_WITH, (
        "jobs.mutation.with must be exactly the documented configuration "
        "(--all-features to match the CI baseline, install-mold so the worker "
        "has the pinned linker the check-build-tools preflight requires, and "
        "setup-commands to run that preflight before the baseline); expected "
        f"{EXPECTED_WITH!r}, got {with_block!r}"
    )


def test_exclude_globs_names_individual_source_files() -> None:
    """The lane declares each exclusion as one named Rust file.

    Two checks, both about shape rather than about which paths are right.

    A wildcard or a bare directory would exclude a set the caller never
    enumerated: ``src/stdlib/**/*.rs`` would remove ordinary production code
    from the lane, and no other assertion would notice, because the selection
    run pins fourteen designated implementations rather than the whole
    inventory. A selector with no path separator is equally broad, though it
    does not look it: cargo-mutants expands it to ``**/<name>``, so ``mod.rs``
    would exclude every ``mod.rs`` in the tree. Requiring one literal,
    repository-relative ``.rs`` path per entry keeps the exclusion as narrow as
    the reader can see.

    Which files those are is still a judgement: the selection run catches an
    exclusion only when it touches one of the fourteen designated
    implementations, so excluding some other file by name would not be caught
    here. The lost whole-set assertion is recorded in the pull request, and
    issue #1240 tracks the wider behavioural guarantee: evidence that the
    effective exclusions suppress no ordinary mutation opportunity elsewhere.
    That evidence must come from cargo-mutants' selection, not from asserting
    ``#[cfg(kani)]`` on the excluded files; a source-content check would
    recreate the cfg evaluator this branch removed.
    """
    value = require_str(
        mutation_with_block().get(EXCLUDE_GLOBS_INPUT),
        f"jobs.mutation.with.{EXCLUDE_GLOBS_INPUT}",
    )
    globs = [glob.strip() for glob in value.split(",") if glob.strip()]
    assert globs, (
        f"jobs.mutation.with.{EXCLUDE_GLOBS_INPUT} must name at least one "
        f"path; got {value!r}"
    )
    for glob in globs:
        assert not any(char in glob for char in "*?["), (
            "an exclusion must name one literal file, not a wildcard set: a "
            f"pattern removes files the caller never enumerated; got {glob!r}"
        )
        assert glob.endswith(".rs"), (
            "an exclusion must name a Rust source file rather than a "
            f"directory; got {glob!r}"
        )
        assert "/" in glob, (
            "an exclusion must be a repository-relative path. cargo-mutants "
            "expands a selector with no separator to `**/<name>`, so a bare "
            f"basename would exclude every file of that name; got {glob!r}"
        )


def test_install_mold_is_enabled_in_the_type_the_shared_workflow_declares() -> None:
    """Mold provisioning is enabled, as the string the input's type requires.

    The shared workflow declares ``install-mold`` with ``type: string``. A
    bare YAML ``true`` would parse to the boolean ``True`` and the call
    would be rejected, so the value's type is asserted and not just its
    truthiness.
    """
    value = require_str(
        mutation_with_block().get(INSTALL_MOLD_INPUT),
        f"jobs.mutation.with.{INSTALL_MOLD_INPUT}",
        "; the shared workflow declares it type: string, and a YAML boolean "
        "would be rejected at workflow-call time",
    )
    assert value == "true", (
        f"jobs.mutation.with.{INSTALL_MOLD_INPUT} must enable the pinned "
        f"mold install, got {value!r}"
    )


def test_setup_commands_verify_the_build_tool_pins_before_the_baseline() -> None:
    """The worker re-runs the repository preflight, then prints the flags.

    Asserting the preflight rather than a bare version string ties the
    caller to the repository's own definition of "the pinned toolchain is
    present": ``check-build-tools`` reads ``tools/mold/VERSION`` itself, so
    a mold bump cannot leave this caller asserting a stale number. The
    printed variables are what the run log carries for the open question
    about which flag source selects the linker.
    """
    value = require_str(
        mutation_with_block().get(SETUP_COMMANDS_INPUT),
        f"jobs.mutation.with.{SETUP_COMMANDS_INPUT}",
    )
    assert BUILD_TOOLS_TARGET in value, (
        f"jobs.mutation.with.{SETUP_COMMANDS_INPUT} must run "
        f"{BUILD_TOOLS_TARGET!r} so a missing or drifted tool stops the run "
        f"before the baseline compiles; got {value!r}"
    )
    for name in FLAG_VARIABLES:
        assert name in value, (
            f"jobs.mutation.with.{SETUP_COMMANDS_INPUT} must report {name} "
            f"in the run log; got {value!r}"
        )
