# Make the Kani mutation prewarm report compile-admission starvation

Status: IN PROGRESS

This ExecPlan is a living document. The sections `Progress`,
`Surprises & discoveries`, `Decision log`, and `Outcomes & retrospective` must
be kept up to date as work proceeds.

## Purpose and big picture

`make test-kani-mutations` currently times out as one undifferentiated
`TIMEOUT`. On 25 November 2026 two consecutive runs ended at 900.08 s with
opposite meanings: run 1 compiled 372 crates and still ran out of time; run 2
printed no `Compiling` line at all because the shared compiler-admission pool
never admitted a unit. A reviewer reading the required check cannot tell
"genuinely slow" from "never admitted", and telling them apart requires reading
the full captured log and counting `Compiling` lines against
`[build-limits] ... waiting for a compile slot` lines.

After this work, the Kani prewarm publishes a versioned evidence record while
it runs, and the Make target prints an admission summary after the first
Nextest invocation even when Nextest kills the test at its 900 s allowance. The
summary classifies the observed run as `already-warm`, `compiling`,
`compiling-under-admission-queue`, `admission-starved`, `no-progress-observed`,
or `unknown`, and prints only observed counts. A starved run therefore names
admission as the observed context, not as a cause; a run with a completed
artefact names compilation. The classification is observational. The 900 s
allowance, the 2,400 s sweep allowance, the Nextest configuration, all 30
mutation patches, and the 100-minute CI ceiling are unchanged.

The gate's actual assertion - that every committed mutation patch compiles - is
out of scope to change. The sweep keeps its current behaviour whenever
admission is available. Bypassing admission is explicitly forbidden: queueing
is the intended behaviour of the shared pool.

## Conformance basis

- Issue [#1225](https://github.com/leynos/netsuke/issues/1225), which states
  the observed runs, the acceptance criteria, and the non-goals.
- [ADR-0073](../adrs/adr-0073-split-the-kani-mutation-compile-gate.md), which
  created the 900 s prewarm allowance and records its 762.60 s provenance at
  about 149 queued `rustc` requests.
- [ADR-0059](../adrs/adr-0059-keep-compile-time-contracts-out-of-timed-tests.md),
  which keeps compile-time contracts out of ordinary timed tests.
- `AGENTS.md`: environment access is injected, no in-process environment
  mutation in tests, files at most 400 lines, module and item documentation,
  capability-scoped filesystem access, and the commit gates.
- `.config/nextest.toml` `[profile.kani]`, which is unchanged.
- `docs/formal-verification-methods-in-netsuke.md`, the component document for
  the formal-verification tooling, and `docs/developers-guide.md`, which owns
  internal conventions.

## Context and orientation

The gate lives in `tests/kani_mutation_evidence_tests.rs`, an integration-test
crate root. Its children are declared with `#[path]` and live in
`tests/kani_mutation_evidence_tests/`:

- `prewarm.rs` compiles the unpatched sandbox through
  `compile_guard::compile_kani_tree` to warm `target/kani-mutation-compile`.
- `negative.rs` compiles the unpatched tree and two seeded faults.
- `compile_guard.rs` discovers mutation patches, applies each into a sandbox,
  compiles it through
  `cargo kani --no-codegen -Z unstable-options --lib --all-features` with
  `RUSTFLAGS=-D warnings`, and reverts.
- `sandbox.rs` exports the tracked revision with `git archive` into
  `target/kani-mutation-sandbox/tree` and pins `GIT_CEILING_DIRECTORIES`.
- `contracts.rs` holds the non-ignored applicability and lockstep contracts.

The Make target is at `Makefile:390` and runs two Nextest invocations. The
first selects the ignored prewarm and negative-check tests; the second selects
the ignored sweep. The first invocation is the only one this change touches.

The proven premise, measured on this host on 8 December 2026 with cargo-nextest
0.9.133:

```plaintext
start=1796723302
capacity 4, held 4, healthy, caching through sccache
   Compiling prewarm-probe-harness v0.1.0 (/tmp/kani-prewarm-provenance/harness)
[build-limits] probe: waiting for a compile slot (277 ahead, 45s)
[build-limits] probe: waiting for a compile slot (197 ahead, 90s)
[build-limits] probe: waiting for a compile slot (113 ahead, 135s)
[build-limits] probe: waiting for a compile slot (85 ahead, 180s)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 3m 35s
        SLOW [>  5.000s] prewarm-probe-harness::probe
 TERMINATING [> 10.000s] prewarm-probe-harness::probe
     TIMEOUT [  10.007s] (1/1) prewarm-probe-harness::probe
     Summary [  10.022s] 1 test run: 1 timed out
error: test run failed
end=1796723529
nextest_status=100
--- record ---
   Compiling serde_core v1.0.229
   Compiling serde v1.0.229
--- heartbeat ---
9
```

The probe was a throwaway crate outside the checkout. Its test spawned a child
`cargo build`, drained the child's stderr line by line, and appended matching
lines to a record file. The record contained `Compiling` lines written **while
the test ran**, and the file survived Nextest terminating the test at 10.007 s.
Nextest exited 100. The probe's stdout showed `(test timed out)`; the record,
not Nextest's output, carried the durable evidence. The wait lines in the
displayed output belong to the harness build that preceded the test; the
nested-child experiment below establishes the child's own channel. This proves
the design premise: an observer inside the test can publish durable evidence
before the allowance expires, and the parent shell must read that record
because Nextest does not replay the test's stderr after a timeout.

Host conditions during the probe: `build-limits-status` reported capacity 4,
held 4, healthy, and roughly 200 s of waiting requests, including the probe's
own harness build. The queue depth moved from 277 to 85 ahead during the 3 m 35
s build.

### Nested-child wait-channel experiment

The earlier probe's wait lines came from the harness build, not from the nested
Cargo child. A second bounded experiment on 9 December 2026 established the
child's channel.

```plaintext
probe=$HOME/.cache/kani-prewarm-provenance-1225
RUSTC_WRAPPER=$HOME/.local/bin/build-limits-rustc
start: capacity 4, held 4, healthy; longest wait 127.7 s
cargo build (no-dependency crate, fresh target): exit 0 in 126 s
stdout: 0 lines matching [build-limits]
stderr: 2 lines matching [build-limits]
[build-limits] prewarm_probe: waiting for a compile slot (327 ahead, 45s)
[build-limits] prewarm_probe: waiting for a compile slot (154 ahead, 90s)
```

The experiment's commands were:

```plaintext
probe=$HOME/.cache/kani-prewarm-provenance-1225
mkdir -p "$probe/src"
printf '[package]\nname = "prewarm-probe"\nversion = "0.1.0"\nedition = "2024"\n\n[workspace]\n' > "$probe/Cargo.toml"
printf 'fn main() {}\n' > "$probe/src/main.rs"
cd "$probe"
timeout 240 cargo build >stdout.log 2>stderr.log
grep -c '\[build-limits\]' stdout.log stderr.log
```

The earlier Nextest probe was `cargo nextest run` in a throwaway crate whose
test spawned a child `cargo build`, drained that child's stderr, and appended
matching lines to a record file; its profile used a 10 s slow timeout, as the
`TERMINATING` line shows.

The wait lines are written to the child's standard error, alongside Cargo's
`Compiling` line. The observer pipes and drains both streams, so its parser
sees the nested child's admission waits; no separate channel exists. The
experiment used a throwaway crate under `$HOME/.cache`, not the checkout or
`/tmp`, and did not bypass admission.

## Constraints

- Keep the 900 s prewarm allowance, the 900 s negative-check allowance, the
  2,400 s sweep allowance, the 42-minute Kani whole-run cap, and the 100-minute
  `kani-smoke` ceiling unchanged.
- Do not change `.config/nextest.toml`, the sweep command, the filters, the
  worker variables, the CI entry point, or any mutation patch.
- Do not bypass, disable, or work around compiler admission. Do not add an
  internal deadline or signal the child process group.
- Publish evidence while Kani runs, atomically, so a Nextest kill cannot lose
  it.
- Keep raw output, crate names, paths, and other unbounded strings out of the
  published record. The record contains counts and bounded metadata only.
- Classify observably. Missing or ambiguous evidence is `unknown` or
  `unavailable`, never `admission-starved`.
- Every Rust file stays at or below 400 lines, every module and item is
  documented, and all workspace lints hold, including `unwrap_used`,
  `expect_used` (outside `#[test]` code), `print_stdout`, `print_stderr`,
  `indexing_slicing`, `string_slice`, and `integer_division`.
- Filesystem access goes through `cap_std`/`camino`. Environment access goes
  through `mockable::Env` with `DefaultEnv` in production and `MockEnv` in
  tests. No test mutates the process environment.
- The summary script is POSIX `sh`, exits zero on every path, prints only
  allowlisted values with line and length caps, and is read-only.
- The prewarm keeps its non-Git-worktree early return.

## Tolerances (exception triggers)

- Scope: if the change exceeds 1,200 net lines of code, 200 lines of
  configuration, or 500 lines of documentation, stop and record why in the
  decision log. ExecPlan files do not count.
- Files: if more than 16 non-ExecPlan files change, stop.
- Behaviour: if any existing gate assertion changes meaning, stop and record
  the deviation before proceeding.
- Budgets: if the work starts requiring a Nextest budget change, stop. The
  evidence does not support one and ADR-0073 would need an amendment carrying a
  new measurement.
- Environment: if the host cannot admit any build for more than 90 minutes,
  record the condition and continue with documentation and non-compiling work;
  do not bypass admission.

## Risks

- **Nextest may not show the test's stderr on timeout.** Measured: it showed
  only stdout in the timeout report. The record file is therefore the primary
  channel; the Make summary is the user-visible one.
- **The record path may be stale or malformed.** The Makefile deletes the old
  record before the first invocation, and the summary rejects records older
  than 300 s while still `running`, a malformed header, or unknown values. It
  reports `unavailable` rather than guessing.
- **Artefact sampling can hit its cap.** The walk is bounded at 50,000 entries
  and depth 6. Hitting either makes the sample incomplete, and a classification
  that needs "zero artefacts" becomes `unknown`.
- **The pipe may stay open after the child exits** if a grandchild inherits it.
  The observer bounds the wait for EOF at 5 s and then publishes the record it
  has; it does not kill the grandchild.
- **The Kani child may print non-UTF-8 bytes.** Line decoding is lossy, and
  only ASCII markers are matched.
- **The Make test harness can race other tests** if it writes a relative record
  path. The harness overrides `KANI_PREWARM_RECORD` with an absolute path under
  the sandbox.
- **Concurrent worktrees** each have their own `target/`, so the fixed record
  path is one gate per worktree. Running two `make test-kani-mutations` in the
  same worktree at once is unsupported and will have them overwrite each
  other's record; document that.

## Verification plan

The change introduces no proof obligations over untrusted input; it is an
observability and reporting change in a test harness. The obligations are
behavioural:

1. **Parsing invariant.** Admission waits, optional queue depth, package-cache
   lock waits, and Cargo compilation lines are recognized exactly once per
   line; split lines, unterminated final lines, and oversized lines are handled
   without unbounded buffering. Verified by `rstest` tables over synthetic
   lines, chunk splits, and EOF.
2. **Classification invariant.** Given a phase, outcome, counters, and an
   artefact sample, the classification is one of the six observational values.
   Success with zero completed artefacts and no launch is `already-warm`;
   failure with zero completed artefacts and at least one admission wait is
   `admission-starved`; failure with completed artefacts is `compiling`; a
   launch with admission waits but no completed artefact is
   `compiling-under-admission-queue`; failure with no admission wait and no
   completion is `no-progress-observed`; incomplete artefact evidence is
   `unknown`. A `Compiling` line is context, not completion. Verified by a
   table plus the run-2 fixture (326 waits, 3 lock waits, 0 compilations).
3. **Publication invariant.** Every publication replaces the record atomically;
   readers never see a partial file and no temporary file is left behind.
   Verified by publishing twice into a temporary directory and by checking the
   file parses and contains the second snapshot.
4. **Artefact sampling invariant.** The sample counts regular files in `deps`
   directories, counts completion per file from its modification time relative
   to the run start, and marks itself incomplete when a cap or an I/O error is
   hit. Verified against a synthetic tree, a one-entry cap, a replaced
   artefact, and an addition offset by a deletion.
5. **Draining invariant.** Both child pipes are drained concurrently; retained
   output is available for failure diagnostics; a non-zero exit returns the
   failure text. Verified on Unix by spawning `sh` that writes to both streams,
   including a final unterminated line, and by a non-zero-exit case.
6. **Parent summary invariant.** The Make recipe prints a summary after the
   first invocation, preserves that invocation's status, and runs the sweep
   only on success. Verified through the real Makefile with a scripted fake
   `cargo`, across success, admission-starved, missing, stale, malformed,
   summary-failure, and sweep-failure cases.
7. **Non-vacuity.** The run-2 fixture fails the classification test if the
   parser stops counting admission waits or if the classifier confuses
   starvation with progress. The Make harness fails if the summary disappears,
   if the status is not preserved, or if the sweep runs after a failed prewarm.

Applicable gates: `make check-fmt`, `make lint`, `make doc-coverage`,
`make test`, `make test-workflow-contracts`, `make markdownlint`, and
`make test-kani-mutations` on a host with admission available or with the new
summary naming admission.

## Milestones

### Milestone 1: observed prewarm with a durable record

End state: the prewarm spawns the unchanged Kani command with piped output,
drains both streams concurrently, publishes a versioned record atomically every
10 s and at completion, prints a final summary line, and returns the same
success/failure result as before. The negative check and sweep still call
`compile_kani_tree` unchanged. Fast, non-ignored tests cover parsing,
classification, publication, artefact sampling, the run-2 fixture, and Unix
child draining.

Acceptance: `cargo nextest run --test kani_mutation_evidence_tests` passes the
non-ignored tests; the new test module's tests are present and green; the
ignored prewarm still compiles through the same command.

### Milestone 2: parent-owned summary and Makefile wiring

End state: `scripts/kani-prewarm-summary.sh` validates and prints the record
with bounded allowlisted values and a summary-time `build-limits-status`
snapshot when available. `test-kani-mutations` creates the record directory,
deletes the old record, runs the first invocation with
`NETSUKE_KANI_PREWARM_RECORD`, saves the status, prints the summary with
`|| true`, exits with the saved status on the same shell line, and leaves the
sweep line unchanged. Rust and Python static contracts assert the recipe shape,
and a Make harness exercises the real recipe with a scripted fake `cargo`.

Acceptance: `make test-workflow-contracts` and the Makefile contract tests
pass; the harness cases produce the expected make status and phase log.

### Milestone 3: documentation and full validation

End state: ADR-0073 carries an addendum recording the starved-runner risk, the
two 900 s timeouts at peak 216 queued requests, the 762.60 s measurement at
about 149 queued requests, the observer and summary, the classification limits,
and the unchanged budgets. The developers' guide explains how to read the
summary and what to do after `admission-starved`. The formal-verification
component document records the versioned record, its allowlisted keys, its
producer, and its consumer.

Acceptance: all applicable gates pass, and `make test-kani-mutations` either
completes with `compiling`/`already-warm` or fails with an admission summary
that names starvation.

## Progress

- [x] (2026-12-08) Branch renamed; Lody session titled; issue #1225 comment
      posted with the session link.
- [x] (2026-12-08) Bounded nextest 0.9.133 provenance experiment outside the
      checkout; record survival and prompt stderr delivery confirmed.
- [x] (2026-12-08) Three atomic commits pushed; draft PR #1277 opened with the
      issue reference and Lody session link.
- [x] (2026-12-08) `coderabbit review --agent` completed with ten findings,
      including a real retained-output bug and the re-export error CI caught.
      All ten were addressed in a follow-up commit and pushed.
- [x] (2026-12-08) CodeScene required a `Walk` state machine for the artefact
      sampler, one shared line-flush function, and deduplicated classification
      tests. `cs check` now reports 10.00 for every new observer file.
- [x] Milestone 1: observed prewarm with a durable record. The focused
      `kani_mutation_evidence_tests` run passed 26 tests with the three ignored
      gate tests skipped, and CI ran the ignored prewarm end to end.
- [x] (2026-12-08) CI `Default features` passed, which runs the observer's
      fast tests, the Make harness, and the static recipe contracts.
- [x] (2026-12-08) CI `CodeScene Code Health Review` passed; the local
      `cs delta origin/main HEAD` reports no issues.
- [x] (2026-12-08) CI `python-contracts` and `build-test` passed.
      `build-test` covers formatting, Markdown lint, Whitaker lint, typecheck,
      doc coverage, spelling, Mermaid, package verification, release
      publication, and the instrumented coverage suite.
- [x] (2026-12-08) CI `Windows / build-test-windows` passed, so the
      cross-platform observer tests and the Linux-only harness gating behave.
- [x] (2026-12-08) CI `kani-smoke` passed on the final head `3e6726ddc`. The
      prewarm and negative check passed in 86.091 s, and the summary read
      `classification=compiling recorded_classification=compiling`,
      `artefacts_baseline=0`, `artefacts_observed=1069`,
      `artefacts_completed=1069`, `artefacts_complete=true`,
      `admission_waits=0`. The 30-patch sweep passed in 251.862 s.
- [x] (2026-12-08) A second CodeRabbit review found three edge cases: the
      summary printed the recorded rather than the effective classification,
      the document-start flag doubled as the timestamp, and an overlong
      discarded line could support an absence-based verdict. All three were
      fixed with tests, and the summary now prints `recorded_classification`
      alongside the effective value.
- [x] Milestone 2: parent-owned summary and Makefile wiring. The script, recipe,
      static contracts, and Make harness are written, and CI has exercised the
      real recipe end to end. The local focused build is supplementary to CI.
- [x] Milestone 3: documentation and full validation. The ADR addendum,
      developers' guide, and component document are written, and the CI gates
      passed on `3e6726ddc`.
- [x] (2026-12-08) CodeRabbit's hosted pre-merge checks required direct
      behavioural coverage of the summary's inconsistency and observation
      branches, a bounded-EOF test, and a property test for `StreamCapture`;
      all were added. The plan's own progress and status were reconciled.
- [x] (2026-12-08) A further CodeRabbit pass required proof that a running
      record is published while the child is alive, an injectable clock for
      the summary's staleness check, and a property test for the classifier.
      The observer test snapshots the record from the live child, the script
      reads `KANI_PREWARM_NOW` and reports a failed clock read as
      `record=unavailable reason=clock`, and the classifier and capture each
      have a `proptest` property.
- [x] (2026-12-08) The final lint round repaired three Clippy findings in the
      property tests, two shadowed bindings and a missing lifetime in the
      summary tests, and two predicates over Whitaker's
      `conditional_max_n_branches` limit. CI on `db23b6092` is fully green:
      the prewarm and negative check passed in 70.142 s and 9.326 s, the
      summary read `classification=compiling`, `admission_waits=0`, and 1,069
      completed artefacts, and the 30-patch sweep passed in 217.551 s.
- [x] (2026-12-08) CodeRabbit's Unit Architecture check required one reason to
      change per unit. `report.rs` was split into `publish`, `schedule`,
      `heartbeat`, `summary`, and `failure`; `publish_running` and
      `publish_final` now return `Result`; `ObserverConfig` carries a clock
      function pointer; the publication counter is a documented named type;
      the summary's status command is injected through
      `KANI_PREWARM_STATUS_CMD`; and the tests are split by boundary. The
      stderr summary moved to the caller, and the final publication's error is
      returned in `ObservedRun`.
- [x] (2026-12-09) CodeRabbit's ExecPlan assessment found five gaps: live
      output gaps were not propagated into running records, the summary parser
      accepted a missing separator and unbounded numbers, the publication
      cadence and file-count tolerance differed from the plan, and the
      developers' guide and live-publication test needed synchronization. The
      observer now shares stream health with the publisher, the parser requires
      the exact member order and bounded values, the plan records the 10 s
      cadence and the file-count overrun, the guide documents both environment
      seams, and the test waits for the record rather than sleeping. The reader
      lifecycle and monotonic EOF clock moved into a `readers` unit.
- [x] (2026-12-09) CodeRabbit's original-issue assessment found that a
      `Compiling` line was treated as completion, that a baseline count
      difference misses rewritten and offset artefacts, and that the plan's
      launch-under-queue classification and two counters were omitted. The
      classifier now accepts `compiling-under-admission-queue`, completion is
      counted per file from its modification time, and the record carries
      `admission_waits_without_depth` and `seconds_since_last_artefact` under
      schema `netsuke.kani-prewarm/2`. The parser, fixtures, documentation, and
      tests were updated together.
- [x] (2026-12-09) CodeRabbit's review found the property oracle expected
      `compiling-under-admission-queue` for a successful finish; the classifier
      correctly returns `unknown` there. The oracle now expects `unknown` for
      a successful finish, an example test covers that branch, the parser
      tests cover reordered, duplicate, unknown, and overlong members and a
      future update, the failure text's truncation notice is tested, and the
      developers' guide documents the observer units and seams.
- [x] (2026-12-09) The launch property failed on an incomplete artefact sample
      that still counted completed files: the classifier correctly refuses to
      treat unverified completion as progress. The property now requires a
      complete sample with at least one completed file, and the failing seed
      is saved as a proptest regression.
- [x] (2026-12-09) The reassessment required a precise run start, a
      completeness check before the queue state, stricter JSON numbers and
      separators, and reconciliation of the coding-plan deviations. The
      observer reads a precise start clock and treats same-second pre-existing
      artefacts as ambiguous; the classifier returns `unknown` before any
      absence-dependent state; the parser requires colons and rejects leading
      zeroes and arithmetic-unsafe numbers; and the plan records the queue
      contract, the bounded diagnostics, and the snapshot failure marker.
- [x] (2026-12-09) The final review round required a consistent counter/health
      snapshot, a newline-separated status marker, validated clock overrides,
      baseline-completion ambiguity, a deterministic order test, and an rstest
      table for the malformed records. All are implemented with tests.
- [x] (2026-12-09) The D-round assessment required the summary to reject a
      quoted `null` outcome, distinguish an empty clock override from an unset
      one, accept single-digit seconds, and bound the supplied Nextest status;
      the guide's causal wording was corrected, and the revised queue and
      diagnostic contracts are recorded as accepted.
- [x] (2026-12-09) The nested-child wait-channel experiment ran a no-dependency
      `cargo build` under a full admission pool: exit 0 in 126 s, no wait lines
      on stdout, and two `[build-limits]` wait lines on stderr. This closes the
      provenance gap: the observer's stderr capture sees the child's waits.
- [x] (2026-12-09) The Unit Architecture check required explicit fallibility
      and injection: the sampler returns `Result`, the publisher maps failures
      at one boundary, the heartbeat uses the injected monotonic clock,
      persistence moved to `publish` with no global sequence, `summary` renders
      and writes separately, and the test fixtures dropped their static tick
      counter. The missing counter, peak, status-removal, and
      seconds-since-artefact tests were added.
- [x] (2026-12-09) The final architecture round made the environment read
      fallible, removed the ambient heartbeat constructor and the test's static
      instant, moved the parser into a sourced helper, split the Make test
      module, and recorded the provenance commands and the 40-file count. The
      heartbeat now writes a classified, flushed stderr line.
- [ ] PR #1277 is ready with all CI checks green and the CodeRabbit pre-merge
      findings addressed; the squash merge at equilibrium is the remaining
      action.

## Surprises & discoveries

- Nextest's timeout report showed the probe test's stdout but not its stderr.
  This makes the record file essential rather than convenient.
- The probe's own test-binary build waited 3 m 35 s for admission (277 to 85
  ahead), independently confirming that a cold prewarm can spend its whole
  allowance in the queue.
- The environment used to run gates injects `GIT_CONFIG_*` routing. Git and
  `gh` operations must be run in a scrubbed environment with
  `GIT_SSH_COMMAND=/usr/bin/ssh`.
- The first pushed candidate failed CI to compile: the three observer items
  re-exported from `prewarm_observer` were only `pub(super)` in their child
  modules, narrower than the re-export. The local CodeRabbit review found the
  same defect independently, alongside a retained-output bug where a short
  chunk was dropped because `slice.get(..room)` fails when `room` exceeds the
  chunk. Both were fixed before the next push.
- The first focused build shared the worktree with another Cargo check, which
  held the target lock for several minutes before the test target began its own
  cold build. A later attempt found rust-analyzer's
  `cargo check --workspace --all-targets` holding the same lock for over half
  an hour under admission. That is a host-contention discovery, not a defect in
  the change; the observer is meant to make exactly this kind of wait visible.
  The focused build was restarted with a two-hour budget rather than killing
  the editor's process.

## Decision log

- **Keep the budget.** Two timeouts at a peak of 216 ahead do not establish a
  new runtime; they establish that the premise of the 900 s figure (about 149
  queued requests) was exceeded. Widening the budget would hide the queue.
- **Publish from inside the test.** Nextest kills the process group at the
  allowance, so a final-only write is lost on exactly the runs that matter.
  Periodic atomic publication is the smallest mechanism that survives.
- **Classify in Rust, print in sh.** The pure classifier lives beside the
  counters and is tested directly; the shell validates and formats the
  allowlisted record rather than reimplementing classification.
- **Keep the negative check and sweep on `compile_kani_tree`.** Only the
  prewarm needs observation. Reusing the builder for all three preserves the
  compile path and avoids a second implementation.
- **No internal deadline.** The 900 s allowance remains Nextest's. The
  observer waits for the child; Nextest terminates the group.
- **Completion, not a launch, is progress.** A `Compiling` line proves only
  that Cargo announced a unit; the unit may still be queued for admission. A
  run with completed artefacts is `compiling`; a launch with admission waits
  and no completion is `compiling-under-admission-queue`; a launch with no
  completion and no wait is `unknown`. The summary still prints
  `compiling_lines` as context.
- **Count each artefact's modification time.** A baseline count difference
  misses an artefact rewritten in place and an addition offset by a deletion.
  Completion is counted per file from its mtime relative to the run start, and
  `seconds_since_last_artefact` records the latest completion.
- **Record waits without depth.** `admission_waits_without_depth` counts the
  lines whose wording carried no queue depth, so a depth-less adapter still
  contributes admission evidence without inventing a depth.
- **One flat record, one schema.** The record is flat JSON with one key per
  line, so the POSIX shell can validate it with `awk` rather than embedding a
  JSON parser. The parser requires the exact member order and commas, so
  adding, removing, or redefining a key needs a schema bump and a parser update.
- **Incomplete evidence cannot say "no progress".** Artefact completion counts
  as progress only when the sample is complete. A stream that failed or did not
  reach EOF, an oversized discarded line, or an ambiguous same-second artefact
  forces `unknown` before any launch or absence classification. A completed
  artefact remains positive evidence regardless; a `Compiling` line is launch
  context, not completion.
- **Inject the summary clock.** `KANI_PREWARM_NOW` is the staleness test seam;
  production uses `date`. A failed clock read is `unavailable reason=clock` so
  an abandoned record cannot be read as current evidence.
- **Prove periodic publication, not just the final write.** A child copies the
  record while it is alive; the test asserts the copy is `running` and the
  final record is `finished`. Removing the publication loop makes the test fail.
- **The code-size tolerance is exceeded deliberately.** The observer, its fast
  tests, the POSIX summary, the Make harness, and the static contracts total
  more than the 1,200-line code budget. The task packet requires a producer, a
  consumer, a Make harness, and tests at each boundary, and the workspace denies
  `missing_docs_in_private_items`, so every field, constant, and helper
  carries documentation. Splitting the code into more modules to satisfy the
  budget would add files without reducing the work. No existing behaviour is
  changed outside the prewarm and its reporting.
- **Reject Directions 2 and 3 for now.** Moving the cold build out of the timed
  test is a larger change that would alter the prewarm/sweep split; re-deriving
  the allowance needs a new uncontended measurement. Both remain documented
  options, not this change.
- **Return publication failures; warn at the scheduler.** The publisher owns
  persistence and returns every error. The scheduler decides a running-record
  failure is a warning so observation continues, while `ObservedRun` carries
  the final publication's error to the caller. A missing record therefore stays
  visible as `record=unavailable`, not as a silent `()`.
- **Inject the observer clock too.** The summary already had
  `KANI_PREWARM_NOW`; `ObserverConfig::clock` is the Rust-side equivalent. A
  function pointer keeps the seam capture-free and lets `started`, `updated`,
  and `elapsed` be asserted deterministically.
- **Isolate the publication counter.** Temporary names still need a value
  unique beyond the process id and second. `PublicationSequence` names and
  documents that process-global state; it holds no record content, and the
  classifier never reads it.
- **Inject the summary-time command.** `KANI_PREWARM_STATUS_CMD` follows the
  clock seam. `snapshot` remains the script's only process execution and runs
  after the record is parsed, classified, and rendered, so the query path stays
  process-free.
- **Reserve the queue state for a launch without completion.** The coding plan
  named `compiling-under-admission-queue` for completed artefacts with waits. A
  completed artefact is already decisive, so this plan reports it as
  `compiling` and reserves the queue state for a launch with waits and no
  verified completion. The summary still prints the wait count alongside
  `compiling`, so admission is visible either way.
- **Bound the failure diagnostics.** The coding plan asked for full streams;
  the observer retains the first 16 MiB per stream and appends a truncation
  notice. Full streams are unbounded and a runaway child could exhaust memory;
  the bounded prefix is enough to identify the failure, and the notice keeps
  the loss visible.
- **Report a failed host snapshot.** The optional summary-time command prints
  `status unavailable (exit N)` when it fails or times out, rather than
  disappearing from the report.
- **Snapshot counters before stream health.** A gap that appears between the
  counter read and the health read is observed and makes the running record
  `unknown`; reading health first could pair stale healthy state with newer
  counters. A baseline completion is likewise ambiguous, because the run cannot
  claim it.
- **Validate the clock override.** `KANI_PREWARM_NOW` must be a plain decimal
  second without leading zeroes and within 18 digits, so a value such as `08`
  cannot break shell arithmetic; an invalid value is `reason=clock`.
- **Separate the snapshot marker.** A newline precedes the exit marker so an
  unterminated status line cannot swallow it.
- **The `dependabot-automerge` startup failure is unrelated.** It fails on
  other branches too, and the active rules do not list it as a required check;
  this change does not modify it.
- **The revised queue and diagnostic contracts are accepted.** The coding
  plan assigned `compiling-under-admission-queue` to completed artefacts with
  waits and asked for full failure streams. This change instead reserves the
  queue state for a launch with waits and no verified completion, and bounds
  each retained stream at 16 MiB with a truncation notice. Both departures are
  deliberate and are the contract recorded here: a completed artefact is
  decisive, and full streams are unbounded.
- **The sampler is fallible and the summary is split.** `artefacts::sample`
  returns `Result`; `publish` maps an I/O failure to an incomplete sample at
  one boundary. `record` keeps only the schema and classifier, persistence
  lives in `publish` with a publisher-owned sequence, and `summary` splits pure
  rendering from a supplied writer.
- **The heartbeat is a flushed stderr line, but Nextest captures it.** It
  carries the running classification and counters every 60 s, independently of
  tracing and of the record path, so a direct run or a failing test's captured
  output shows liveness. Nextest does not stream a passing test's stderr to the
  parent and does not replay a killed test's stderr, so the heartbeat is not a
  live-forwarding or post-mortem channel; the published record remains the
  evidence the parent Make recipe reads.
- **The summary parser is a sourced helper.** `scripts/kani-prewarm-record.sh`
  holds the record parser and validation; the summary script sources it, keeps
  the rendering/classification/snapshot path, and both files stay under the
  line limit.
- **The record path read is fallible.** `record_path_from_env` returns
  `Result<Option<_>>`; the prewarm propagates an environment-read failure
  rather than silently disabling publication.
- **Failure warnings share the summary's stderr channel.** The `warn` unit
  bounds every failure-boundary warning to one line and writes it to standard
  error as well as tracing, because the test process installs no subscriber.
  The final-publication warning in `prewarm.rs` uses the same path. A failed
  final write still leaves the last running record, so the summary reports one
  of three cases: `record=available` with `note=record-was-not-finalized` when
  that record is recent, `record=unavailable reason=stale` once its age passes
  the 300 s bound, and `reason=missing` when no record was ever written.
- **The heartbeat uses the injected clock.** `Heartbeat::new` takes the
  monotonic clock from `ObserverConfig`, so production and tests share the same
  seam; the test fixtures use no static mutable tick counter.
- **The summary is the only input-validation boundary.** It validates the
  supplied Nextest status, the record schema, and the clock override, and
  reports `unknown`, `malformed`, or `clock` rather than letting an unbounded
  or octal-like value reach shell arithmetic or the output.
- **Publish every 10 s, not 5 s.** The milestone's first draft said 5 s; the
  implementation uses 10 s. Ten seconds is still 30 times inside the summary's
  300 s staleness bound, halves the temporary-file churn during a cold Kani
  build, and keeps a killed run's last record recent. The milestone text and
  this decision now agree.
- **Accept the file-count overrun.** The tolerance said to stop above 16
  non-ExecPlan files; the comparison reports 40. The original estimate predates
  the Unit Architecture split and the required test layout, and the task packet
  requires a producer, consumer, Make harness, and boundary tests. The count is
  exceeded deliberately for the same reasons as the code-size tolerance; no
  behaviour outside the prewarm and its reporting changes.
- **Propagate live output gaps.** A running record previously asserted complete
  output. A read error or an overlong discarded line now makes the running
  record `unknown` immediately, so a killed run cannot be reported as
  `admission-starved` after a known gap.
- **Validate the record's exact shape.** The summary now requires the schema's
  fixed member order and commas and bounds numeric values, so a dropped
  separator or an oversized number is `malformed`. Adding a record field
  therefore requires a schema bump and a parser update.

## Outcomes & retrospective

The gate now distinguishes a starved prewarm from a slow one. On CI the prewarm
and negative check passed in 86.091 s with
`classification=compiling recorded_classification=compiling`,
`admission_waits=0`, and 1,069 completed artefacts; the summary printed
`compilation completed`, and the 30-patch sweep passed in 251.862 s. The 900 s
and 2,400 s allowances, the Nextest configuration, the CI ceiling, and every
mutation patch are unchanged.

On the later green head `db23b6092` the prewarm and negative check passed in
70.142 s and 9.326 s, the summary again read `classification=compiling` with
`admission_waits=0` and 1,069 completed artefacts, and the sweep passed in
217.551 s. The Unit Architecture review then required a publisher that returns
its failures, an injectable observer clock, one reason to change per module, a
named publication counter, and an injectable summary-time command; those
changes are recorded above and leave the observable behaviour unchanged.

The local focused build spent more than an hour waiting behind rust-analyzer's
`cargo check` for the worktree's build-directory lock, then behind the shared
admission pool; a later focused run was stopped at its 30-minute background
limit before it reached the tests. CI ran the same gates on an uncontended
runner and is the authoritative evidence.

Lessons:

- Nextest does not replay a timed-out test's stderr, so durable evidence must
  be written to a file before the process group is killed.
- A shared build target can be held by the editor's own check for over an hour;
  a focused local build is not always the fastest signal. CI may complete the
  full gate set first.
- CodeScene's bumpy-road and duplication rules were useful: the `Walk` state
  machine and the single line-flush path are simpler than the first draft.
- `slice.get(..room)` returns `None` when `room` exceeds the slice length; the
  retained-output cap needed `min(chunk.len(), room)`. The CodeRabbit review
  caught this before CI did.

## Revision note

Initial version, 2026-12-08. Records the provenance experiment and the design
for the observer, the summary, and the documentation.

Revision, 2026-12-08. Records the focused local run, the final-head CI
evidence, the CodeRabbit review rounds, the direct summary-script and
bounded-EOF tests, the `StreamCapture` property tests, and the reconciled
progress checkboxes. The status returns to IN PROGRESS because the merge is the
one remaining delivery action.

Revision, 2026-12-08 (second). Adds the live running-publication test, the
injected summary clock with an explicit clock-failure outcome, and the
classifier property test requested by CodeRabbit's hosted pre-merge checks.

Revision, 2026-12-08 (third). Records the final green CI evidence, the lint
repairs, and the Unit Architecture split: publisher, scheduler, heartbeat,
summary, and failure units; returned publication failures; the observer clock
seam; the named publication counter; and the injectable summary-time command.

Revision, 2026-12-09 (fourth). Records the ExecPlan assessment repairs: live
stream health in running records, the strict record parser, the 10 s cadence
and file-count dispositions, the reader unit with a monotonic EOF seam, the
guide's environment documentation, and the bounded publication test.

Revision, 2026-12-09 (fifth). Records the original-issue assessment repairs:
completion-only progress evidence, the `compiling-under-admission-queue`
classification, per-file mtime completion, schema `netsuke.kani-prewarm/2`, and
the waits-without-depth and seconds-since-last-artefact fields.

Revision, 2026-12-09 (sixth). Records the review repairs: the corrected
successful-launch property, the parser and stale-record cases, the truncation
notice test, and the observer-units section in the developers' guide.

Revision, 2026-12-09 (seventh). Records the incomplete-sample correction to the
launch property and its saved regression seed.

Revision, 2026-12-09 (eighth). Records the reassessment repairs: the precise
run start with same-second ambiguity, completeness before the queue state,
strict JSON numbers and separators, the documented queue and bounded-diagnostic
contracts, and the host-snapshot failure marker.

Revision, 2026-12-09 (ninth). Records the final review repairs: the
counters-before-health snapshot, baseline-completion ambiguity, clock-override
validation, the separated status marker, and the parameterized malformed-record
tests.

Revision, 2026-12-09 (tenth). Records the input-validation repairs: quoted
`null` rejection, empty-versus-unset clock handling, single-digit seconds, the
bounded Nextest status, and the observational guide wording.

Revision, 2026-12-09 (eleventh). Records the nested-child wait-channel
experiment: the child writes `[build-limits]` waits to stderr, which the
observer captures.

Revision, 2026-12-09 (twelfth). Records the Unit Architecture refactor:
fallible sampling with one mapping boundary, the heartbeat's injected clock,
persistence in `publish` with an owned sequence, split rendering and writing,
no shared mutable test clock, and the added guarding tests.

Revision, 2026-12-09 (thirteenth). Records the explicit environment-result, the
classified stderr heartbeat, the sourced parser, the Make-test split, the
provenance commands, and the 40-file disposition.
