"""Resolve the release-admission gate's configuration from the environment.

This module owns everything the gate reads *before* it runs an operation: the
required variables and diagnostics, the optional values and their defaults, and
the adapter programs and sinks the run is wired from. The two artefact path
value objects it resolves live in :mod:`destination`, beside the ``dirname(1)``
rule their creation depends on.

It is separate from :mod:`gate` because the two halves answer different
questions: this one asks what the gate was *told*, ``gate`` what it then
*does*. Keeping them apart keeps each reviewable alone: the default forms
below are Bash's, and getting one wrong changes admission behaviour silently.

Start-up is four steps rather than one, called in the order the shell refused
in. :func:`resolve_destination` and :func:`resolve_configuration` are pure;
:func:`prepare_destination` is the only step that touches a filesystem, through
the :class:`~.filesystem.FileSystem` it is handed; and
:func:`require_workflow_output` refuses the last required variable, *after* the
artefacts exist. That order is observable: the shell resolved its required
variables with ``:?``, ran one ``mkdir -p`` naming both parents, truncated both
files with ``: >``, and only then expanded ``${GITHUB_OUTPUT:?}``.

Both of Bash's default forms appear in the shell this gate replaces, and
:mod:`environment` owns them: the colon form for every path, sink, adapter, and
mode value, and the no-colon form for ``NETSUKE_RELEASE_ADMISSION_ENFORCE``
alone, so an exported empty mode is refused by the gate's own check.
"""

import dataclasses
import functools
import typing as typ
from pathlib import Path

from . import commands, environment, evidence, filesystem, policy, telemetry
from .destination import Destination, OutputPath, directory_name

if typ.TYPE_CHECKING:
    import collections.abc as cabc

#: Environment variables the gate requires, and the diagnostic each produces.
REPOSITORY_VARIABLE = "GITHUB_REPOSITORY"
REPOSITORY_DIAGNOSTIC = "GITHUB_REPOSITORY must identify the release repository"
REVISION_VARIABLE = "GITHUB_SHA"
REVISION_DIAGNOSTIC = "GITHUB_SHA must identify the release candidate revision"
RUN_ID_VARIABLE = "GITHUB_RUN_ID"
RUN_ID_DIAGNOSTIC = "GITHUB_RUN_ID must identify the workflow run being admitted"
OUTPUT_VARIABLE = "GITHUB_OUTPUT"
OUTPUT_DIAGNOSTIC = "GITHUB_OUTPUT must identify the workflow output file"

#: Environment variables the gate reads with a documented default.
TIMEOUT_VARIABLE = "NETSUKE_RELEASE_ADMISSION_OPERATION_TIMEOUT_SECONDS"
ENFORCE_VARIABLE = "NETSUKE_RELEASE_ADMISSION_ENFORCE"
METRICS_FILE_VARIABLE = "NETSUKE_RELEASE_ADMISSION_METRICS_FILE"
TRACE_FILE_VARIABLE = "NETSUKE_RELEASE_ADMISSION_TRACE_FILE"
TEMPORARY_DIRECTORY_VARIABLE = "RUNNER_TEMP"
#: The event that started the run, and the pull request head it names. The head
#: is step data supplied by this repository's workflow, never caller input: it
#: exists so a non-enforcing pull-request rehearsal can compare the run with the
#: commit the run started on, which is the pull request's head rather than the
#: synthetic merge commit ``GITHUB_SHA`` names.
EVENT_NAME_VARIABLE = "GITHUB_EVENT_NAME"
PULL_REQUEST_HEAD_VARIABLE = "NETSUKE_RELEASE_ADMISSION_PULL_REQUEST_HEAD"

#: The default artefact paths, relative to ``RUNNER_TEMP`` or the fallback.
METRICS_FILE_NAME = "netsuke-release-admission-metrics.jsonl"
TRACE_FILE_NAME = "netsuke-release-admission-traces.jsonl"
# The shell used ``${RUNNER_TEMP:-/tmp}``, so the fallback directory is part of
# the gate's contract rather than a temporary file this module invents.
DEFAULT_TEMPORARY_DIRECTORY = "/tmp"  # ruff: ignore[hardcoded-temp-file] - the documented fallback, never a temporary file.


@dataclasses.dataclass(frozen=True, slots=True)
class Configuration:
    """Hold the gate's resolved settings, with the shell's own defaults.

    ``output`` arrives later; ``tag`` and ``evidence_file`` are empty only in a
    rehearsal, which does not admit a release and therefore names neither.
    """

    repository: str
    revision: str
    run_id: str
    tag: str
    evidence_file: str
    output: str
    max_evidence_age_seconds: str
    timeout_seconds: str
    enforcement: str
    #: The event that started the run and the pull request head it names, kept
    #: verbatim. Only :mod:`run_head` decides whether either may be used.
    event_name: str
    pull_request_head: str
    #: Whether the interim block is lifted, and the producer's digest.
    producer_trusted: bool
    evidence_digest: str
    programs: commands.Programs
    sinks: telemetry.Sinks


class ConfigurationError(Exception):
    """Report a required variable that is unset or empty, or a refused path.

    The message is the diagnostic itself, so the caller prints exactly the
    sentence the shell's ``:?`` form produced and nothing derived from the
    environment. The shell printed no sentence of its own for a filesystem
    refusal -- it let ``mkdir`` or the redirection report one -- so this class
    is also what carries the one bounded diagnostic the port prints in that
    state instead of escaping as an uncaught traceback.

    :func:`resolve_configuration` raises it directly and through
    :func:`_required`, as does :func:`require_workflow_output`, and
    :func:`prepare_destination` through :func:`_refusing`.
    """


def resolve_destination(variables: cabc.Mapping[str, str]) -> Destination:
    """Resolve both artefact paths, creating nothing.

    The mapping is a parameter rather than an ambient lookup, so a test can
    observe what resolution reads without a child process.

    Returns
    -------
    Destination
        Both configured spellings and the parent each one implies.
    """
    temporary = environment.optional(
        variables, TEMPORARY_DIRECTORY_VARIABLE, DEFAULT_TEMPORARY_DIRECTORY
    )
    return Destination(
        metrics_file=OutputPath.of(
            variables, METRICS_FILE_VARIABLE, f"{temporary}/{METRICS_FILE_NAME}"
        ),
        trace_file=OutputPath.of(
            variables, TRACE_FILE_VARIABLE, f"{temporary}/{TRACE_FILE_NAME}"
        ),
    )


def resolve_configuration(
    variables: cabc.Mapping[str, str], destination: Destination
) -> Configuration:
    """Resolve the gate's settings, performing no filesystem access.

    An unset or empty ``GITHUB_REPOSITORY``, ``GITHUB_SHA`` or ``GITHUB_RUN_ID``
    is refused through :func:`_required` with the shell's own diagnostic. An
    *enforcing* run must also name a tag and an evidence file; a rehearsal may
    leave both unset, which keeps the read-only lane reachable with no override.

    ``producer_trusted`` is true only for the exact text ``true``, and
    ``evidence_digest`` is read verbatim; enforcement needs both to hold.

    ``event_name`` and ``pull_request_head`` are read verbatim, with the empty
    string as the documented default and no trimming, case folding, or other
    normalisation. :mod:`run_head` is the one place that decides whether they
    license a different expected run head, and it refuses rather than falling
    back to ``GITHUB_SHA`` when a permitted rehearsal carries no usable head.

    Returns
    -------
    Configuration
        The resolved variables, with both artefact spellings inside
        :attr:`Configuration.sinks`. :attr:`Configuration.output` is empty:
        see :func:`require_workflow_output` for why it arrives later.

    A missing or unusable input reaches the caller as a
    :class:`ConfigurationError` from :func:`_read_settings`.

    Notes
    -----
    The artefact spellings reach the sinks here and are never read again.
    """
    return _build_configuration(_read_settings(variables), variables, destination)


@dataclasses.dataclass(frozen=True, slots=True)
class _Settings:
    """Hold the environment values before they are assembled into settings.

    Reading and refusing an input is a different step from assembling the value
    the gate runs with, and each step stays short enough to read alone.
    """

    repository: str
    revision: str
    run_id: str
    tag: str
    evidence_file: str
    enforcement: str
    max_evidence_age_seconds: str
    timeout_seconds: str
    event_name: str
    pull_request_head: str
    producer_trusted: bool
    evidence_digest: str


def _read_settings(variables: cabc.Mapping[str, str]) -> _Settings:
    """Read the environment the gate was told, refusing an unusable value.

    Required variables are resolved first, and the artefacts are created after
    this step, because that is the order the shell refused them in and the
    contract tests pin each refusal's position.

    Returns
    -------
    _Settings
        The values read from the environment.

    Raises
    ------
    ConfigurationError
        If a required variable is absent or empty, or if an enforcing run
        leaves the tag or the evidence file unset.
    """
    repository = _required(variables, REPOSITORY_VARIABLE, REPOSITORY_DIAGNOSTIC)
    revision = _required(variables, REVISION_VARIABLE, REVISION_DIAGNOSTIC)
    run_id = _required(variables, RUN_ID_VARIABLE, RUN_ID_DIAGNOSTIC)
    enforcement = environment.defaulted_only_when_unset(
        variables, ENFORCE_VARIABLE, policy.ADMISSION_OBSERVATION_MODE
    )
    tag = environment.optional(variables, evidence.TAG_VARIABLE, "")
    evidence_file = environment.optional(variables, evidence.EVIDENCE_FILE_VARIABLE, "")
    # An enforcing run must name its tag and evidence; a rehearsal, neither.
    refusing = enforcement == policy.ADMISSION_ENFORCEMENT_MODE
    if refusing and not tag:
        raise ConfigurationError(evidence.TAG_DIAGNOSTIC)
    if refusing and not evidence_file:
        raise ConfigurationError(evidence.EVIDENCE_FILE_DIAGNOSTIC)
    return _Settings(
        repository=repository,
        revision=revision,
        run_id=run_id,
        tag=tag,
        evidence_file=evidence_file,
        enforcement=enforcement,
        max_evidence_age_seconds=environment.optional(
            variables,
            evidence.MAX_AGE_VARIABLE,
            str(evidence.DEFAULT_EVIDENCE_MAX_AGE_SECONDS),
        ),
        timeout_seconds=environment.optional(
            variables, TIMEOUT_VARIABLE, str(policy.DEFAULT_OPERATION_TIMEOUT_SECONDS)
        ),
        event_name=environment.optional(variables, EVENT_NAME_VARIABLE, ""),
        pull_request_head=environment.optional(
            variables, PULL_REQUEST_HEAD_VARIABLE, ""
        ),
        producer_trusted=environment.is_exactly_true(
            variables, evidence.PRODUCER_TRUST_VARIABLE
        ),
        evidence_digest=environment.optional(
            variables, evidence.EVIDENCE_DIGEST_VARIABLE, ""
        ),
    )


def _build_configuration(
    settings: _Settings,
    variables: cabc.Mapping[str, str],
    destination: Destination,
) -> Configuration:
    """Assemble the resolved settings into the value the gate runs with.

    Returns
    -------
    Configuration
        The settings, with the adapter programs and sinks the run is wired from
        and both artefact spellings inside its sinks.
    """
    return Configuration(
        repository=settings.repository,
        revision=settings.revision,
        run_id=settings.run_id,
        tag=settings.tag,
        evidence_file=settings.evidence_file,
        output="",
        max_evidence_age_seconds=settings.max_evidence_age_seconds,
        timeout_seconds=settings.timeout_seconds,
        enforcement=settings.enforcement,
        event_name=settings.event_name,
        pull_request_head=settings.pull_request_head,
        producer_trusted=settings.producer_trusted,
        evidence_digest=settings.evidence_digest,
        programs=commands.Programs.from_environment(variables),
        sinks=telemetry.Sinks(
            metrics_file=destination.metrics_file.configured,
            trace_file=destination.trace_file.configured,
            metrics_sink=_adapter(variables, commands.METRICS_SINK_VARIABLE),
            output_sink=_adapter(variables, commands.OUTPUT_SINK_VARIABLE),
            trace_sink=_adapter(variables, commands.TRACE_SINK_VARIABLE),
        ),
    )


def _adapter(variables: cabc.Mapping[str, str], variable: str) -> str:
    """Return a sink adapter's configured name, empty when unset."""
    return environment.optional(variables, variable, "")


def prepare_destination(
    sinks: telemetry.Sinks, file_system: filesystem.FileSystem
) -> None:
    """Create both artefact parents, then truncate both files.

    The bindings are read from *sinks* because that is where the configured
    spellings already live: resolution reads the environment once, so
    initialization and the workflow outputs cannot disagree about which file a
    run wrote.

    *file_system* is required rather than defaulted: an initializer that looked
    one up could only be shown to work by a real refusal, and the choice of
    filesystem would sit inside the effect rather than in the caller that owns
    the outcome. Either effect the operating system refuses reaches the caller
    as a :class:`ConfigurationError` from :func:`_refusing`, whose message
    names the configured spelling and keeps the system's own reason.

    Notes
    -----
    The two passes are the shell's, and the order is observable: ``mkdir -p``
    named *both* parents before either file was truncated, so a refused trace
    parent left a previous run's metrics file intact.
    """
    for target in sinks.bindings():
        _refusing(
            "release-admission could not create the directory for",
            target,
            functools.partial(file_system.make_parent, Path(directory_name(target))),
        )
    for target in sinks.bindings():
        _refusing(
            "release-admission could not create",
            target,
            functools.partial(file_system.truncate, target),
        )


def require_workflow_output(variables: cabc.Mapping[str, str]) -> str:
    """Return ``GITHUB_OUTPUT``, refusing an unset or empty value.

    An unset or empty variable is refused with the diagnostic itself, so the
    caller prints the shell's own sentence and nothing derived from the
    environment.

    Returns
    -------
    str
        The configured workflow-output file.

    Notes
    -----
    This is the last refusal the shell made, *after* both artefact files
    existed: a run that dies here already has both files present and empty.
    """
    return _required(variables, OUTPUT_VARIABLE, OUTPUT_DIAGNOSTIC)


def _required(variables: cabc.Mapping[str, str], variable: str, diagnostic: str) -> str:
    """Return a required variable, refusing an unset or empty value."""
    value = variables.get(variable)
    if not value:
        raise ConfigurationError(diagnostic)
    return value


def _refusing(lead: str, target: str, operation: cabc.Callable[[], None]) -> None:
    """Perform one filesystem operation on *target*, refusing a rejection.

    ``mkdir`` and the redirection each reported their own sentence, and both
    reach the caller as one bounded diagnostic, keeping the system's text
    through :func:`_reason` so the operator still reads *why* the path was
    refused.

    Raises
    ------
    ConfigurationError
        When the operating system refuses the operation.
    """
    try:
        operation()
    except OSError as error:
        msg = f"{lead} {target}: {_reason(error)}"
        raise ConfigurationError(msg) from error


def _reason(error: OSError) -> str:
    """Render one operating-system refusal as a short reason.

    The shell printed the operating system's own sentence, so this carries its
    text whenever the system supplied one, and the class name otherwise.

    Returns
    -------
    str
        The system's own description, or the error's class name without one.
    """
    return error.strerror or error.__class__.__name__
