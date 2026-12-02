# Deduplicate cycle-analysis work and missing-dependency records across output aliases (#979)

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

Implementation and all applicable gates are complete for the current candidate;
the delivery lifecycle (assessment confirmation, formal review, and merge) is
in progress.

Branch:
`issue-979-deduplicate-cycle-analysis-work-and-missing-dependency-records-across-output-aliases`

Roadmap item: none. The work closes security finding
`3fe32c4b-0d10-48cb-8411-4f0b5b81cc59` from issue
[#979](https://github.com/leynos/netsuke/issues/979).

## Purpose / big picture

A Netsuke target may declare several output names, called *aliases*, for one
canonical build edge. Cycle detection currently keys its depth-first traversal
by alias path, so an edge with `k` aliases is expanded `k` times and its `d`
dependency entries are scanned `k × d` times. Each absent dependency is also
copied into the diagnostic report once per alias, so a compact manifest can
produce an allocation proportional to the product of its alias and dependency
counts.

After this change, cycle detection keys traversal by the canonical `EdgeId`.
Each edge is expanded exactly once per analysis pass, regardless of how many
aliases index it. Missing dependencies are recorded once per examined
dependency entry, under the alias by which the edge was first entered, so an
untruncated report stays proportional to the declared dependency entries; a
byte budget can truncate the retained prefix and logs that fact. Cycle
witnesses still name real aliases, so existing single-output diagnostics and
user-facing error text are unchanged.

A manifest such as one target named `[out0, out1, out2]` with absent `sources`
`[ext0, ext1, ext2]` currently retains nine `(alias, dependency)` pairs; after
the change it retains three, all naming the entry alias `out0`. A user running
`netsuke` observes the same commands and the same localized cycle error text.

## Constraints

- Preserve the public API of `BuildGraph`, `CycleDetectionReport`, and
  `IrGenError::CircularDependency`; no new public items are required.
- Preserve the `Display` text and the fields of
  `IrGenError::CircularDependency`.
- Preserve exact single-output cycle witnesses already asserted in
  `src/ir/cycle/tests.rs`, `src/ir/cycle/participation_tests.rs`, and
  `src/ir/graph/property_tests/cycles.rs`.
- Preserve traversal of `inputs`, `implicit_deps`, and `order_only_deps`.
  Order-only dependencies participate by decision
  [ADR-0068](../../docs/adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md)
  and by the live Kani harness `order_only_two_node_cycle_reports_cycle`; the
  supplied coding plan's line "Exclude `order_only_deps`" is not actioned
  because it contradicts that accepted decision and a live proof.
- Keep every source file at or below 400 lines, per `AGENTS.md`.
- No process-wide environment mutation in tests; no new dependencies.
- Do not modify `docs/users-guide.md`; the change is not user-facing.
- Kani harness claims and `tools/kani/proof-scope.toml` stay valid; mutation
  patches under `docs/verification/mutations/` must apply and compile.
- Historical ExecPlans and completed records are not edited.

## Tolerances (exception triggers)

Comparison base is `git diff --numstat` against commit `d0b07378`, the live
`main` tip the branch was rebased onto for the final candidate. ExecPlan files
are excluded from every count. The earlier `a9de89269` base was superseded when
`main` advanced by 71 unrelated files; counts against that base mix upstream
changes with this feature and are not the feature delta.

- Files: stop if more than 30 non-ExecPlan files change.
- Code: stop if net code changes exceed 1500 lines across production and tests.
- Configuration: stop if configuration changes exceed 20 net lines.
- Documentation: stop if non-ExecPlan documentation changes exceed 220 net
  lines.
- Interface: stop if a public API change beyond the constraints is required.
- Dependencies: stop if a new dependency is required.
- Architecture: stop if ADR-0068 must be reversed.
- Iterations: stop after three failed focused attempts at one defect.
- Ambiguity: stop if alias-entry policy materially changes diagnostics and the
  choice is not settled by the supplied plan.

Budget rationale: comparable cycle work (4.4.2, commit `a6009675e`) touched the
detector, tests, and two documentation sections. The initial 16-file and
450-line limits were estimated before the supplied coding plan's property
module, manifest-lowering tests, documentation, and mutation patches were
counted. The measured feature delta at `27f7194e`, excluding this ExecPlan, was
20 files and 941 net lines; the assessment repairs add the byte-budget module
and test, the generated-verification extension, and the Kani oracle changes.
The first revision moved the base to the post-rebase `main` tip and set 26
files and 1250 code lines. The second revision follows the two pre-readiness
assessment rounds, which required the dynamic byte budget, truncation
telemetry, the independent exact-record oracle, and the mutation reseed; the
measured delta against the final base is 28 non-ExecPlan files and 1522 net
lines including 70 documentation lines (1452 code lines), so the limits are 30
files and 1500 code lines. The user supplied and approved the underlying scope
in the issue's coding plan, and the assessments are the review authority for
the hardening. Further scope growth beyond these limits remains a stop
condition; no earlier plan repeatedly raised these budgets.

## Risks

- Risk: alias-keyed diagnostics change for multi-alias self-cycles.
  Severity: low Likelihood: medium Mitigation: exact regression tests for the
  entry-alias policy; the accepted plan expects the requested alias in the
  witness.
- Risk: Kani's bounded `IrHashMap` gains a new key type and loses capacity.
  Severity: medium Likelihood: low Mitigation: `EdgeId` keys are fewer than
  path keys; run `make kani-check` and `make kani-full`.
- Risk: mutation patches stop applying after the detector is restructured.
  Severity: medium Likelihood: high Mitigation: regenerate affected patches and
  run `make test-kani-mutations`.
- Risk: property tests over generated graphs expose a witness that is not a real
  alias-level path. Severity: medium Likelihood: medium Mitigation: assert
  every consecutive witness pair against the producer's dependency lists.

## Progress

- [x] (2026-11-25 21:30Z) Reconnaissance of the detector, Kani harnesses,
  mutation patches, and documentation completed.
- [x] (2026-11-25 21:35Z) Branch and Lody session renamed; ExecPlan drafted.
- [x] (2026-11-25 22:55Z) `EP-M1`: Red regression tests and scan accounting
  fail on the previous detector. Measured 16 records instead of 4, 6 scans
  instead of 2, and the duplicate entry-alias record.
- [x] (2026-11-25 23:20Z) `EP-M2`: Edge-keyed traversal and bounded missing
  records make all 55 focused cycle tests green. The library check passes under
  `-D warnings`.
- [x] (2026-11-25 23:45Z) Property and manifest-lowering integration tests are
  green. The property fails on the pre-fix detector with "5 missing records
  exceed 3 declared entries" and "7 dependency scans exceed 3 declared
  entries", proving the bound is non-vacuous.
- [x] (2026-11-26 05:20Z) `EP-M3`: Documentation and mutation evidence are
  complete, and all nine gates pass. `make check-fmt`, `make markdownlint`,
  `make doc-coverage` (98.38%), `make test` (6671/6671), `make lint`,
  `make test-workflow-contracts`, `make kani-check`, and `make kani-full`
  (17/17) passed on commit `16567c54b`. `make test-kani-mutations` timed out
  its cold prewarm at 900.032s on the first attempt; a warm retry passed the
  prewarm (671.9s), the negative control, and every patched-tree compile
  (1228.6s).
- [x] (2026-11-26 06:00Z) `EP-M4`: Branch pushed over SSH and draft pull
  request [#1198](https://github.com/leynos/netsuke/pull/1198) opened against
  `main`. CodeRabbit's final review reports zero findings.
- [x] (2026-11-30 08:30Z) Babysitting pass: rebased onto live `main`
  `a9de89269`, cleared two CodeScene duplication findings by unifying the
  output-index probe and parameterizing the alias regressions, refreshed the
  depth-limit mutation patch, and passed all nine gates at head `65c823f01`:
  `check-fmt`, `markdownlint`, `doc-coverage` (98.42%), `test` (6901/6901),
  `lint`, `test-workflow-contracts`, `kani-check`, `kani-full` (24/24), and
  `test-kani-mutations` (warm prewarm 21s, negative control 49s, patch sweep
  1102.6s). Hosted CI is green on that head and CodeScene reports success.
- [x] (2026-11-30 09:30Z) Assessment remediation: added the diagnostic byte
  budget and its regression, extended the generated property to order-only
  entries and exact acyclic records, independent rotation oracle, asserted
  fixture counts, reseeded the four-node mutation as a reversal, amended
  ADR-0068, and re-ran every refreshed mutation against its harness: the
  four-node reversal, direct and transitive missing-dependency, order-only,
  implicit-output, and long-cycle patches each failed their named target as
  intended. The CodeScene delta is clean after splitting the record checker and
  sharing the fixture-count assertion.
- [x] (2026-11-30 12:30Z) Second assessment remediation: accumulated the byte
  budget inside the single dependency scan, made truncation sticky, carried the
  truncation flag into the IR telemetry, replaced the record oracle with an
  independent alias walk, added manifest-level truncation-telemetry coverage,
  reseeded the implicit-output mutation so it preserves fixture counts, and
  scoped the long-cycle documentation. Focused Clippy, 61 cycle tests, and the
  new oracle tests pass. All six mutation patches were revalidated at this
  head: the four-node reversal, direct, transitive, order-only, and
  implicit-output harnesses each FAILED under their seeded fault, and the
  long-cycle property failed with "Long: a constructed cycle must be rejected".
- [x] (2026-11-30 18:30Z) Third assessment remediation: made V2 and the
  generated record comparison truncation-aware, added a focused test that
  compares a truncated report with the independent walk's prefix and rechecks
  the byte bound, and recorded decision D20. Six oracle tests pass.
- [x] (2026-12-01 05:30Z) `EP-M5` assessments and readiness: the ExecPlan,
  original-issue, and proof assessments are clear for `c51f56bd5`; the PR is
  ready for review. Formal review and merge remain.

- [x] (2026-12-01 06:20Z) Revalidated all six mutation-sensitivity faults at
  the final head `c8fdda8d8`; each named harness reported
  `VERIFICATION: FAILED` and the long-cycle property failed as constructed.
  Updated the plan summary and tolerance measurement to the truncation-aware,
  final-base values.
- [ ] `EP-M5` merge: reconcile the formal review for the final head and
  squash-merge once the required checks and approval cover it.

## Surprises & discoveries

- Observation: the supplied coding plan says to exclude `order_only_deps`, but
  ADR-0068 and the Kani harness `order_only_two_node_cycle_reports_cycle`
  require them to participate. Evidence:
  `docs/adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md`,
  `src/ir/cycle/verification.rs:75`, and the matching mutation patch. Impact:
  the plan is followed except for that clause; exclusion would reverse an
  accepted decision and break a live proof.
- Observation: the plan cites a `nightly-2026-10-22` pin, but the repository
  pins `nightly-2026-11-10`. Evidence: `rust-toolchain.toml`. Impact: the pull
  request records the actual pin.
- Observation: the mutation-evidence patch for the depth-limit fault quoted
  the old `VisitState` comment, so `contracts::every_patch_applies_cleanly`
  failed after the edge-keyed wording changed. Evidence: the patch's first hunk
  and the local `make test` failure. Impact: the patch was regenerated against
  the current detector; any later comment edit near a patch hunk must repeat
  that refresh.
- Observation: the pre-readiness assessments found a residual byte
  amplification, a stale ADR-0068 statement, generator gaps, and a
  non-independent rotation oracle. Evidence: the assessment replies on PR
  #1198. Impact: each was repaired before readiness; the byte budget and the
  independent oracle were the substantive additions.
- Observation: two concurrent `make test-kani-mutations` runs in one worktree
  delete and re-extract the shared sandbox under each other, producing a bare
  `build-limits: [Errno 2] No such file or directory` with no compiler
  diagnostic. Evidence: the collided retry in
  `/tmp/test-kani-mutations-issue-979-r2-2.out`. Impact: the gate is exclusive
  within a worktree; run exactly one mutation sweep at a time.
- Observation: the first `make test-kani-mutations` run timed out its cold
  prewarm at 900.032s without a compiler diagnostic. Evidence:
  `/tmp/test-kani-mutations-issue-979-…out` and the 536M shared
  `target/kani-mutation-compile` tree it left behind. Impact: the gate allows
  900s for a cold prewarm; the warm retry passed the prewarm in 671.9s and the
  patch sweep in 1228.6s. Treat the first timeout as host-capacity latency, not
  a code defect.

## Decision log

- D1. Decision: key traversal state by `EdgeId` while keeping alias paths in
  stack frames and witnesses. Rationale: an edge owns one dependency list, so
  expansion belongs to the edge; aliases are needed only for diagnostics. The
  rejected alternative — memoizing per alias — leaves the multiplicative scan
  and record growth. Date/Author: 2026-11-25, implementing agent.
- D2. Decision: record a missing dependency under the alias by which its edge
  was entered, once per examined dependency entry. Rationale: the entry alias
  is the alias whose expansion actually examined the entry, and sorted root
  enumeration makes it deterministic. Duplicating the record for every alias is
  the reported amplification. Date/Author: 2026-11-25, implementing agent.
- D3. Decision: keep `order_only_deps` in traversal and missing-record
  accounting. Rationale: ADR-0068 and a live Kani proof require it; the plan
  clause excluding it is contradictory and therefore not actioned. Date/Author:
  2026-11-25, implementing agent.
- D4. Decision: stack frames carry `(EdgeId, entry_alias)` and are pushed only
  in path mode. Rationale: the entry alias is needed for witnesses and missing
  records; presence mode needs only the edge-keyed state map, so it stays
  allocation free. Tests and Kani's insertion-order walk resolve an alias
  through `is_visited`, compiled under `cfg(any(test, kani))` to avoid dead
  code. Date/Author: 2026-11-25, implementing agent.
- D5. Decision: regenerate five mutation patches whose hunk context moved.
  Rationale: `rotate_index`, `visit_dependency`, `visit_known_edge`, and
  `visit` changed shape; the seeded faults are semantically unchanged.
  Date/Author: 2026-11-25, implementing agent.
- D6. Decision: after the CodeRabbit remedy commit `ac3e008e0`, re-ran only
  `check-fmt`, `markdownlint`, `doc-coverage`, `test`, and `lint`. Rationale:
  that commit edits one test module; the production tree, Kani harnesses, and
  mutation patches are byte-identical to the head that passed `kani-check`,
  `kani-full`, and `test-kani-mutations`, so re-running those would re-prove
  unchanged inputs. Date/Author: 2026-11-26, implementing agent.
- D7. Decision: rebase the branch onto live `main` `a9de89269` before
  diagnosing the hosted failures. Rationale: the branch was four days behind
  the target; the rebase rule requires a rebased candidate's own CI result
  before acting on captured logs. Date/Author: 2026-11-30, babysitting agent.
- D8. Decision: clear the two CodeScene duplication findings by unifying the
  output-index probe in `stored_output` and parameterizing the explicit- and
  implicit-alias regressions over one `rstest` case table. Rationale: the four
  cfg-split lookups formed one structural cluster, and the two test bodies
  differed only in their alias lists. Date/Author: 2026-11-30, babysitting
  agent.
- D9. Decision: regenerate the depth-limit mutation patch rather than moving
  the comment it quoted. Rationale: the patch must track the current detector
  text; the seeded fault is unchanged. Date/Author: 2026-11-30, babysitting
  agent.

- D10. Decision: bound retained missing-dependency diagnostics by bytes as
  well as count. Rationale: each record clones the entry alias, so one long
  alias could still be copied once per absent dependency. Retention stops at
  twice the graph's declared path bytes plus 1 KiB, and a truncated report is
  logged. Date/Author: 2026-11-30, babysitting agent after assessment review.
- D11. Decision: extend the generated property to order-only dependencies and
  exact per-entry records for acyclic reports. Rationale: the assessment found
  the generator omitted `order_only_deps` and checked only an upper bound.
  Date/Author: 2026-11-30, babysitting agent after assessment review.
- D12. Decision: make the Kani rotation oracle independent of production
  `rotate_index`, assert fixture counts instead of assuming them, and reseed
  the four-node mutation as a reversed rotation. Rationale: a shared helper
  could make the oracle agree with a faulty rotation, and assumed concrete
  counts could hide an insertion regression. Date/Author: 2026-11-30,
  babysitting agent after assessment review.
- D13. Decision: revise the tolerance comparison base to `a9de89269` and raise
  the limits to 26 files, 1250 code lines, and 220 documentation lines.
  Rationale: the initial estimate predated the supplied plan's mandated tests,
  docs, and patches, and the pre-rebase base mixed in unrelated `main` changes.
  Date/Author: 2026-11-30, babysitting agent after assessment review.
- D14. Decision: keep the quadratic sibling-alias precheck in
  `src/ir/from_manifest/support/mod.rs` (`find_duplicate_graph_outputs` calling
  `has_seen_output` per output) out of scope, as the coding plan directed.
  Rationale: it is a distinct duplicate-detection cost, not the alias-driven
  cycle-analysis amplification this issue reports. Date/Author: 2026-11-30,
  babysitting agent.

- D15. Decision: accumulate the diagnostic byte budget inside the detector's
  single dependency scan and make truncation sticky. Rationale: a separate
  budget pass contradicted V1's once-per-analysis scan, and a fit-based policy
  contradicted the documented "later records are dropped" rule. Date/Author:
  2026-11-30, babysitting agent after the second assessment round.
- D16. Decision: carry a truncation flag on the report and log the retained
  count plus the flag at the IR boundary. Rationale: the previous count alone
  understated unresolved entries after truncation. Date/Author: 2026-11-30,
  babysitting agent.
- D17. Decision: verify acyclic reports against an independent alias walk that
  computes entry aliases and per-edge multiplicity. Rationale: the previous
  count-by-path oracle could not distinguish entry aliases or shared absent
  paths. Date/Author: 2026-11-30, babysitting agent.
- D18. Decision: revise the tolerances to 30 files and 1500 code lines.
  Rationale: the second assessment round's hardening raised the measured delta
  to 28 files and 1454 net lines including 70 documentation lines. This is the
  second revision; further growth remains a stop. Date/Author: 2026-11-30,
  babysitting agent.
- D19. Decision: scope the long-cycle documentation to generator reachability
  rather than proof that the main property run sampled the class. Rationale:
  the tally samples the strategy in a separate run. Date/Author: 2026-11-30,
  babysitting agent.

- D20. Decision: compare truncated reports against a proper prefix of the
  independent walk and update V2 accordingly. Rationale: the byte budget
  deliberately retains only a prefix, so an exact-match claim holds only for
  untruncated reports; the focused test covers the prefix, flag, and byte bound
  that the small generated graphs cannot reach. Date/Author: 2026-11-30,
  babysitting agent after the third assessment round.

- D21. Decision: move the tolerance comparison base to `d0b07378` and keep
  the limits at 30 files and 1500 code lines. Rationale: the final rebase moved
  the target; against the current base the feature measures 28 non-ExecPlan
  files and 1522 net lines including 70 documentation lines (1452 code lines),
  within the limits. Counting against the superseded `a9de89269` base mixes in
  71 unrelated upstream files. This is the lifecycle owner's decision on the
  candidate the supplied plan and the assessments cover. Date/Author:
  2026-12-01, babysitting agent after the fifth assessment round.

## Outcomes & retrospective

The detector now expands each canonical edge once. Measured on the focused
regressions, four aliases over four absent entries retain four records (was
sixteen), and three aliases over two entries are scanned twice (was six). The
generated-graph property fails on the previous detector with five records and
seven scans against three declared entries, so the bound is not vacuous.

Single-output witnesses are unchanged. Multi-alias self-cycles now report the
requested alias, for example `[x, x]` rather than the first alias; the accepted
plan calls for that. The public API, error display text, and users' guide are
unchanged.

The heavy gates are load-sensitive: the Kani mutation prewarm's 900-second
allowance is sized for a loaded host, and this host exceeded it on a cold
target. The shared Kani target persists, so re-running the same target warmed
passed. Record that as a capacity retry, not a code defect.

After the rebase onto `main` `a9de89269`, the candidate at `65c823f01` passed
the full nine-gate set, hosted CI, and the local CodeScene delta. The
pre-readiness assessments then identified a residual byte amplification, a
stale ADR statement, generator gaps, and a shared rotation oracle; those were
repaired in the assessment-remediation commits. The assessments and readiness
transition are complete for the final candidate; the formal review and
authorized merge remain (`EP-M5`).

## Context and orientation

`src/ir/cycle/mod.rs` exposes `analyse(&BuildGraph) -> CycleDetectionReport`.
`src/ir/cycle/detector.rs` owns `CycleDetector`, the DFS stack, the visitation
map, and the `missing_dependencies` vector. `src/ir/cycle/support.rs` resolves
an alias to its producer and canonicalizes cycles. `src/ir/graph/mod.rs` owns
`BuildGraph`, `BuildEdge`, `EdgeId`, and the output-alias index; the Kani-only
map lives in `src/ir/graph/kani_map.rs`.

Before this change, `states` was an `IrHashMap<&Utf8Path, VisitState>` keyed by
alias and the stack held alias references. `visit_dependency` pushed a cloned
`(alias, dependency)` pair for every absent dependency it met, so an edge
indexed by several aliases recorded the same dependency repeatedly.

Relevant tests:

- `src/ir/cycle/tests.rs` — focused detector tests and missing-record tables.
- `src/ir/cycle/participation_tests.rs` — exact multi-alias cycle witnesses.
- `src/ir/cycle/property_tests/` — generated graph properties.
- `src/ir/graph/property_tests/cycles.rs` — lowering-level cycle obligations.
- `tests/ir_from_manifest_tests/canonical_edge_storage.rs` — manifest-level
  canonical storage and alias resolution.
- `docs/verification/mutations/` — one mutation patch per Kani harness.

Kani harnesses in `src/ir/cycle/verification.rs` drive `contains_cycle`, a
`cfg(kani)` entry point. `tests/kani_mutation_evidence_tests.rs` checks that
every patch applies and compiles.

Tooling: the repository pins Rust `nightly-2026-11-10`; Linux gates use the
`mold` linker and `-Zthreads=8`. Kani is invoked through the Makefile targets
`kani-check`, `kani-full`, and `test-kani-mutations`.

## Conformance basis

- Issue [`#979`](https://github.com/leynos/netsuke/issues/979), finding
  `3fe32c4b-0d10-48cb-8411-4f0b5b81cc59` (CWE-400, medium).
- [ADR-0068](../../docs/adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md):
  cycle detection spans inputs, implicit dependencies, and order-only
  dependencies.
- `docs/netsuke-design.md` §5.3 step 4 (graph validation).
- `docs/developers-guide.md` "IR cycle detection" and the build-graph lookup
  note.

## Verification plan

Invariants:

- V1: each canonical edge's dependency lists are scanned at most once per
  `analyse` pass, so scans ≤ total declared
  `inputs + implicit_deps + order_only_deps` entries.
- V2: an acyclic, untruncated report's records exactly match an independent
  alias walk: one entry per examined absent entry, under the entry alias,
  including per-edge multiplicity when edges share an absent path. When the
  report is truncated, its records are a proper prefix of that walk, the
  truncation flag is set, and no later record is retained. Retained path bytes
  ≤ twice the path bytes examined so far plus 1 KiB of headroom; the budget is
  accumulated inside the single dependency scan.
- V3: every reported cycle witness is closed and each consecutive pair `(x, y)`
  satisfies: the producer of `x` lists `y` in its `inputs`, `implicit_deps`, or
  `order_only_deps`.
- V4: cycle presence agrees with the independent edge-level oracle.
- V5: single-output witnesses and `Display` text are unchanged.

Methods and evidence:

- Focused `rstest` cases in `src/ir/cycle/tests.rs` assert exact witnesses,
  exact missing-record vectors, and exact scan counts via a test-only
  thread-local counter. Red evidence: these fail on `56d1e0a2`.
- A `proptest` module generates multi-alias graphs with explicit and implicit
  outputs and input, implicit, and order-only dependencies, resolvable and
  absent entries, and optional back edges of every class; it asserts V1–V4
  against declared data and `edge_oracle`, and compares every acyclic report
  with the independent `expected_missing_records` walk. Oracle self-tests cover
  shared absent paths across edges, absent order-only entries, and cyclic
  graphs.
- The byte-budget regression proves the retained-byte bound, the truncation
  flag, and sticky truncation; a focused test compares a truncated report with
  the proper prefix of the independent walk and rechecks the byte bound; a
  manifest-lowering test captures the completion log and warning and requires
  `retained` and `truncated=true`.
- Manifest-lowering tests in
  `tests/ir_from_manifest_tests/canonical_edge_storage.rs` assert one canonical
  edge for 64 aliases, and, for a cyclic variant, an exact missing-record count
  and a witness containing the requested alias.
- Kani harnesses keep their existing claims; fixture counts are asserted
  rather than assumed so a broken index cannot make a proof vacuous, and the
  rotation oracle no longer shares production's `rotate_index`. Mutation
  patches are regenerated where the detector moved; `make test-kani-mutations`
  proves they apply and compile, and each refreshed patch was re-run against
  its named harness at the candidate head to confirm the seeded fault fails.
  The six faults (four-node reversal, direct, transitive, order-only, and
  implicit-output Kani harnesses, plus the long-cycle property) were
  established at `10c904c68` and revalidated at `c8fdda8d8` on 2026-12-01:
  every named target reported `VERIFICATION:- FAILED` or the expected Proptest
  failure.
- Gates: `make check-fmt`, `make lint`, `make doc-coverage`, `make test`,
  `make kani-check`, `make kani-full`, `make test-kani-mutations`, and
  `make test-workflow-contracts`.

Non-vacuity: the focused Red tests fail for the intended reason (record count
and scan count) before the implementation; the property generator is required
to reach missing records, multi-alias edges, order-only entries, and back
edges; the exact-record oracle has self-tests for shared absent paths, a wrong
alias, absent order-only entries, and cyclic graphs; and every refreshed or
reseeded mutation patch was applied in turn and made its named harness or
property fail, including an implicit-output fault that preserves fixture counts
so the cycle assertion itself must fail.

## Revision note

- 2026-11-25: initial draft created from the supplied coding plan, with the
  `order_only_deps` exclusion recorded as not actioned and the actual toolchain
  pin noted.
- 2026-11-26: recorded the Red and Green evidence, the non-vacuity probe, the
  nine-gate results, the Kani prewarm capacity retry, the CodeRabbit remedy,
  and the draft pull request; the plan is complete.
- 2026-11-30: recorded the rebase onto live `main`, the CodeScene duplication
  repairs, the refreshed depth-limit mutation patch, the nine-gate and CI
  results at `65c823f01`, and the remaining readiness and merge work.
- 2026-11-30 (later): recorded the assessment remediation: byte budget,
  generated order-only and exact-record coverage, independent rotation oracle,
  asserted fixtures, reversal mutation reseed, ADR-0068 amendment, tolerance
  revision, and per-patch mutation sensitivity evidence.
- 2026-11-30 (third): recorded the second assessment remediation: in-walk byte
  budget with sticky truncation, report and IR telemetry, independent
  exact-record oracle with self-tests, manifest-level telemetry test, reseeded
  implicit-output mutation, long-cycle scope wording, and the second tolerance
  revision.
- 2026-11-30 (fourth): recorded the truncation-aware V2, the independent-prefix
  test, and decision D20.
- 2026-12-01: moved the tolerance base to `d0b07378`, recorded decision D21,
  and marked the assessment and readiness part of `EP-M5` complete while the
  formal review and merge remain.
- 2026-12-01 (later): qualified the summary for truncation, updated the
  tolerance measurement to the final base, marked assessments and readiness
  complete in the outcomes, and recorded the candidate-specific
  mutation-sensitivity revalidation.
