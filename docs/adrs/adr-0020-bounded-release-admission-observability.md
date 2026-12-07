# Architectural decision record (ADR) 0020: Bounded release-admission observability

## Status

Accepted.

## Date

2026-09-01

## Context and problem statement

The release-admission canary scaffold makes GitHub API requests and Git fetches
before the release workflow can publish artefacts. A failed request, fetch, or
evidence check is recorded for operator review, but the current scaffold is
non-blocking: publication will become conditional only when a real RFC 0005
evidence producer is connected. Operators need to distinguish the failed
operation and its latency without turning revisions, run IDs, paths, URLs, or
workflow content into metric dimensions.

The gate is a short-lived process rather than a service with a scrape endpoint.
Its observability therefore needs a durable hand-off to the workflow run, with
a small and reviewable contract that tests can validate independently of a
metrics backend.

## Decision

The release-admission script emits exactly three metrics as JSON Lines (JSONL):

- `netsuke_release_admission_gate_total` is a counter for the final gate
  outcome. Its labels are `outcome=success|failure|unknown` and
  `error_category=none|api_error|fetch_error|stale_evidence|missing_evidence|`
  `mismatch|timeout|unknown`.
- `netsuke_release_admission_operation_total` is a counter emitted once after
  each fixed GitHub API request or Git fetch operation. Its labels are
  `canary=history_scan|release_candidate|none`,
  `operation=resolve_tag_commit|fetch_candidate_revision|fetch_workflow_run|`
  `check_scan_freshness|verify_evidence`, `outcome=success|failure|unknown`, and
  `error_category=none|api_error|fetch_error|stale_evidence|missing_evidence|`
  `mismatch|timeout|unknown`.
- `netsuke_release_admission_operation_duration_seconds` is a histogram
  emitted once after each fixed operation. It has only the label
  `operation=resolve_tag_commit|fetch_candidate_revision|fetch_workflow_run|`
  `check_scan_freshness|verify_evidence`.

The script validates every metric name and label against this closed vocabulary
before writing one JSONL record. `none` is used for `error_category` on a
successful operation or gate. A failed operation is classified as one of
`api_error`, `fetch_error`, `stale_evidence`, `missing_evidence`, `mismatch`, or
`timeout`; an unclassified failure fails closed as `outcome=unknown` and
`error_category=unknown`. Missing or stale admission evidence remains a gate
failure and cannot be converted into a successful result by telemetry.

Operation counters and duration observations are emitted at the end of each
fixed operation boundary. The gate counter is emitted at the gate's final
success or failure boundary, including the error category selected for an early
failure. No revision, run ID, path, URL, workflow content, or other
identifier-derived value may be a label. Duration values are observations only
and carry no operation-specific identifiers beyond the fixed operation name.

Each operation has a 30-second timeout by default. Set
`NETSUKE_RELEASE_ADMISSION_OPERATION_TIMEOUT_SECONDS` only to an integer from 1
through 300 seconds, inclusive. An operation that reaches its timeout emits
`outcome=failure` with `error_category=timeout`; invalid timeout configuration
fails closed as `outcome=failure` with `error_category=unknown`.

The workflow writes JSONL to the configured runner temporary metrics path
(`NETSUKE_RELEASE_ADMISSION_METRICS_FILE`, currently
`${runner.temp}/release-admission-metrics.jsonl`), uploads the completed file
as the `release-admission-metrics` workflow artefact, and appends a concise
gate outcome line to `GITHUB_STEP_SUMMARY`. GitHub Actions' configured workflow
or repository artefact-retention policy governs how long the JSONL artefact is
available. This contract does not define or imply a Prometheus, OTLP, or statsd
endpoint.

The gate keeps its fallible boundaries behind explicit adapters:
`NETSUKE_RELEASE_ADMISSION_GH_ADAPTER` for GitHub API requests,
`NETSUKE_RELEASE_ADMISSION_GIT_ADAPTER` for Git fetches,
`NETSUKE_RELEASE_ADMISSION_CLOCK_ADAPTER` for monotonic clock readings,
`NETSUKE_RELEASE_ADMISSION_METRICS_SINK` for metric records,
`NETSUKE_RELEASE_ADMISSION_OUTPUT_SINK` for `GITHUB_OUTPUT`, and
`NETSUKE_RELEASE_ADMISSION_TRACE_SINK` for trace records. The defaults are `gh`,
`git`, `python3`, and direct file or output appends; injected adapters retain
the same bounded record contracts.

Metrics are not tracing. The gate separately writes runner-local trace JSONL
records with the ordered fields `event`, `operation`, `outcome`,
`error_category`, and `duration_seconds`. `event` is limited to
`operation_complete|gate_complete|workflow_output_delivery|trace_delivery`; the
other categorical fields use the fixed vocabularies above. Trace records
contain no revisions, run IDs, paths, URLs, workflow content, raw errors, or
other identifiers. The workflow uploads them as the separate
`release-admission-traces` artefact under the same retention condition as the
metrics artefact. Trace delivery is fail-open: a sink failure preserves the
admission metrics and gate outcome and emits a bounded `trace_delivery` failure
with `error_category=unknown` when the sink permits a final record. The job
summary reports the gate outcome independently of trace delivery, and
observation versus enforcement controls publication gating rather than trace
collection.

Metric names and label names are published interfaces. Renaming a metric or a
label is a breaking change and requires an updated ADR, workflow consumers, and
contract tests. Adding a label or vocabulary value also requires an explicit
contract review because it changes the bounded series set.

## Rationale

- **Bounded cardinality.** Every label comes from a fixed enumeration, so
  arbitrary GitHub and Git values cannot create unbounded series or disclose
  sensitive workflow data.
- **Useful failure attribution.** Operation and error-category labels identify
  the class of failure while keeping detailed diagnostics in the workflow log.
- **Durable short-lived reporting.** A JSONL workflow artefact survives the
  runner process and can be downloaded with the run; the job summary exposes
  the top-level outcome without requiring a metrics service.
- **Fail-closed classification.** Telemetry classification cannot turn
  unknown, missing, stale, or contradictory evidence into a successful
  admission result. Publication remains non-blocking until the evidence
  producer is connected.

## Consequences

Operators inspect the gate counter first. A `failure` or `unknown` outcome is
an actionable canary result and should be correlated with operation counter
records, their fixed `error_category`, and duration observations in the
downloaded JSONL artefact. The job summary is an at-a-glance indication only;
it does not replace the per-operation records. The current scaffold does not
block publication; that dependency is enabled only after a real evidence
producer is connected.

The JSONL file is an export artefact, not a continuously aggregated time
series. Consumers must tolerate multiple records for an operation across
workflow runs and must not assume that a missing artefact means a successful
gate. The fixed vocabulary may be extended only through a reviewed contract
change; arbitrary values are rejected by the emitter and by the validation
tests.

## Addendum (2026-10-03): Release staging and publication observability

This is a separate accepted workflow decision. It preserves the release-
admission canary decision above and does not change its gating mode.

The `release` and `publish-release` jobs call
`scripts/release_operation_observability.py` after their staging or publication
steps. Each job writes an always-run outcome to `GITHUB_STEP_SUMMARY`. The
publication job uploads `release-operation-observability.jsonl` as the
`release-operation-observability-${{ github.job }}` workflow artefact. The
staging job keeps its JSONL file on the runner and does not upload a diagnostic
artefact, preserving the dry-run contract. The workflow does not set an
artefact retention override; the configured GitHub Actions retention policy
applies to the publication artefact.

The JSONL records use fixed operation labels (`release_staging` and
`release_publication`), fixed phase labels (`draft_release`,
`artifact_download`, `archive_hoist`, and `upload_plan_validation`), and
outcomes limited to `success`, `failure`, `cancelled`, `skipped`, or `unknown`.
Error categories are limited to `draft_creation`, `artifact_download`,
`archive_hoist`, `upload_plan_validation`, `other`, `cancelled`, or `none`.
Records contain operation and phase counters, duration samples, and phase
start/completion events. If cancellation interrupts a phase before its end
marker, the trace records `release_phase_interrupted`. The summary shows the
operation, dry-run mode, job and phase outcomes, and the fixed error category.
No release tags, artefact filenames, raw error messages, or secrets are
included.

This helper is diagnostic: it does not change the release job guards or turn a
failed release step into success. Existing workflow conditions and step results
remain authoritative for release success and publication.

## Alternatives considered

### Prometheus, OTLP, or statsd export

Rejected. A release runner is short-lived, and opening or configuring a network
endpoint would add credentials, connectivity, and retention concerns to the
publication gate. The workflow artefact and job summary provide the required
operator hand-off without a new service dependency.

### Labels containing revisions, run IDs, paths, or URLs

Rejected. These values are unbounded and may contain sensitive repository or
workflow information. They belong, where needed, in ordinary workflow logs, not
in metric dimensions.

### One aggregate gate metric without operation metrics

Rejected. An aggregate outcome says that the canary result was unsuccessful but
cannot identify whether an API request, fetch, freshness check, or evidence
check failed, nor which operation's latency needs investigation.

### Best-effort or free-form error labels

Rejected. Free-form errors create cardinality and redaction risks, while
best-effort telemetry can obscure an unknown admission result. The fixed
`error_category` vocabulary and `unknown` fail-closed mapping keep the gate
safe and diagnosable.

## Implementation references

- Admission gate:
  [`release_admission.py`](../../.github/scripts/release_admission.py) and its
  implementation package under
  [`_release_admission/`](../../.github/scripts/_release_admission/)
- Release workflow and artefact export:
  [`release.yml`](../../.github/workflows/release.yml)
- Metric allowlist and JSONL validation:
  [`release_admission_metrics.py`](../../tests/workflow_contracts/release_admission_metrics.py)
- Script and workflow contract tests:
  [`test_release_admission_metrics.py`](../../scripts/tests/test_release_admission_metrics.py),
  the rest of the runtime modules beside it under
  [`scripts/tests/`](../../scripts/tests/), and
  [`release_admission_metrics_test.py`](../../tests/workflow_contracts/release_admission_metrics_test.py)
- Operator guidance:
  [`developers-guide.md`](../developers-guide.md#release-admission-observability)
- Release-admission design and sequencing:
  [`RFC 0005`](../rfcs/rfc-0005-harden-release-integrity-and-admission.md)
- Release-operation observability helper and contract:
  [`release_operation_observability.py`](../../scripts/release_operation_observability.py)
  and
  [`release_operation_observability_test.py`](../../tests/workflow_contracts/release_operation_observability_test.py)

## Addendum (2026-09-04)

The accepted decision above remains unchanged. The current release workflow
uses the scaffold in observation mode because no RFC 0005 evidence producer is
available yet. `NETSUKE_RELEASE_ADMISSION_ENFORCE` is a validated mode selector
with the closed values `false` (observation) and `true` (enforcement); an unset
value defaults to `false`.

Observation mode records missing, stale, malformed, unknown, or mismatched
evidence with the existing fail-closed outcome and error category, writes the
gate outputs and summary, and exits successfully so the scaffold does not block
publication. Enforcement mode preserves the accepted fail-closed behaviour and
exits non-zero for those results. An evidence-state value such as `fresh` does
not substitute for a real evidence producer or enable enforcement. Publication
must remain independent of the scaffold until that producer and its validation
are available.

## Addendum (2026-10-11): The bound, the streams, and the statuses

The accepted decision above is unchanged. Three execution properties are now
contractual rather than incidental.

**The bound reaches a process group.** A command that outlives its operation
timeout is signalled as a group, `SIGTERM` first and `SIGKILL` after a
one-second grace, which is the escalation GNU `timeout --kill-after=1s` gave.
The direct child is reaped within the timeout plus that grace. Two descendants
can survive, both shared with GNU `timeout`: one that leaves the group with its
own `setsid()`, and one that ignores `SIGTERM` after the direct child has
already exited, because `SIGKILL` is sent only while the direct child is
unreaped. The limits are recorded in full in the developers' guide.

**The streams follow the shell's redirections.** A command whose output the
gate parses has that stream captured in a pipe the gate reads to end-of-file,
and its standard error inherited, so only the parsed stream is private. A
command whose output is only reported, and a sink adapter, have both streams
inherited. The clock adapter runs with no bound at all, as the shell left it
unwrapped.

**Statuses are reported in Bash's convention.** A child killed by a signal is
reported as `128` plus the signal, and a launch the operating system refuses
keeps the shell's statuses: `127` when the program does not exist, `126` for
any other refusal. Neither translation changes a published `error_category`;
they keep it, because a timed-out operation is identified by the statuses the
shell produced rather than the negative numbers Python reports.

## Addendum (2026-10-26): Crate-package operation telemetry

This addendum extends the release-operation vocabulary without changing the
release-admission gate or the release-versus-publication guards.

The `package-crate` job records the `release_package` operation with exactly
three phases. `crate_packaging` and `crate_candidate_validation` time the two
steps of the package action, and `artifact_upload` brackets the upload of the
`release-crate-package` workflow artefact containing the crate archive and
identity record. The action times its own steps because the boundary between
them is inside it: the candidate check runs after packaging and before the
artefact upload, so no workflow step bracket can separate a rejected candidate
from a failed packaging step. The telemetry artefact upload is separate and is
not a phase. These same phase boundaries apply during rehearsals and tagged
release runs.

An always-run step writes the bounded operation summary to
`GITHUB_STEP_SUMMARY` and writes metric and phase-event records to
`release-operation-observability.jsonl` under `runner.temp`. A separate
always-run step uploads that file as
`release-operation-observability-package-crate`. The package and telemetry
artefacts do not set a retention override, so GitHub Actions applies the
configured retention policy. The records use fixed operation, phase, outcome,
and error-category values and omit release tags, artefact names, raw errors,
and secrets.

The helper remains diagnostic: it does not change the release mode or convert a
failed package or artefact-upload step into success. The package job is not a
dependency of either publication job until the registry publisher consumes its
artefact.

## Addendum (2026-11-08): Attempt-specific telemetry artefact names

This addendum amends, and does not replace, the 2026-10-03 and 2026-10-26
addenda above. Their text is preserved as written; the artefact names they
specify are superseded here.

Every retained observability artefact name now carries
`-${{ github.run_attempt }}` after the job scope, so
`release-operation-observability-${{ github.job }}` becomes
`release-operation-observability-${{ github.job }}-${{ github.run_attempt }}`,
and the package job's `release-operation-observability-package-crate` becomes
`release-operation-observability-package-crate-${{ github.run_attempt }}`.

The suffix is load-bearing. A job re-run keeps the run id and increments only
the attempt, so an artefact named for the job alone collides with the first
attempt's artefact, and `actions/upload-artifact` v7 refuses to overwrite an
existing one rather than replacing it. Resolving that with `overwrite: true`
would be worse than the collision: the retained record exists so an operator
can compare a re-run against the attempt that failed, and overwriting deletes
the comparison. The name distinguishes attempts instead, which costs one extra
artefact per re-run and loses nothing.

Nothing else in either addendum changes. The retention policy, the dry-run
carve-out for the staging job, the fixed operation and phase labels, and the
bounded error-category set all stand.

## Addendum (2026-11-12): Per-call upload trace

This addendum extends the accepted decision to the declared-asset uploader. It
does not change the release-admission gate, the bounds on what an artefact may
contain, or any earlier addendum.

The aggregate boundary timings cannot answer which call failed. `TimedRunner`
sums a boundary across every call that crossed it, and a run downloads once per
undigested name, so four durations stand for as many as eleven `gh` invocations.
`upload-trace.jsonl` is the per-call record: one `trace_event` per invocation,
with the operation (`release_listing`, `asset_download`, `asset_upload`,
`release_verification`), the outcome (`completed` or `failed`), an
`error_category` of `call_failed` on a failed call, the duration in seconds,
and the run identity (`run_id`, `job`, `run_attempt`).

The record follows this ADR's existing bounds. No asset name, URL, payload
path, or command output is written; the duration and the bounded vocabulary are
the whole of it. `TraceRecord` refuses an operation or outcome outside that
vocabulary at construction, so a value a consumer cannot filter on cannot be
written. The run identity is read once by the command line and passed in,
rather than read by the seam: the seam stays free of process state, as the
injected-environment rule requires.

A call that returned a non-zero status is traced as `failed`, not only one that
raised. A `gh` refusal is normally reported through its exit status, and a
trace that marked every one of those `completed` would miss exactly the calls
an operator investigates.

The two vocabularies stay separate. A boundary names a duration to sum and an
operation names a call to trace, and the mapping between them is one table in
`release_upload_trace` rather than a caller's assumption. The file is written
beside `upload-plan.json` and `upload-timings.json` and retained by the same
`always()` artefact step, and it never fails the run: the plan is the contract
and the uploader has already reported a refusal on standard error.

## Addendum (2026-11-15): Enforced admission before publication

This addendum amends the 2026-09-04 addendum and the "non-blocking" statements
in the accepted decision. Their text is preserved as written; the gating mode
they specify is superseded here.

Publication is conditional on the gate before any RFC 0005 evidence producer
exists. The four jobs holding `contents: write`, `packages: write`, or
`id-token: write` — `publish-crates-io`, `publish-release`,
`verify-release-inventory`, and `finalize-github-release` — depend on
`release-admission-canaries` and require, as top-level conjuncts of their
job-level condition, that it succeeded, that `outputs.enforcement == 'true'`,
that `outputs.gate_outcome == 'success'`, and that
`outputs.candidate_commit == github.sha`. The gate derives
`NETSUKE_RELEASE_ADMISSION_ENFORCE` from
`needs.metadata.outputs.should_publish`, so a pull-request rehearsal still
observes and exits zero while a publishing run enforces. No override exists: no
input, environment variable, or workflow-dispatch field selects a mode beside
the release mode the metadata job already resolved.

The ordering is deliberate. Connecting a producer first would leave the
publishing path able to proceed without evidence for however long the two
changes landed apart. Until a producer uploads `release-admission-evidence`,
every publishing run therefore refuses with `error_category=missing_evidence`,
and it refuses a supplied manifest with `error_category=untrusted_evidence`
until a producer attests its upload; that is the intended fail-closed state,
not a defect to work around by loosening the gate. The producer is tracked by
[#598](https://github.com/leynos/netsuke/issues/598), which also supplies the
downstream canaries admission is to require; issue
[#1065](https://github.com/leynos/netsuke/issues/1065), which tracked the
release pipeline, is closed, and publication is now gated on packaging and on
an enforced, successful admission by `#1070`.

Enabling publication remains a separate step. It requires the trusted producer,
an admission job that waits for the producer's upload instead of tolerating an
absent artefact, a required set naming the downstream canaries, and an
end-to-end demonstration of both the successful and the refused publishing run.
The verifier already refuses an unsuccessful result for any declared canary,
including one it does not yet require, so a producer that reports a downstream
failure cannot have it ignored while the required set is still being extended.

The download step is not a provenance boundary and must not be cited as one.
`actions/download-artifact` resolves the current run by default, so any
artefact under that name reaches the verifier, and a reusable-workflow caller
defines jobs in the same run. Comparing the manifest's identity fields with the
run shows that the document agrees with the candidate; it does not show who
produced it. Establishing a producer-bound trust boundary, and requiring the
admission job to wait for that producer, belongs to `#598`.

The gate therefore carries an interim publication block rather than relying on
the absence of a producer. `NETSUKE_RELEASE_ADMISSION_PRODUCER_TRUSTED` is set
by this repository's workflow and not by a caller, and it ships as `false`.
While it is not `true`, an enforcing run refuses every manifest with
`untrusted_evidence`, including a fresh, matching document that a same-run job
uploaded; observation mode still reports what it finds, so a rehearsal is
unaffected and the read-only lane stays reachable. Enabling publication means a
producer that attests its upload, an admission step that derives this value
from that attestation, the downstream canaries, and an end-to-end demonstration
of both the successful and the refused publishing run; those requirements
belong to `#598`. Until they land this decision records a gate that fails
closed, not one that authenticates its evidence.

The rehearsal lane stays reachable. The `release` job holds no write scope and
must not depend on either `package-crate` or `release-admission-canaries`, so a
failure in either cannot skip the read-only lane; the same prohibition applies
in reverse, and neither `release` nor `package-crate` nor the gate may hold a
write scope. `tests/workflow_contracts/release_write_authority_contract.py`
asserts both directions and derives the write-authority set from the workflow's
own permission scopes, so a new publisher added beside the gate fails the
contract until it sits behind it.

Two error categories join the closed vocabulary so the two ways a supplied
manifest can be unusable are separable: `malformed_evidence` for a document
that cannot be read as the schema at all, and `candidate_mismatch` for one that
reads perfectly and describes another repository, commit, run, or tag. Both
extend the gate and operation `error_category` vocabularies recorded in the
accepted decision; an operator fixes them in different places, which is why
they are not one category. Metric and label names are unchanged, and the
extension is reviewed as the accepted decision requires.

`untrusted_evidence` extends the same closed vocabulary for a third condition:
the document is readable, fresh, and about the candidate, but the run cannot
show that a trusted producer wrote it. It is not a variant of
`candidate_mismatch`, because every identity field may agree while the origin
remains unknown; an operator fixes it by connecting the producer, not by
correcting the document.

The window is read twice, not once. `check_scan_freshness` refuses a document
whose timestamps lie outside the maximum age, and `verify_evidence` re-reads
the window once identity and results have been accepted, refusing with
`stale_evidence` if the document expired in between. Two clock commands and the
telemetry writes separate the two readings -- 14 ms per clock command on the
development host -- so a manifest observed a moment inside its window can be
outside it by the time the gate admits on it; the accepted decision's
requirement that stale admission evidence remains a gate failure then holds at
the decision rather than only at the observation. The recheck runs only after a
success and can only replace it with a refusal, so it adds no path to
admission. The category and metric vocabulary are unchanged: a recheck refusal
is attributed to `verify_evidence`, which is the operation that decided it.

`tests/workflow_contracts/release_admission_gate_contract.py` evaluates the
enforcement expression in every modelled scenario rather than matching its
text, so either hard-coded mode is reported for the run that exposes it. Each
scenario declares the dependency outcomes it models, and
`release_publish_path_scenario_model.py` derives the expected metadata outputs
by running the release-write policy itself, so a scenario cannot pair a
successful publisher with a mode the policy denies. The declared results then
drive one evaluation per job: the staging guard, the publication guard, the
registry publisher, the inventory verifier, and `finalize-github-release`,
whose six-job dependency set and guard are checked against an independent
expectation rather than against their own wording.
`tests/workflow_contracts/release_publication_gate_mutations.py` states the
regressions — a removed dependency, a removed result or output check, either
hard-coded mode, an `always()` publication bypass, an appended always-true
disjunct that keeps every clause as a conjunct, a publisher declared with the
`write-all` shorthand, a publisher inheriting write from the workflow, the gate
and rehearsal adopting each other, and finalization adopting the rehearsal or
dropping its verifier dependency — each with the diagnostics that must notice
it. Effective scopes and the conjunction requirement are read by the same
module, so a job's permissions and its guard are judged from what GitHub would
actually honour rather than from the spelling the workflow happened to use.

## Addendum (2026-11-17): The gate runs from this repository's own commit

This addendum extends the 2026-11-15 addendum: the interim producer-trust block
is a boundary only if the code that reads it is the code this repository
shipped.

`release.yml` is a reusable workflow, and a called workflow's default
`actions/checkout` resolves the *caller's* repository. The admission job
therefore read the caller's candidate, so a caller could run an older or
modified `release_admission.py` that reported the mode, outcome, and candidate
the write guards consume while ignoring the `false` literal. The job now runs
the gate from `leynos/netsuke` at `${{ job.workflow_sha }}`. `job.workflow_sha`
is the commit of the workflow file that defines the job, so the gate and the
literal in its step environment come from the same commit as the guards that
trust them, and so do the job's inline steps, for a reusable-workflow call and
for a directly triggered run alike. `github.sha` would not serve: on a call it
is the caller's candidate, which is the commit the pin exists to refuse. The
property postdates actionlint's vendored context types, so
`.github/actionlint.yaml` exempts that diagnostic. The exemption matches on
file and message text rather than on an expression, so it silences the message
anywhere in `release.yml`; `release_admission_source_pin` is what holds the
expression it exists for.

The pin alone is not enough, because the gate also fetches the candidate commit
from `origin`. A job whose only checkout is the verifier leaves `origin` naming
this repository, so a candidate that lives in a caller's repository is
unreachable and admission fails with `fetch_error` before it reads a manifest.
The job therefore checks out two commits and keeps them apart. The candidate
checkout sits at the workspace root, keeps the default credential persistence
so the fetch can read a private caller's repository, and is never executed. The
verifier checkout is written into a subdirectory with
`persist-credentials: false`, and the gate step runs
`uv run --no-config --no-project --script gate/.github/scripts/release_admission.py`
from the workspace root. The subdirectory is a safety property rather than a
layout preference: a verifier checkout at the root would replace the candidate
checkout and re-point `origin` here. The working directory is also untrusted
content, and uv reads `uv.toml` and `pyproject.toml` from it and its parents,
so the run refuses both: a candidate could otherwise name the index the gate's
own pinned dependencies come from, and that code runs with the job's
`GH_TOKEN`. PEP 723 dependencies still install, because the refusal is of
project and configuration discovery rather than of the entry point's declared
metadata.

The pin removes the caller's choice of implementation. It is not producer
authentication: a caller that replaces the whole workflow also replaces the
guards, and attributing an upload to a named producer remains
[#598](https://github.com/leynos/netsuke/issues/598)'s work. Two limits follow
from the mechanism and are recorded rather than worked around. GitHub documents
`job.workflow_sha` as unavailable on GitHub Enterprise Server, so the pin is
for github.com. The hard-coded repository also assumes the job is defined in
this repository, so a fork that runs its own copy of `release.yml` verifies
with this repository's gate at this repository's commit until it changes the
repository input.

`check_admission_source_pin` in
`tests/workflow_contracts/release_admission_source_pin.py` holds the checkout
order, the subdirectory, and the gate step, and derives the expected gate
command from the verifier checkout so the two cannot drift apart; the
repository and ref each role must name, with the reason for each, live in
`tests/workflow_contracts/release_admission_checkout_inputs.py`.
`tests/workflow_contracts/release_admission_checkout_mutations.py` states
nineteen regressions of that shape: the pair collapsed into one pinned
checkout, the verifier replacing the candidate, either checkout naming the
other's repository or ref, a checkout made conditional or failure-tolerant, the
verifier keeping its credential or being given a path the shell would split,
the checkouts written in the wrong order, the gate running the candidate's copy
of the entry point, splitting its command at a shell boundary, ceasing to
refuse the candidate's configuration and project files, or being moved into the
verifier by a step, job, or workflow default. With those nineteen, the two
mutation modules state forty regressions in all.
`scripts/tests/test_release_admission_cross_repository.py` settles the fetch
question by execution rather than argument: it builds two real Git
repositories, runs the gate from the candidate checkout and from the verifier
checkout, in both observation and enforcement modes, and fails if the
verifier's repository ever contains the caller's candidate.

## Addendum (2026-11-22): The evidence producer and digest attribution

The 2026-11-15 and 2026-11-17 addenda place the producer, the attributed
upload, and the downstream canaries within #598. Their text is preserved as
written. The state they describe is superseded here.

The release workflow now contains the producer. The
`release-admission-evidence` job runs after both downstream canary jobs,
whatever they concluded. It runs
`.github/scripts/write_release_admission_evidence.py` from the verifier
checkout, declares one result per downstream canary, writes the schema-1
manifest, and publishes the SHA-256 of the exact bytes it wrote as its
`evidence_sha256` output. The admission job waits for that job and passes the
digest to the gate in `NETSUKE_RELEASE_ADMISSION_EVIDENCE_SHA256`.

Attribution is derived from that digest, and the interim block stays in force
beside it. An enforcing run admits a document only when
`NETSUKE_RELEASE_ADMISSION_PRODUCER_TRUSTED` is exactly `true` and the digest
is 64 lowercase hexadecimal characters equal to the SHA-256 of the bytes the
gate read, compared in constant time. The workflow still ships the literal as
`false`, so no manifest is admitted whatever the digest says. The reported
category depends on the check that refuses first. The gate judges identity and
results before attribution, so a document reaches `untrusted_evidence` only
once it names the candidate and reports every required result as successful.
Until `history_scan` and `release_candidate` have producers, an enforcing run
refuses with `missing_evidence` before attribution is checked. Issue #598
requires one admitted and one refused live publishing run before the literal
changes, and neither has been demonstrated. Only this repository's workflow can
name the producer job's output, so a document that a caller uploads under the
artefact name does not match the digest. A caller that pre-empts the artefact
name makes the producer's own upload fail, which fails the producer job and so
prevents admission. Observation mode ignores both conditions.

The binding ties the document to a job output of this workflow file. It does
not authenticate a producer against a caller that replaces the whole workflow,
which also replaces the guards, as the 2026-11-17 addendum records.

The required result set now names the downstream canaries.
`policy.REQUIRED_RESULTS` holds `history_scan`, `release_candidate`, and one
`downstream_<canary>` result for each canary, with hyphens written as
underscores. These result names are manifest keys, not metric labels. The
bounded `Canary` vocabulary in `policy.py` is unchanged, so no metric or trace
series gains a value. The provenance records and the producer's manifest are
workflow artefacts, not metric or trace series.

The admission job needs the producer, so its download no longer tolerates an
absent artefact. A missing producer is a broken job graph rather than a refused
admission. The job's guard is explicit: GitHub's implicit `success()` also
skips a job whose transitive ancestors were skipped, so on a draft pull
request's dry run, where the canaries are skipped, admission would otherwise be
skipped too. The guard requires the metadata and producer jobs to have
succeeded, so the observation lane still reports on every dry run.

Publication remains refused. The `history_scan` and `release_candidate` results
have no producer, so an enforcing run still refuses with `missing_evidence`,
and publication stays fail-closed. The end-to-end demonstration of one admitted
and one refused publishing run is outstanding follow-up. It needs a real
release tag, and an admitted run also needs the two missing producers. This
addendum does not record that demonstration as done.

The sequence this addendum requires cannot start yet. While the interim block
stands, an enforcing run admits no manifest. A manifest that passes every
earlier check is refused with `untrusted_evidence`, so no admitted live
publishing run is possible while the literal
`NETSUKE_RELEASE_ADMISSION_PRODUCER_TRUSTED` is `false`. No route to the
admitted demonstration exists yet. Any route needs a controlled procedure, for
example a demonstration-only branch or fork in which the literal is `true`, and
that procedure must be defined and accepted on
[#598](https://github.com/leynos/netsuke/issues/598) before any change is made.
The shipped workflow keeps the literal `false` until both the admitted and the
refused live demonstrations have passed.

## Addendum (2026-11-29): The expected run head for a pull-request rehearsal (#1200)

A pull-request rehearsal always failed at the workflow-run check before it read
a manifest. GitHub starts a `pull_request` workflow on a synthetic merge
commit, so the run's `GITHUB_SHA` identifies the merge commit that
`refs/pull/N/merge` names while the run's own API `head_sha` is the pull
request's head commit. GitHub documents that distinction and names
`github.event.pull_request.head.sha` as the property for the head branch
([Events that trigger workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#pull_request)).
`classify_run_head` required the two to be equal, so every rehearsal reported
`candidate_mismatch` — a statement about the event rather than about the
evidence — and no pull request ever exercised manifest verification.

The expected run head is now a policy of its own, in
`_release_admission/run_head.py`. It selects the pull request's head for
exactly one shape of run: event `pull_request` with enforcement exactly
`false`. Every other run — every enforcing run, every tag push, every other
event, and every run whose event is absent — still expects the literal
`GITHUB_SHA`. The workflow supplies the head as step data: the variable
`NETSUKE_RELEASE_ADMISSION_PULL_REQUEST_HEAD` carries
`${{ github.event.pull_request.head.sha }}`, and nothing else supplies it. It
is neither a candidate identity nor a publication authority.

Candidate identity is unchanged. `GITHUB_SHA` still drives the commit query,
the bounded fetch, the manifest comparison, and the published
`candidate-commit` output; the write jobs still require
`needs.release-admission-canaries.outputs.candidate_commit == github.sha`
beside enforcement and a successful gate outcome. A non-enforcing rehearsal
cannot publish, and an enforcing run never selects the pull request's head, so
the exception cannot widen the publication check.
`check_admission_expected_head` and `check_expected_head_placement` in the
workflow contracts evaluate the expression per scenario and hold it to the
admission step's environment, and `release_write_authority_contract` refuses
any write guard or enforcement expression that reads the event payload at all,
including `pull_request.head.sha`. Context keys are case-insensitive and a
computed key hides the property it reads, so the prohibition is stated over the
payload rather than over one spelling of the head path; an event-name
comparison remains allowed because `github.event_name` is not a payload read.

The head is refused rather than defaulted. A non-enforcing pull-request
rehearsal with a missing or malformed head fails closed through the gate's
existing `failure`/`unknown` configuration refusal, before any operation runs;
substituting `GITHUB_SHA` would report a `candidate_mismatch` that reads as an
evidence fault and would leave the rehearsal short of the manifest again. A
nonempty malformed head is refused on every run, because it cannot have come
from the workflow's expression. The accepted shape is exactly 40 lowercase
hexadecimal characters: the value is an expected identity rather than a
published one, so it is narrower than `publishable_revision`.

Telemetry is unchanged: no error category, metric label, trace event, or trace
field was added, and the refusal reports `unknown` through the existing gate
counter. Producer trust is unchanged:
`NETSUKE_RELEASE_ADMISSION_PRODUCER_TRUSTED` still ships `false`, and
[#598](https://github.com/leynos/netsuke/issues/598) remains the
trusted-producer tracking issue. A rehearsal's observed success still is not
publication approval.

## Addendum (2026-12-02) Candidate evidence and proposed live demonstration

The `release-history-scan` job uses the metadata job's commit as its checkout
ref. It scans every commit reachable from that revision with checksum-pinned
Gitleaks, built-in rules and redacted output. The existing `package-crate` job
supplies `release_candidate` after packaging and offline validation of the same
commit and successful artefact upload. The manifest producer takes both records
from their direct job outputs in the same run and checks each job conclusion
and commit. The manifest preserves the completion times so the verifier can
enforce freshness. The package result covers crate identity and validation. RFC
0005 tracks the wider release verification programme.

The repository maintainer (`leynos`) approved 13 historical Gitleaks false
positives without expiry as a specific exception to RFC 0005. They cover ten
cache keys in synthetic CI logs, two dummy tokens in Kani diagnostic tests and
one release-target key used as a fixture directory name. The release workflow
owns the list and constructs each fingerprint from the exact commit, path, rule
and line in the scanner's private directory.

The following GitHub-only procedure is proposed for maintainer approval on
[#598](https://github.com/leynos/netsuke/issues/598). The approval must name a
maintainer-controlled sandbox repository with Actions enabled and authorize the
tags and the draft release upload. Record the approved repository and scope on
the issue before starting.

1. Prepare two commits in the sandbox from the reviewed producer revision.
   Keep the admission code, digest binding, downstream pins and GitHub draft
   publisher's admission predicates. Point the workflow-owned checkouts at the
   sandbox so their immutable workflow SHAs resolve there. Keep
   `contents: read` and `actions: read` on evidence jobs and allow
   `contents: write` on the sandbox's GitHub draft publisher. Disable the
   registry publisher and remove its OIDC scope. Leave public release
   finalization disabled. Use no production secrets, tokens or environments.
2. Assign separate unused sandbox prerelease versions in the candidate's Cargo
   metadata and matching MSI-compatible tags, proposed as `v0.1.0-beta59801` and
   `v0.1.0-beta59802`. Record the reviewed diffs, full SHAs and tag targets.
   Keep the sandbox trust literal `false` on the first commit and set it to
   `true` on the second. Push each tag only to the approved sandbox remote.
3. For the first run, require complete, fresh, candidate-matching evidence
   from all producers. Confirm enforcement refuses it as `untrusted_evidence`,
   every release-write job is skipped, and the sandbox has no release for the
   refused tag. A missing artefact or an earlier validation failure does not
   exercise attribution.
4. For the second run, require the same producer checks and an enforcing
   `success` for the tag SHA. Confirm the sandbox GitHub draft publisher
   uploads the declared assets. Record the draft inventory and verify its
   assets against the staged digests.
5. Retain the run URLs and attempts, job conclusions and gate outputs,
   immutable refs, evidence manifests and digests, redacted scan logs,
   downstream provenance, and before-and-after release lookups. Post the
   evidence and scope of the demonstration to #598. Keep the shipped literal
   `false` until both demonstrations meet the agreed acceptance criteria.

## Addendum (2026-12-04) Live demonstration and rollout

The maintainer approved the procedure above for the private
`leynos/netsuke-sandbox` repository and its two disposable tags. The
workflow-owned checkouts used the sandbox, the candidate installer fetched it
with the read-only job token, and the GitHub-hosted Linux runners replaced the
production Linux runner labels. Only the draft publisher could write. The
sandbox workflow excluded registry publishing and public finalization. After an
initial Linux runner exhausted its disk, the sandbox freed unused SDK and
candidate-build space. The downstream tools, pins, and targets stayed fixed.

The refusal tag supplied all eight successful results. The enforcing gate
reported `untrusted_evidence`, the publisher skipped, and the GitHub readback
showed no release for the tag. The admission tag supplied the same required
result set for its own commit. The enforcing gate admitted that commit and the
publisher created a draft release. Its downloaded assets matched the retained
staged SHA-256 digests.

Both outcomes satisfy the rollout condition above. The runs, commit IDs, and
evidence digests are in the
[#598 demonstration record](https://github.com/leynos/netsuke/issues/598#issuecomment-7401881239).
The shipped workflow now sets producer trust to `true` and continues to
require the producer's bound digest and the results from the exact publishing
candidate.

## Addendum (2026-12-05) Canary completion times and the candidate boundary

This addendum amends, and does not replace, the 2026-12-02 and 2026-12-04
addenda.

The producer stamped each downstream canary result with the manifest's issue
time, because the provenance record carried no completion time. A rerun of
failed jobs reuses a successful canary job's earlier artefact, so a new
manifest could present an old canary result as fresh, and the verifier's
24-hour window could not see its age. The provenance record now carries
`completed_at`, the UTC second at which the canary's report phase ran, read
from the runner's injected clock, and its schema is
`netsuke.downstream-canary.provenance/v2`. A successful canary result keeps
that time as its `observed_at`, exactly as the history-scan and
candidate-package results keep theirs, and a record without a UTC completion
time is a declared failure.

A rerun of failed jobs also exposed a naming collision. Every attempt uploaded
its record as `downstream-canary-provenance-<canary>`, so a rerun canary left
two artefacts with one name. Both extracted into one directory, and the first
attempt's failed record decided the result even though the rerun passed
(rehearsal 47800849973, attempt 2). The upload name now carries the run
attempt, following the attempt-specific telemetry names of the 2026-11-08
addendum, and the producer reads each canary's highest attempt through
`.github/scripts/canary_provenance_records.py`. That reader also accepts the
layout `actions/download-artifact` uses when a single artefact matches, which
it extracts in place rather than into a directory named after it. The
provenance download no longer tolerates failure: the action extracts before it
checks digests, so a tolerated failure could hand the producer a record that
failed its integrity check. A pattern that matches nothing still succeeds, so
skipped canaries reach the producer as declared failures.

The producer evidence is bounded by the candidate's author. Every producer job
except the history scan executes candidate code: the canaries compile the
candidate, running its build scripts, and its binary generates the Ninja graph
the downstream gates run from; `package-crate` keeps `cargo package`
verification, which compiles the candidate in the same way. A candidate whose
code is hostile can therefore report a pass whatever harness surrounds it: it
runs on the same runner before any result is read, and it decides which
commands the gates execute. Pinning the canary action, the gate, and the
producer to `job.workflow_sha` stops a reusable-workflow caller from
substituting the harness's implementation, as the 2026-11-17 addendum records,
but it does not authenticate evidence about a candidate against that
candidate's own code. A reusable caller's candidate comes from the caller's
repository, so that caller already controls both. The gate admits the evidence
the workflow observed for the exact candidate. The evidence catches defects in
a candidate written in good faith; it is not a sandbox for adversarial
candidate code. Isolating it would need a privilege boundary between the
candidate and the harness, such as a separate user or virtual machine, which
the release jobs do not have.
