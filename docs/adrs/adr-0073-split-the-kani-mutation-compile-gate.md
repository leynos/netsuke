# Architectural decision record (ADR) 0073: Split the Kani mutation compile gate

## Status

Accepted on 2026-11-06. The Kani mutation compile gate runs as a prewarm, a
negative-compile check, and a patch sweep, in two Nextest invocations under a
Nextest profile dedicated to it: 900 s for the prewarm and the negative check,
and 2,400 s for the sweep. Amends
[ADR-0059](adr-0059-keep-compile-time-contracts-out-of-timed-tests.md).

## Date

2026-11-06

## Context and Problem Statement

[ADR-0059](adr-0059-keep-compile-time-contracts-out-of-timed-tests.md) left one
build-capable test in the `nested-cargo-builds` group: the `#[ignore]`-gated
mutation compile gate, which applied every patch under
`docs/verification/mutations/`, compiled the patched tree through the Kani
frontend, and reverted it. It carried a 600 s allowance, the largest in
`.config/nextest.toml`.

That single invocation paid two costs in one budget. The first patch compiled
against a cold target directory, so the dependency build was charged to the
same test that then swept the patches. The measured spread shows the budget was
not the cost: the gate passed at 257.7 s and 261.5 s, failed at 300.008 s on a
head whose only diff was eight lines of Markdown, passed at 480.264 s on one
base, and reached its 600.019 s cap on the rebased base (CI runs 41782146443
and 41826968891). A margin of 38 s on a 300 s cap is the difference between one
runner and another, not a budget.

The gate also had no negative control. It asserted that every patch compiles,
and that assertion is only meaningful while the same compile path can fail. The
gate compiles with `cargo kani --no-codegen -Z unstable-options` rather than
`cargo check`, because a fault behind `#[cfg(kani)]` is invisible to
`cargo check`; if `--no-codegen` ever stopped type-checking, every patch would
look healthy and the gate would prove nothing.

## Decision Drivers

- The cold dependency build must not consume the patch sweep's allowance.
- The sweep's "every patch compiles" result must not be vacuous.
- The whole gate must stay inside the `kani-smoke` job's `timeout-minutes`,
  which is an outer backstop rather than a promise. The per-test allowances
  bound each test's own duration and do not add up to a guaranteed combined
  bound; the ceiling has to contain both whole-run caps rather than one.
- No test the default suite runs may start a Cargo build (ADR-0059).

## Options Considered

### Option A: Widen the single invocation's allowance again

Raising the one test's allowance to 900 s would have covered the observed 600
s, but it leaves the cold build and the sweep sharing one budget, so the next
runner that is slower at either cost fails the same way. It also leaves the
gate without a negative control.

### Option B: Split the invocation and add a negative check

Run the cold build as its own `#[ignore]`-gated prewarm, then the patch sweep
in a second Nextest invocation against the same sandbox path and target
directory. Add a third test, in the prewarm's invocation, that compiles the
unmodified sandbox and then two deliberately broken trees, one fault visible to
`cargo check` and one behind `#[cfg(kani)]`, and requires the compile path to
reject each.

### Option C: Move the gate out of Nextest entirely

A Makefile target that shells out to `cargo kani` per patch would remove the
per-test allowance question, but it would also remove the test harness that
discovers patches, checks they apply, and reverts them fallibly. The gate's
value is that it is a test with assertions, not a shell loop.

## Decision Outcome

Option B. `make test-kani-mutations` runs two Nextest invocations:

1. `prewarm::prewarm_kani_mutation_target` and
   `negative::compile_kani_tree_rejects_trees_that_do_not_compile`, which share
   the cold build and the negative control.
2. `compile_guard::every_patched_tree_compiles_under_denied_warnings`, the
   patch sweep, which now starts against a warm target.

The prewarm and the negative check carry 900 s each and the sweep 2,400 s, all
of them under `[profile.kani]` in `.config/nextest.toml`, and all three hold the
`nested-cargo-builds` group. The negative check seeds its faults into the
sandbox library root, so the `#[cfg(kani)]` fault is parsed by the Kani
frontend and the ordinary fault by any frontend; each rejection must name the
seeded marker, so a rejection for an unrelated reason fails the test. The
unmodified tree is compiled first, so a rejection cannot be explained by a
sandbox that never built.

`make test-kani-mutations` selects the profile explicitly with
`--profile kani`, so these invocations receive its 2,520 s whole-run cap, which
sits above every allowance they carry, and each of the two invocations is
bounded by that cap separately. The job's `timeout-minutes` therefore has to
contain two caps, and the 2026-11-05 reassessment in ADR-0059 records the
arithmetic. The coverage lanes keep their 960 s cap and their 300 s per-test
allowance, so no Kani allowance reaches a lane that does not select the profile.

## Known Risks and Limitations

- The negative check compiles three trees, so it adds two compiles to the
  prewarm's invocation. They reuse the warm target, but a cold runner pays for
  them inside the negative check's own 900 s allowance; the shared target
  shortens them rather than granting the check a second budget.
- The seeded faults are appended to `src/lib.rs`, so a future change that makes
  the library root a thin re-export module would need the faults moved to
  whichever module the Kani frontend actually parses.
- The gate still cannot prove that a patch's fault is the one its harness
  detects; it proves only that the patched tree compiles. That is the
  pre-existing boundary, unchanged here.

## Addendum, 2026-11-13: the job ceiling is 100 minutes

The decision above is unchanged. This records the arithmetic that sets the
job's outer bound now that the gate runs under its own Nextest profile.

_Decision Drivers_ and _Decision Outcome_ describe a job ceiling that contains
the gate. Two things have moved since they were written. The gate now selects
`--profile kani`, so each of its two invocations receives a 2,520 s whole-run
cap rather than no cap at all, and the ceiling therefore has to contain two
caps rather than one. The gate's third test, the negative check, shares the
first invocation instead of adding one.

Run 41840367244 spent 824 s before nextest started the mutation test, and the
job's finalization costs 7 s. Two capped runs plus that setup and finalization
total 5,871 s. The 100-minute ceiling is 6,000 s, which leaves 129 s for runner
variance and post-step reporting. Sizing the ceiling from a single cap would
cancel the job while the second invocation was still reporting, and a
cancellation discards the log that explains the overrun.

The per-test allowances do not enter that sum. Each bounds one test's own
duration and they do not add up to a budget, so the job timeout remains the
backstop for a gate that has hung rather than a cost the ceiling contains.

## Addendum, 2026-12-08: compile-admission starvation is reported, not inferred

The decision above is unchanged. This addendum records a reporting gap found on
25 November 2026 and the evidence mechanism that closes it without changing any
allowance.

### The gap

Two consecutive runs of `make test-kani-mutations` on branch
`issue-1038-exclude-kani-only-graph-implementations-from-ordinary-mutation-selection`
at `4f668de8a` ended at 900.080 s and 900.089 s with the same `TIMEOUT`. They
meant opposite things. Run 1 printed 372 `Compiling` lines and still ran out of
time. Run 2 printed none: every compilation unit queued and none was admitted,
so the allowance expired with the target essentially untouched relative to
where run 1 left it. Both logs carried 326 admission-wait events, and the
deepest queue depth seen was 216 ahead. Run 2 also recorded three package-cache
lock waits.

`build-limits-status` reported capacity 4, held 4, healthy, caching through
sccache, with roughly 220 to 383 requests waiting from several agents' builds.
The supervisor was healthy; this was queueing, and queueing is the shared
pool's intended behaviour. The defect was that a timed test could not tell it
from a slow build.

The 900 s allowance's provenance is a measurement at about 149 queued `rustc`
requests (762.60 s). Both runs exceeded that contention premise, and nothing
checked or reported the premise at run time.

### What changed

The prewarm now observes its own child. `prewarm_observer` spawns the same
`cargo kani` command that `compile_kani_tree` builds, drains both output
streams concurrently, counts admission waits, the deepest optional queue depth,
package-cache lock waits, and Cargo `Compiling` lines, samples completed
artefacts in `deps` directories with a bounded walk, and atomically replaces a
versioned JSON record while the child runs. The record survives the Nextest
process-group kill because it is written every 10 s, not only at completion.
The observer installs no deadline and signals no process group.

The Make recipe deletes any previous record, runs the first Nextest invocation
with the record path in the child environment, saves that invocation's status,
prints `scripts/kani-prewarm-summary.sh`, and exits with the saved status. The
summary runs on every path and exits zero; the gate's verdict remains
Nextest's. The sweep line, all three per-test allowances, the Kani whole-run
cap, the 100-minute job ceiling, and every mutation patch are unchanged.

The summary classifies observably:

- `already-warm` for a successful run with no completed artefact and no
  `Compiling` line;
- `compiling` for any run with a completed artefact (a `Compiling` line reports
  a launch, not completion);
- `compiling-under-admission-queue` for a killed run that launched a unit
  while admission waits were seen but completed no artefact;
- `admission-starved` for a failed or killed run with no progress and at least
  one admission wait;
- `no-progress-observed` for a failed or killed run with no progress and no
  admission wait; and
- `unknown` when the artefact sample was truncated, a launch completed no
  artefact and no wait explains it, or the record and Nextest's status disagree.

Missing, stale, or malformed records are reported as `unavailable`, never as
starvation. The classifications name what was observed, not why it happened.
The summary also prints a bounded `build-limits-status` snapshot labelled with
its summary-time provenance when `timeout` is available; that snapshot
describes the host after the run, not during it. A status command that fails or
times out is reported as `status unavailable (exit N)` rather than omitted.
Retained failure output is capped at the first 16 MiB per stream, with a
truncation notice appended when the cap dropped bytes; the full streams would
be unbounded.

### Rejected for now

Moving the cold dependency build out of the timed test (Direction 2) would
re-open the prewarm/sweep split and is a larger change than the evidence
warrants. Re-deriving the allowance from a new contention premise (Direction 3)
needs an uncontended measurement this evidence does not contain; widening the
budget from a starved run would hide the queue. Both remain options if the
observer later shows the gate cannot complete at the recorded premise.

### Limits

- One gate per worktree. The record path is fixed at
  `target/kani-mutation-prewarm/record.json`, so two runs in one worktree at
  the same time overwrite each other's evidence.
- The record carries counts and bounded metadata only; child output, crate
  names, and paths never enter it.
- A run killed before the first 10 s publication has no record. The summary
  then reports `unavailable`, which is honest but not attributable.
- The observation is host-dependent: admission-wait wording comes from the
  build-limits adapter, and a missing queue depth still counts as an admission
  wait.

## References

- [ADR-0059](adr-0059-keep-compile-time-contracts-out-of-timed-tests.md) placed
  compile-time contracts in the build graph and left this gate as the group's
  only member.
- [`Makefile`](../../Makefile) defines `test-kani-mutations`.
- [`.config/nextest.toml`](../../.config/nextest.toml) carries the three
  allowances.
- [`tests/kani_mutation_evidence_tests/`](../../tests/kani_mutation_evidence_tests)
  holds the prewarm, negative check, and sweep.
- [`tests/kani_mutation_evidence_tests/prewarm_observer/`](../../tests/kani_mutation_evidence_tests/prewarm_observer)
  produces the versioned evidence record.
- [`scripts/kani-prewarm-summary.sh`](../../scripts/kani-prewarm-summary.sh)
  validates and prints it for the Make recipe.
- [`docs/developers-guide.md`](../developers-guide.md), section "Test timeouts:
  the tiers this repository sets", states the arithmetic.
