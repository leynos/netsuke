# Support a manual release rehearsal that benchmarks the release candidate

Status: IN PROGRESS

This plan is stacked on PR #780's branch
(`issue-598-gate-v0-1-0-with-three-representative-downstream-netsukefile-migration-canaries`),
because the canary contract and the rehearsal it benchmarks live there.

## Purpose

A maintainer must be able to rehearse the v0.1.0 release on demand and
benchmark a chosen candidate — the newest `-rcN` tag, otherwise `main` —
without publishing anything. `release.yml` already accepts `candidate-ref`, but
no trigger in this repository can set it: a `workflow_dispatch` trigger on
`release-dry-run.yml` failed in `release / metadata` with

```text
ValueError: Unsupported event 'workflow_dispatch' for release workflow
```

because the pinned `determine-release-modes` action accepts only `push`,
`workflow_call` and `pull_request`.

The fix belongs upstream. This plan teaches the action that a manual dispatch
is a forced, non-publishing dry run, pins the merged commit, then adds the
trigger.

## Outcome

- `leynos/shared-actions` accepts `workflow_dispatch` in
  `determine-release-modes`, forcing `dry_run=true`, `should_publish=false` and
  `should_upload_workflow_artifacts=false`, and refusing a contradictory
  `dry-run=false` or `publish=true`.
- Netsuke pins the merged commit and models dispatch in the release publish-path
  contract, including a dispatch on a tag ref and a dispatch that asks to
  publish.
- `release-dry-run.yml` declares `workflow_dispatch` with one optional
  `candidate-ref` input defaulting to `auto`, forwards `dry-run: true`, and
  runs its own Windows native smoke.
- The `auto`-ordering limitation and the dispatch run instructions are
  documented; no comment in the tree still claims dispatch is refused.

## Prerequisites

- Write access to `leynos/shared-actions` `main` (Task 1).
- PR #780 remains the stack base; this branch is based on its head.
- `gh` operations use `leynos`; manual comments use the token pool.

## Scope exclusions

- No change to the `auto` candidate-ordering rule itself. The undotted `rc2`
  versus `rc10` comparison and stable-tags-supersede-RCs questions stay with
  #598 as recorded limitations.
- No change to the admission gate's report-only policy for a dispatch that
  selects a commit other than `github.sha`.
- No new secrets, `publish` forwarding, or `secrets: inherit` for the dry-run
  caller.

## Tasks

### Task 1 — upstream `determine-release-modes` (shared-actions)

Treat `workflow_dispatch` as a separate accepted event, not as an
`_INPUT_DRIVEN_EVENT` member. Validate both the action inputs and the event
payload with the shared `bool_utils` helpers; accept empty, `None`, absent, and
unrelated inputs such as `candidate-ref`; raise `ValueError` otherwise. Preserve
`push`, `workflow_call` and `pull_request` behaviour exactly, and keep
rejecting `schedule`. Add dispatch cases to the unit tests, a dispatch trigger
with exact string-output assertions to the action's test workflow, and document
the semantics in `action.yml`, `README.md` and `CHANGELOG.md`.

Acceptance: `make check-fmt`, `make typecheck`, `make lint`, `make test` in
shared-actions; merge to `main`; record the merge SHA.

### Task 2 — adopt the merged resolver in Netsuke

Replace the pin `2f58fab140cc8dfe69756aaa6a3bbb987c426023` in
`.github/workflows/release.yml` with the Phase 1 merge SHA everywhere it
occurs, including any action-pin contract. Remove the "refuses
`workflow_dispatch`" wording from the `candidate-ref` input description.

Extend `tests/workflow_contracts/release_publish_path_scenarios.py` with
`dispatch-dry-run` (`refs/heads/main`, caller `dry_run=true`, `publish`
omitted), `dispatch-dry-run-on-tag` (`refs/tags/v0.1.0-rc1`), and a dispatch
row that asks to publish. Model dispatch as a forced dry run:
`false, true, false, true` for `should_publish`, `dry_run`, diagnostic
artefacts and package artefacts, staging reachable, both publishers skipped.
Confirm `scripts/authorize_release_writes.py` classifies a dispatched reusable
caller as `reusable` and add cases to
`scripts/tests/test_authorize_release_writes.py` where coverage is missing.

### Task 3 — the trigger, the smoke, and the contracts

In `release-dry-run.yml`, add `workflow_dispatch` with one optional `string`
input `candidate-ref` defaulting to `auto`, forwarding
`candidate-ref: ${{ inputs.candidate-ref }}` beside `dry-run: true`. Keep all
four PR activity types, the existing concurrency expression, PR-only
cancellation, and the reusable `candidate-ref` default of `''`.

In `release.yml`, widen the `windows-native-recipe-smoke` guard with
`|| github.event_name == 'workflow_dispatch'`; leave the rehearsal `release`
job's "smoke successful or skipped" guard unchanged.

Update `release_dry_run_smoke_test.py` (exact guard, dispatch is a release-side
smoke event), add a mutation to `release_publish_path_mutations_test.py` that
removes the dispatch clause, and update `tests/workflow_release_canaries.rs` to
require exactly `["pull_request", "workflow_dispatch"]` plus the input and
forwarding. Update `release_publish_path_contract.py`'s caller checks, and add
a dispatch context to `pr_concurrency_test.py` (run-ID group, no cancellation).

Acceptance: `make test-workflow-contracts`, `make test`, then a live
`gh workflow run release-dry-run.yml --ref main -f candidate-ref=auto` after
merge: `metadata` succeeds, both canaries and the Windows smoke run, both
publishers are skipped.

### Task 4 — documentation

Replace the dispatch limitation in `docs/release-admission-canaries.md` with
maintainer instructions, and add the dispatch trigger to the rehearsal section
of `docs/developers-guide.md`, stating that dispatch forces a dry run, never
publishes, runs its own Windows smoke, and that the smoke and staging build the
dispatched ref's `github.sha` while the canaries build the selected candidate.
Record the #598 `auto` ordering questions as known limitations.

## Progress

- [x] Branch renamed and based on PR #780's head; upstream tracking set.
- [x] Lody session linked in an issue comment.
- [x] Task 1 merged in `leynos/shared-actions` as PR #718, squash
      `f746030b128c22647176fe1045bb94ac68f30f37`. Local gates were green on
      `2deb8592` (check-fmt, typecheck, lint, focused tests, doctests, a
      sanitized repository-wide suite of 4040 passed, CodeScene health 10.00),
      and the local `coderabbit review --agent` reported 0 findings. The hosted
      review was auto-paused after earlier review rounds; the PR body records
      that limitation.
- [x] The original-issue assessment found that the merged upstream change
      accepted a null `inputs` container for every event, not just dispatch.
      The follow-up PR #719 (squash
      `46fdc6895e463f3b4eb6f015cdb983ba4b4e705f`) restricts that exception to
      `workflow_dispatch` and restores rejection for `workflow_call` and
      `pull_request`; the local gates and CodeRabbit were green.
- [x] PR #780 merged as squash `56af115c91ae09f95886d599a471bf759c0af128`.
      Its one outstanding finding was fixed in `1abf23f45` (Ninja `--` before
      targets), the stale command-line expectations in `47cfb6e99`, and the
      thread answered; the hosted re-review was auto-paused, so the local
      `coderabbit review --agent` (0 findings) and green hosted checks decided.
- [x] This branch rebased onto the merged `main`.
- [x] The resolver pin is bumped to the final shared-actions squash SHA,
      `46fdc6895e463f3b4eb6f015cdb983ba4b4e705f`.
- [x] Tasks 2–4 implemented: dispatch scenarios, exact trigger and input
      contracts, smoke mutation, docs, and the canary contract. `main` deleted
      the old `tests/workflow_contracts/pr_concurrency_test.py` (#1187), so the
      dispatch concurrency assertion lives in the new
      `dispatch_concurrency_test.py`. The assessment showed that `release.yml`
      shared its ref group with dispatches; a dispatch now groups on its own
      `github.run_id`, while the tag-release queue policy is unchanged.
- [x] Draft PR #1222 opened with the original-issue assessment; the two
      assessment findings are repaired, and a follow-up assessment is pending
      on the final head.
- [ ] Full Netsuke gate set green on the final head.
- [ ] PR marked ready, formally reviewed, merged, and the dispatch rehearsal
      verified.

## Outcomes & retrospective

_To be completed._
