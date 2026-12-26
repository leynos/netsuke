"""Define fixed collector vocabularies, serialization shapes, and validation.

Only the offline collector and its log adapter own these records. They are not
application interfaces, and they must never carry arbitrary log or error text.
"""

import re
import typing as typ

RUNNER_LABELS = frozenset({
    "ubuntu-latest",
    "windows-latest",
    "macos-latest",
    "self-hosted",
    "Linux",
    "X64",
    "ARM64",
    "Windows",
    "macOS",
})
UBICLOUD_SHAPE = re.compile(r"ubicloud-[a-z0-9]+-\d{1,2}-(?:[a-z0-9]+-)+\d{4}")
OUTCOMES = frozenset({
    "success",
    "failure",
    "cancelled",
    "skipped",
    "timed_out",
    "neutral",
    "action_required",
    "stale",
})
PHASES = {
    "Restore gate caches": "cache_restore",
    "Generate coverage": "coverage_combined",
    "Test and Measure Coverage": "coverage_combined",
    "Test with coverage": "coverage_combined",
    "Show sccache statistics": "compiler_cache_observation",
    "Report peak resource use": "resource_observation",
    "Save gate caches": "cache_save",
    "Validate coverage artefact": "coverage_validation",
    "Upload coverage data to CodeScene": "codescene_upload",
}


def is_runner_label(label: object) -> bool:
    """Recognize collector runner labels; ``is_runner_label(None)`` is false."""
    match label:
        case str() as runner_label if (
            runner_label in RUNNER_LABELS or UBICLOUD_SHAPE.fullmatch(runner_label)
        ):
            return True
        case _:
            return False


INVENTORY_FIELDS: typ.Final[dict[str, tuple[str, ...]]] = {
    "profiles": (
        "raw_count",
        "raw_bytes",
        "profdata_bytes",
        "object_count",
        "merge_seconds",
        "export_seconds",
    ),
    "resources": ("peak_rss_mib", "cpu_seconds", "io_bytes"),
    "nested_cargo": (
        "invocations",
        "fresh_artifacts",
        "rebuilt_artifacts",
        "lock_wait_seconds",
        "exclusive_tail_seconds",
    ),
}


def validate_identities(identities: list[object]) -> None:
    """Require positive integer identities at the offline API boundary.

    For example, ``validate_identities([True])`` raises ``TypeError``.

    Parameters
    ----------
    identities
        Values that must each be a positive integer; booleans are rejected.

    Raises
    ------
    TypeError
        If an identity is not an integer or is a boolean.
    ValueError
        If an integer identity is not positive.
    """
    for value in identities:
        match value:
            case bool():
                message = "invalid integer identity"
                raise TypeError(message)
            case int() if value <= 0:
                message = "invalid positive identity"
                raise ValueError(message)
            case int():
                continue
            case _:
                message = "invalid integer identity"
                raise TypeError(message)


def normalize_step_number(value: object) -> int | None:
    """Normalize a step number; booleans and negative values return ``None``.

    Parameters
    ----------
    value
        Raw ``number`` field from a saved GitHub step record.

    Returns
    -------
    int | None
        The non-negative integer value, or ``None`` for booleans, negative
        numbers, and values of another type.
    """
    match value:
        case bool():
            return None
        case int() if value >= 0:
            return value
        case _:
            return None


class CacheEvidence(typ.TypedDict):
    """Describe observed archive identity without inferring warmth."""

    requested_key: str | None
    matched_key: str | None
    state: str
    archive_bytes: int | None


class TestEvidence(typ.TypedDict):
    """Retain a separately identifiable native test outcome."""

    identity: str
    outcome: str
    seconds: float | None
    ended_at: str | None


class NextestEvidence(typ.TypedDict):
    """Keep wall time separate from overlapping individual test durations."""

    seconds: float | None
    selected_count: int | None
    discovered_count: int | None
    executed_count: int | None
    skipped_count: int | None
    outcomes: dict[str, int] | None
    tests: list[TestEvidence]
    identity_inventory_complete: bool
    executed_identity_inventory_complete: bool
    retries: int | None


class DoctestSection(typ.TypedDict):
    """Bind counters to one observed native documentation-test target."""

    target: str
    started_at: str | None
    ended_at: str | None
    counts: dict[str, int]


class DoctestEvidence(typ.TypedDict):
    """Record doctest counts without including nested test harness output."""

    counts: dict[str, int] | None
    sections: list[DoctestSection]


class LogEvidence(typ.TypedDict):
    """Hold fixed evidence fields; null denotes unavailable measurements.

    ``group_scope_exceeded`` is true when the log nested its groups too deeply
    to follow, so runner image fields may be missing because parsing stopped.
    """

    versions: dict[str, str | None]
    runner: dict[str, str | int | None]
    environment: dict[str, str]
    coverage_environment: dict[str, str]
    coverage_selection: dict[str, bool | None]
    action_pins: dict[str, str]
    tested_merge_sha: str | None
    caches: dict[str, CacheEvidence]
    sccache: dict[str, int | None]
    nextest: NextestEvidence
    doctests: DoctestEvidence
    resources: dict[str, int | float | None]
    native_phases: list[dict[str, str | None]]
    build_profile_durations: list[dict[str, str | float | None]]
    nested_cargo: dict[str, int | float | None]
    profiles: dict[str, int | float | None]
    coverage: dict[str, float | str | None]
    group_scope_exceeded: bool


class AttemptCost(typ.TypedDict, total=False):
    """Describe aggregate attempt consumption and explicitly unknown billing."""

    attempt_runner_seconds: float | None
    attempt_observed_runner_seconds: float
    attempt_unknown_duration_jobs: int
    attempt_ubicloud_runner_seconds: float | None
    attempt_ubicloud_seconds_by_shape: dict[str, float | None]
    cost_basis: str
    billing_consumption: None
    storage_transfer_bytes: int | None


class JobRecord(AttemptCost):
    """Serialize one job without mixing source and execution provenance."""

    schema: int
    run_id: int
    job_id: int
    run_attempt: int
    run_url: str
    job_url: str
    event: str
    source_sha: str | None
    tested_merge_sha: str | None
    variant: str
    relevant_diff: str | None
    comparison: str
    cohort: str
    runner_labels: list[str]
    attempt_outcome: str
    outcome: str
    started_at: str | None
    completed_at: str | None
    whole_job_seconds: float | None
    attempt_start_to_job_start_seconds: float | None
    queue_and_provisioning_seconds: float | None
    steps: list[dict[str, object]]
    evidence: LogEvidence
    log_available: bool
    telemetry_available: bool


class CollectorInputs(typ.TypedDict, total=False):
    """Describe optional per-job evidence maps and a fixed experiment label."""

    logs: dict[str, str]
    inventories: dict[str, object]
    variant: str


def empty_evidence() -> LogEvidence:
    """Create unknown fields; for example, ``tested_merge_sha`` is ``None``.

    Returns
    -------
    LogEvidence
        A fresh mapping in which every unobserved measurement is ``None``.
    """
    return {
        "versions": _empty_versions(),
        "runner": _empty_runner(),
        "environment": {},
        "coverage_environment": {},
        "coverage_selection": dict.fromkeys((
            "workspace",
            "all_targets",
            "all_features",
            "doctests",
        )),
        "action_pins": {},
        "tested_merge_sha": None,
        "caches": _empty_caches(),
        "sccache": _empty_sccache(),
        "nextest": _empty_nextest(),
        "doctests": {"counts": None, "sections": []},
        "resources": _empty_resources(),
        "native_phases": [],
        "build_profile_durations": [],
        "nested_cargo": _empty_nested_cargo(),
        "profiles": _empty_profiles(),
        "coverage": dict.fromkeys((
            "current_percent",
            "baseline_percent",
            "covered_lines",
            "total_lines",
            "detailed_report_sha256",
        )),
        "group_scope_exceeded": False,
    }


def _empty_versions() -> dict[str, str | None]:
    """Create unknown tool versions for one log observation."""
    return _unknown_fields((
        "rustc",
        "cargo",
        "llvm",
        "nextest",
        "cargo_llvm_cov",
        "sccache",
    ))


def _empty_runner() -> dict[str, str | int | None]:
    """Create unknown runner image and capacity fields."""
    return _unknown_fields((
        "image",
        "image_version",
        "architecture",
        "cpu_model",
        "memory_capacity_mib",
    ))


def _empty_caches() -> dict[str, CacheEvidence]:
    """Create cache records whose restore state has not been observed."""
    return {
        key: {
            "requested_key": None,
            "matched_key": None,
            "state": "unknown",
            "archive_bytes": None,
        }
        for key in ("registry", "tools", "whitaker")
    }


def _empty_sccache() -> dict[str, int | None]:
    """Create unknown compiler-cache counters."""
    return _unknown_fields((
        "hits",
        "misses",
        "compile_requests",
        "compilations",
        "compile_fails",
        "requests_not_cacheable",
    ))


def _empty_nextest() -> NextestEvidence:
    """Create a Nextest record before its log markers are available."""
    return {
        "seconds": None,
        "selected_count": None,
        "discovered_count": None,
        "executed_count": None,
        "skipped_count": None,
        "outcomes": None,
        "tests": [],
        "identity_inventory_complete": False,
        "executed_identity_inventory_complete": False,
        "retries": None,
    }


def _empty_resources() -> dict[str, int | float | None]:
    """Create unknown host-resource measurements."""
    return _unknown_fields((
        "system_used_peak_mib",
        "vcpus",
        "disk_used_peak_mib",
        "disk_least_free_mib",
        *INVENTORY_FIELDS["resources"],
    ))


def _empty_nested_cargo() -> dict[str, int | float | None]:
    """Create unknown nested-Cargo measurements."""
    return _unknown_fields(INVENTORY_FIELDS["nested_cargo"])


def _empty_profiles() -> dict[str, int | float | None]:
    """Create unknown coverage-profile measurements."""
    return _unknown_fields(INVENTORY_FIELDS["profiles"])


def _unknown_fields[T](fields: tuple[str, ...]) -> dict[str, T | None]:
    """Create named measurements with no observed values yet."""
    return typ.cast("dict[str, T | None]", dict.fromkeys(fields))
