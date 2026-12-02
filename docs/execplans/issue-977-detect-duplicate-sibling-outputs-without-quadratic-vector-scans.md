# Detect duplicate sibling outputs without quadratic vector scans (#977)

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

The implementation and all local gates are complete for the current candidate;
the delivery lifecycle through merge remains in progress. The user supplied the
approved coding plan and explicitly requested implementation, so the approval
gate is satisfied by that standing instruction.

Branch:
`issue-977-detect-duplicate-sibling-outputs-without-quadratic-vector-scans`

Roadmap item: none. The work closes medium-severity finding
`46808b12-16ba-49c1-a339-3b1ca7cb65e6` (CWE-407) reported on issue
[#977](https://github.com/leynos/netsuke/issues/977).

## Purpose / big picture

A Netsuke target may declare several output names. Before a target's edge is
inserted, `find_duplicate_graph_outputs` rejects names already claimed by the
graph and names repeated by an earlier sibling output in the same target. The
current implementation keeps every accepted sibling in a `Vec` and scans the
whole vector for each new name, so one target with `n` distinct outputs performs
`n × (n − 1) / 2` path comparisons. A manifest with thousands of outputs in
one target can therefore stall the validating process before any graph
insertion occurs.

After this change, production membership uses a `HashSet` keyed by the same
Camino paths, so expected membership work is linear in the output count. The
colliding occurrences keep their existing diagnostic contract: every colliding
occurrence is reported, sorted by the existing `Utf8Path` ordering, with the
same spelling and encounter order for paths that compare equal. The Kani
verification shapes are deliberately unchanged: a bounded vector scan with
one-byte `path_eq`, and a no-op `sort_paths` in the Kani build.

A manifest such as one target named `[out/0000, …, out/4095, out/0000]`
currently performs about 8.4 million path comparisons; after the change the
validator inspects each name once and reports the final repeat exactly as
before. A user observes the same localized `DuplicateOutput` message.

## Constraints

- Preserve `IrGenError::DuplicateOutput` fields, `Display` text, and the exact
  sorted `outputs` vectors asserted by existing tests.
- Preserve every colliding occurrence, including duplicates of a path that
  already collided; do not deduplicate diagnostics or emit hash-set order.
- Preserve spelling and encounter order for paths that compare equal under
  Camino's component-based ordering.
- Keep the Kani shapes unchanged: the bounded `find_duplicates` vector scan,
  one-byte `path_eq`, the no-op Kani `sort_paths`, and the existing bounded
  rule-name selection.
- Do not modify `docs/users-guide.md`; user-facing behaviour and text are
  unchanged.
- Do not add dependencies. Use the standard library and existing Camino types.
- Keep every source file at or below 400 lines, per `AGENTS.md`.
- No process-wide environment mutation in tests; no new public API.
- Do not edit `tools/kani/proof-scope.toml`; `src/ir/` already covers the
  helpers.

## Tolerances (exception triggers)

Comparison base is commit `689d364bf` (the live `origin/main` tip this branch
started from), measured with `git diff --numstat 689d364bf`. ExecPlan files are
excluded from every count.

- Files: stop if more than 12 non-ExecPlan files change.
- Code: stop if net code changes exceed 600 lines across production and tests.
- Configuration: stop if configuration changes exceed 10 net lines.
- Documentation: stop if non-ExecPlan documentation changes exceed 150 net
  lines.
- Interface: stop if a public API change becomes necessary.
- Dependencies: stop if a new dependency becomes necessary.
- Iterations: stop and report if the focused tests still fail after three
  evidence-backed repair attempts.
- Ambiguity: stop and present options if the diagnostics contract conflicts
  with the complexity requirement.

No comparable recent ExecPlan exceeded its code budget for a change of this
size; the budgets above allow a generated 4,096-output fixture and two focused
test modules while keeping the diff reviewable.

## Risks

- Risk: `HashSet<&Utf8PathBuf>` could change collision detection if Camino's
  `Hash` disagreed with its component-based `Eq`. Severity: high Likelihood:
  low Mitigation: Camino implements `Hash` through `std::path::Path`, whose
  hash is component-aware and consistent with its `Eq`; the lexical-variant
  regression test pins this behaviour.
- Risk: stable sorting could reorder equal-comparing diagnostics.
  Severity: medium Likelihood: low Mitigation: use `slice::sort_by`, not
  `sort_unstable_by`, and pin the equal-comparing encounter order in a test.
- Risk: the generic helper could become a speculative abstraction.
  Severity: low Likelihood: low Mitigation: one call site in production and two
  work-count tests; the helper exists to make the complexity measurable without
  a timing threshold.
- Risk: the Kani proofs could change semantics if the production helper leaks
  into the Kani build. Severity: medium Likelihood: low Mitigation: gate the
  helper and its imports with `#[cfg(not(kani))]`; keep `find_duplicates`
  untouched.
- Risk: the files exceed the 400-line cap while adding tests.
  Severity: low Likelihood: medium Mitigation: put new unit tests in a child
  module, following the existing `support/tests/rule_selectors.rs` pattern.

## Progress

- [x] (2026-12-02) Reconnaissance: located the validator, the Kani twin, the
  sorting helpers, the test layout, and the documentation anchors.
- [x] (2026-12-02) ExecPlan drafted from the approved coding plan.
- [x] `EP-M1` Behaviour-preserving production seam plus semantic
  characterization tests. The seam phase used the existing `Vec` scan and
  insertion sort; all 52 integration cases passed, including the five
  diagnostic cases and the 4,096-output case (1.87 s).
- [x] `EP-M2` code and tests: the two work-count tests failed against the seam
  with 8,386,560 equality checks and 523,776 comparisons, then passed after
  `HashSet` membership and stable `sort_by`. Focused integration (57 tests),
  support unit tests (44 tests), and the 4,096-output case (0.11 s) are green.
- [x] `EP-M2` Kani check and focused harnesses:
  `duplicate_output_always_rejected` and `multiple_rule_shape_is_rejected` both
  verified successfully.
- [x] `EP-M2` Full `make kani-ir` sweep: 24 of 24 harnesses verified, zero
  failures.
- [x] `EP-M3` Developer, design, repository-layout, and ExecPlan documentation
  complete.
- [x] `EP-M3` Full gates: `make check-fmt`, `make lint`, `make doc-coverage`,
  and `make test` all exited 0 on the committed candidate.
- [x] CodeRabbit milestone review of commit `970b64746`: review completed with
  zero findings.
- [x] Published draft PR
  [#1244](https://github.com/leynos/netsuke/pull/1244); hosted CI and CodeScene
  passed on head `332744fa9`.
- [x] Hosted ExecPlan-completeness and original-issue assessments returned three
  actionable items: reframe the membership count as expected-time, add the
  repeated graph-owned collision case, and state the membership plus sorting
  complexity in the design document. The standalone `make kani-check` result is
  also recorded above.
- [x] (2026-12-02) Rebased onto `main` at `658da22bf` and then, after `main`
  advanced again, onto `b6498432e`. Re-ran `make check-fmt`, `make lint`,
  `make doc-coverage` (98.41%), `make test`, `make markdownlint`,
  `make kani-check`, and `make kani-ir` (24 of 24 harnesses) on the rebased
  candidate at `a9a21efeb`; the later test-only commits do not change the
  measured documentation items or the Kani closure.
- [x] Hosted assessment rounds R1-R5 resolved every reported finding: the
  expected-time membership bound, the repeated graph-owned and same-spelling
  triple cases, the design complexity statement, the deterministic hasher seam,
  the fixed-input module comment, and the reversed multi-output fixture. A
  reference-model Proptest now covers the shipped collector.
- [ ] Complete the delivery lifecycle through merge.

## Surprises & discoveries

- Observation: the live tree has no `sort_strings` helper, and
  `insertion_sort_by` is used only by the production `sort_paths` that this
  plan removes; the rule-name path already uses the bounded `insert_bounded`.
  Evidence: `rg -n "sort_utils::|insertion_sort_by" src/`. Impact: after the
  switch to `sort_by`, `insertion_sort_by` becomes dead code and must be
  removed to keep `-D warnings` clean, even though the supplied plan says to
  leave it unchanged. The Kani no-op `sort_paths` shape is preserved.
- Observation: Camino's `PartialEq` compares `std::path::Path` components while
  its `Hash` delegates to `Path::hash`, which is also component-aware.
  Evidence: Camino 1.2.6 `src/lib.rs` lines 3371-3414. Impact: repeated
  separators and interior `.` compare and hash equally, so the lexical-variant
  test can use `build//out.o` against `build/out.o` on every platform.
- Observation: removing the production `has_seen_output` left the non-Kani
  `path_eq` with no caller, and the library build warned
  `function path_eq is never used`. Evidence: the first integration build after
  the seam. Impact: the non-Kani `path_eq` is deleted; the Kani one-byte
  version and the Kani `has_seen_output` remain.
- Observation: the committed mutation patch for
  `duplicate_outputs_are_rejected_at_larger_n` still applies cleanly with an
  offset because its first hunk edits the body of `has_seen_output`, which is
  now Kani-gated but textually unchanged. Evidence: `git apply --check` exits
  0. Impact: no mutation patch regeneration is needed.
- Observation: the repository's Clippy configuration denies integer division and
  inefficient string building in test code as well as production code. Evidence:
  `make lint` reported `integer_division`, `integer_division_remainder_used`,
  `format_push_string`, and `write_with_newline`. Impact: the quadratic count
  constants use an exact right shift with a comment, and the generated YAML uses
  `writeln!`; none needed a lint suppression.

## Decision log

- D1. Decision: put production scanning behind one generic helper,
  `sort_utils::collect_colliding_outputs`, parameterized by an indexed
  predicate and a comparator. Rationale: the same algorithm is then directly
  measurable by deterministic equality and comparison counters without a timing
  threshold. The production call site is the only non-test consumer.
  Date/Author: 2026-12-02, implementer.
- D2. Decision: remove `insertion_sort_by` together with the production
  `sort_paths` once the helper sorts with `slice::sort_by`. Rationale: the live
  tree has no other consumer, and `AGENTS.md` forbids keeping unused helpers
  behind artificial references. The Kani no-op `sort_paths` remains unchanged.
  Date/Author: 2026-12-02, implementer.
- D3. Decision: commit the work-count tests with the remediation rather than
  with the seam commit. Rationale: the repository requires every commit to pass
  its gates; the red observation is recorded from the working tree before the
  fix, then the tests and fix land together. Date/Author: 2026-12-02,
  implementer.
- D4. Decision: reuse the existing component-based `path_cmp` as the stable
  diagnostic comparator and the default `RandomState` hasher. Rationale:
  `path_cmp` preserves the previous ordering exactly, and `RandomState` retains
  keyed SipHash protection against manifest hash-flooding. Date/Author:
  2026-12-02, implementer.
- D5. Decision: delete the non-Kani `path_eq` and keep only the Kani variant.
  Rationale: the production scan no longer compares paths pairwise, so the
  ordinary build has no caller and `-D warnings` rejects the dead helper. The
  Kani variant is the documented verification shape. Date/Author: 2026-12-02,
  implementer.
- D6. Decision: leave the duplicate-output mutation patch unchanged.
  Rationale: it still applies cleanly and still seeds its Kani-visible fault in
  the unchanged body of the Kani-gated `has_seen_output`; regenerating it would
  add no evidence. Date/Author: 2026-12-02, implementer.
- D7. Decision: add the repeated graph-owned collision case, state the design
  complexity as expected linear membership plus `O(m log m)` sorting, and add a
  hasher parameter to `collect_colliding_outputs` so tests inject a
  deterministic hasher. Rationale: both hosted assessments observed that
  `RandomState` makes the per-output equality count probabilistic and that the
  incorporated plan's `[a, a, a]` multiplicity case was not pinned; the
  follow-up assessment correctly added that hashbrown can compare on control
  fingerprints without a full hash collision, so an expected-value assertion
  over a random seed is not reproducible. Production still passes
  `RandomState::new()`; only the test seam is deterministic. Date/Author:
  2026-12-02, implementer.
- D8. Decision: rebase the branch onto the live `main` before renewing
  assessments, first to `658da22bf` and then, after `main` advanced again, to
  `b6498432e`. Rationale: the assessments asked for evidence on the current
  base; the new base commits did not conflict. The final candidate is based on
  `b6498432e`. Date/Author: 2026-12-02, implementer.

## Outcomes & retrospective

The production validator now performs expected linear sibling membership and
stable `O(m log m)` diagnostic sorting while preserving every colliding
occurrence, its spelling, and the previous ordering. The characterization tests
pass before and after the remediation, and the work-count tests reject the
quadratic algorithms with exact operation counts. The bounded Kani proofs and
the full 24-harness sweep pass. `make check-fmt`, `make lint`,
`make doc-coverage`, and `make test` all pass on the code-bearing candidate,
the documentation-only head re-runs the formatting and Markdown gates, and the
first CodeRabbit review reported zero findings.

Two deviations from the supplied coding plan were necessary and are recorded in
`Decision log`: `insertion_sort_by` had no remaining consumer after the
production switch, so deleting it was the only way to satisfy the dead-code
gate, and the non-Kani `path_eq` became similarly unreachable. The supplied
plan's reference to `sort_strings` did not match the live tree; the actual
rule-name path already uses `insert_bounded` and was left untouched.

The main lesson is that repository Clippy restriction lints apply to test code
as strictly as to production code: arithmetic counts must avoid `/`, and
generated text must use `writeln!`. Both were fixed without suppressions.

## Context and orientation

`BuildGraph::from_manifest_for_shell` in `src/ir/from_manifest/mod.rs` lowers
each manifest target in declaration order. At line 130 it calls
`duplicate_output_error(&outputs, graph)` before registering the action and
inserting the edge. In production, that function delegates to
`find_duplicate_graph_outputs` in `src/ir/from_manifest/support/mod.rs`. In the
Kani build it delegates to the bounded `find_duplicates`, which uses
`IrHashMap` and the one-byte `path_eq`.

The reported quadratic work is in `find_duplicate_graph_outputs`: for each
output it calls `graph.edge_id_for_output`, then `sort_utils::has_seen_output`
over the growing `Vec<&Utf8PathBuf>`. When collisions exist,
`sort_utils::sort_paths` insertion-sorts them. The helper module
`src/ir/from_manifest/support/sort_utils.rs` already holds the Kani-friendly
insertion sort and the test-only rule-name comparison counters.

Camino paths compare and order by `std::path::Path` components, so repeated
separators and interior `.` segments are lexically equivalent, and on Windows
`\` is also a separator. The diagnostic preserves the spelling of the later
colliding occurrence. `std::slice::sort_by` is stable, so equal-comparing
occurrences keep encounter order.

Tests run under cargo-nextest. The integration module
`tests/ir_from_manifest_tests.rs` declares child modules with
`#[path = "ir_from_manifest_tests/<name>.rs"]`. Unit tests for the support
module live in `src/ir/from_manifest/support/tests.rs`, which declares child
files including `tests/rule_selectors.rs`. The file is already 399 lines, so
new unit tests go in a new child module rather than inline.

The live documentation anchors are the "Canonical build graph" and "Canonical
build-edge storage" sections of `docs/developers-guide.md`, and the "Duplicate
output files are rejected" bullet in `docs/netsuke-design.md` (around line
3365). The previously cited line ranges have drifted; locate the symbols by
search.

## Conformance basis

- Issue [#977](https://github.com/leynos/netsuke/issues/977), finding
  `46808b12-16ba-49c1-a339-3b1ca7cb65e6`, fingerprint
  `ebd63e8ed474b0f69c89e20dea78d4dbc60f456ad1f8e9a08c131fd041e605b9`.
- Repository standards in `AGENTS.md`: 400-line files, doc comments on every
  function and module, no dead code, en-GB-oxendict prose, deterministic tests.
- Requirements derived from the issue:
  - `REQ-linear`: production membership work is expected linear in a target's
    output count.
  - `REQ-contract`: every colliding occurrence is reported once, sorted with
    the existing path ordering, with unchanged spelling.
  - `REQ-kani`: the bounded Kani duplicate-output proof shape is unchanged.
  - `REQ-docs`: the complexity and platform contract is documented for
    maintainers without changing user-facing documentation.

```plaintext
REQ-linear -> EP-M2 -> support::tests::duplicate_output_work::*
REQ-contract -> EP-M1 -> ir_from_manifest_tests::duplicate_outputs::*
REQ-kani -> EP-M2 -> make kani-ir
REQ-docs -> EP-M3 -> docs/developers-guide.md, docs/netsuke-design.md
```

## Verification plan

### Abstract model

Let `outputs = [o₀, …, oₙ₋₁]` be one target's declared names, and let
`indexed(o)` be true when the graph already indexes `o`. Define the collision
set as the subsequence of occurrences `oᵢ` for which `indexed(oᵢ)` holds or an
earlier accepted occurrence equals `oᵢ` under Camino equality. Accepted
occurrences are those that are neither indexed nor equal to an earlier accepted
occurrence. The expected diagnostic is the collision subsequence sorted stably
by `path_cmp`; the expected result is `None` when it is empty.

### Invariants and lemmas

- `INV-linear-membership`: for the fixed 4,096-output test input with a
  deterministic hasher, the aggregate equality count is at most the output
  count, so the test bound is reproducible. Production retains the keyed
  `RandomState`, where the guarantee is expected-time: hashbrown can compare on
  control-fingerprint matches even when full hashes differ, and an adversarial
  `Hash` could force more checks.
- `INV-stable-diagnostics`: sorting collision occurrences is stable, and every
  colliding occurrence is retained in encounter order for equal paths.
- `INV-preserved-diagnostics`: for all manifests, the reported `outputs` vector
  equals the old algorithm's vector.
- `INV-kani-boundary`: the Kani compilation uses the bounded vector scan and
  one-byte `path_eq` exclusively.
- `L-camino-hash`: Camino's `Hash` is consistent with its component-based
  `Eq`, so `HashSet` membership agrees with `==`.

### Axioms (trusted, not verified here)

- `AXIOM-camino-eq`: Camino 1.2.6 compares and orders paths by
  `std::path::Path` components and hashes through `Path`.
- `AXIOM-sort`: `slice::sort_by` is stable and performs `O(n log n)`
  comparisons for the tested sizes.
- `AXIOM-hashset`: `HashSet` average membership is `O(1)` with keyed
  `RandomState`, and equal values hash equally.
- `AXIOM-kani`: the Kani harness bounds in
  `src/ir/from_manifest/verification.rs` admit the one-byte symbolic names it
  already uses.

### Methods per obligation

- Obligation: `INV-linear-membership`.
  Method: operation-count unit test over a fixed input. Artefact:
  `src/ir/from_manifest/support/tests/duplicate_output_work.rs::sibling_membership_stays_linear_under_a_deterministic_hasher`.
  Evidence: observation of failure before the remediation (quadratic count
  above `n`), passing afterwards at `≤ 4096` checks for 4,096 keys.
  Non-vacuity: the pre-fix helper is a real quadratic scan; the assertion fails
  on it for the intended reason. The test injects a deterministic `TestHasher`
  so the count is reproducible; production passes `RandomState::new()`, where
  the guarantee is expected-time rather than worst-case.
- Obligation: `INV-stable-diagnostics` and `INV-preserved-diagnostics`.
  Method: named integration characterization cases through
  `BuildGraph::from_manifest`. Artefact:
  `tests/ir_from_manifest_tests/duplicate_outputs.rs`. Evidence: exact
  `DuplicateOutput.outputs` assertions for sibling, earlier, repeated
  graph-owned, unsorted, mixed, lexical-variant, and 4,096-output cases; the
  lexical case pins equal-comparing encounter order and the repeated
  graph-owned case pins multiplicity on the graph-index branch. Non-vacuity:
  each case declares at least one collision and asserts the full vector, so a
  missed or reordered diagnostic fails.
- Obligation: comparator budget.
  Method: operation-count unit test over a fixed input. Artefact:
  `...::duplicate_diagnostics_sort_with_a_linearithmic_comparison_budget`.
  Evidence: red under insertion sort (about 523,776 comparisons for 1,024
  reverse-ordered collisions), green under `sort_by` at `≤ 40,960`.
  Non-vacuity: the input is reverse-ordered so insertion sort performs the
  maximum number of shifts.
- Obligation: `INV-kani-boundary`.
  Method: bounded model checking with the existing harness. Artefact:
  `make kani-ir`; harness `duplicate_output_always_rejected` in
  `src/ir/from_manifest/verification.rs`. Evidence: the proof remains green and
  the Kani-only items are still compiled only under `cfg(kani)`.

### Formal verification decision

Bounded model checking is retained because the repository already proves the
Kani duplicate-output path; this change must keep that obligation discharged,
not extend it. No new proof is required for the production `HashSet`: the unit
work-count tests plus the existing property tests cover the production path,
and an unbounded proof of hashing or sorting would verify third-party library
internals rather than repository logic.

### Suggested BDD features

No BDD feature is added. The observable behaviour is a rejected manifest and
its diagnostic, already exercised end to end by
`tests/ir_from_manifest_tests.rs`; adding a scenario would duplicate the exact
vector assertions without new coverage.

## Plan of work

### `EP-M1` Behaviour-preserving seam and characterization tests

Add `tests/ir_from_manifest_tests/duplicate_outputs.rs`, declared from
`tests/ir_from_manifest_tests.rs`. Generate YAML inline and assert exact
`IrGenError::DuplicateOutput.outputs` vectors for sibling repetition, earlier
target repetition, unsorted collisions, mixed graph/sibling collisions,
repeated-separator lexical variants, and 4,096 distinct outputs followed by a
repeat.

In `src/ir/from_manifest/support/sort_utils.rs`, add
`collect_colliding_outputs` under `#[cfg(not(kani))]`, generic over
`T: Clone + Eq + Hash`, an indexed predicate, and a comparator. For this
milestone it retains the linear `Vec` scan with `==` and `insertion_sort_by`,
so behaviour is identical. Delegate `find_duplicate_graph_outputs` to it using
`graph.edge_id_for_output(..).is_some()` and `path_cmp` on `as_path()`. Gate
`has_seen_output`, the `path_eq` import, and `sort_paths` to the Kani build;
delete the production `sort_paths`.

Acceptance: the full `ir_from_manifest_tests` integration binary passes,
including the existing `manifest_error_cases` sorted vectors.

### `EP-M2` Linear membership and stable sorting

Add the two operation-count tests in a new child module
`src/ir/from_manifest/support/tests/duplicate_output_work.rs`, run them against
the seam and record the red failure. Replace the helper's `Vec<&T>` with
`HashSet<&T>` and its insertion sort with stable `slice::sort_by`. Preserve
short-circuit evaluation: test the indexed predicate first, then
`!seen.insert(output)`; push every colliding occurrence and never insert it
into the set. Remove the now-unused `insertion_sort_by`.

Acceptance: both operation-count tests pass; focused `support::tests`,
`ir_from_manifest_tests`, and `ir_tests` pass; `make kani-check` and
`make kani-ir` pass.

### `EP-M3` Documentation and full gates

Extend the developers' guide beside the canonical build-graph insertion text
with the validator contract: expected linear hash-set membership, stable
`O(m log m)` collision sorting by `Utf8Path`, every colliding occurrence,
retained spelling and encounter order, the Kani shapes, the absence of an
outputs-per-target cap, the indirect byte and fuel limits, expected-time
hashing with `RandomState`, platform-specific Camino/`std::path` equality, and
the work-count tests as the complexity check. Extend the design document's
duplicate-output bullet with sorted all-collision reporting and linear
validation time, and refresh the `sort_utils` helper inventory in
`docs/repository-layout.md`. Leave `docs/users-guide.md` unchanged.

Acceptance: `make check-fmt`, `make lint`, `make doc-coverage`, and `make test`
pass on the final candidate, and the draft PR is published.

## Concrete steps

Run from the repository root.

```plaintext
Red (EP-M1 semantics before the seam): the new integration cases pass because
they characterize existing behaviour; the work-count cases are added in EP-M2
and must fail against the seam's Vec scan and insertion sort.
Green (EP-M1): cargo nextest run --test ir_from_manifest_tests --all-features
Green (EP-M2): cargo nextest run --lib support::tests --all-features
              cargo nextest run --test ir_from_manifest_tests --all-features
              cargo nextest run --test ir_tests --all-features
Proofs (EP-M2): make kani-check && make kani-ir
Gates (EP-M3): make check-fmt, make lint, make doc-coverage, make test
```

Use the repository's standard Rust flags: `-D warnings -Zthreads=8` plus
`-Clink-arg=-fuse-ld=mold` on Linux. Capture long outputs with `tee` to
`/tmp/<action>-netsuke-<branch>.out`.

## Validation and acceptance

The change is accepted when:

- `tests/ir_from_manifest_tests/duplicate_outputs.rs` asserts the exact
  collision vectors for all listed scenarios, including the 4,096-output case.
- The two operation-count tests fail against the quadratic seam and pass after
  the remediation, with the comparator budget `4 × 1024 × 10 = 40,960`.
- `make kani-ir` remains green and the Kani harness source is unchanged.
- `make check-fmt`, `make lint`, `make doc-coverage`, and `make test` pass.
- The draft PR records the Lody session link and closes #977.

## Idempotence and recovery

Every edit is additive or a local replacement; rerunning the focused tests and
gates is safe. If a gate fails, read the captured log under `/tmp` before
re-running. Revert the milestone commit to return to the previous green
plateau. The generated 4,096-name YAML is built in memory and leaves no files.

## Artefacts and notes

Record the work-count failure transcripts and the final gate summaries here as
they are obtained.

```plaintext
EP-M2 red (seam with Vec scan and insertion sort):
  sibling_membership_stays_expected_linear_under_random_state_hashing
    saw 8386560 equality checks for 4096 outputs
  duplicate_diagnostics_sort_with_a_linearithmic_comparison_budget
    saw 523776 comparisons for 1024 collisions, budget 40960

EP-M2 green (HashSet membership and stable sort_by):
  2 tests run: 2 passed, 3599 skipped

EP-M2 integration after remediation:
  57 tests run: 57 passed, 0 skipped
  4,096-output case: 0.113 s (1.873 s on the quadratic seam)

EP-M2 Kani focused:
  make kani-check: Kani 0.67.0 matches tools/kani/VERSION
  duplicate_output_always_rejected: 1 successfully verified harness
  multiple_rule_shape_is_rejected: 1 successfully verified harness

EP-M2/EP-M3 gates on the initial candidate (base 689d364bf, head 332744fa9):
  make kani-ir:     24 successfully verified harnesses, 0 failures
  make check-fmt:   all checks passed
  make lint:        exit 0 (Rustdoc, Clippy, Whitaker, Python, Actions)
  make doc-coverage: 98.40% aggregate, threshold 80%
  make test:        exit 0 (nextest workspace and doctests)
  coderabbit review --agent --committed: 0 findings on 970b64746

EP-M3 gates on the rebased candidate (base b6498432e):
  head a9a21efeb: doc-coverage 98.41%, markdownlint pass, kani-ir 24 of 24,
                  coderabbit review --agent --committed 0 findings
  head e0c1bba2a: check-fmt, lint, and test pass (test/fixture delta)
  head 8cfc10e60: fmt, check-fmt, and markdownlint pass (ExecPlan delta)
```

## Interfaces and dependencies

Production interface:

```rust
#[cfg(not(kani))]
pub(super) fn collect_colliding_outputs<T, IsIndexed, Compare, S>(
    outputs: &[T],
    is_indexed: IsIndexed,
    compare: Compare,
    hasher: S,
) -> Option<Vec<T>>
where
    T: Clone + Eq + Hash,
    IsIndexed: Fn(&T) -> bool,
    Compare: Fn(&T, &T) -> std::cmp::Ordering,
    S: BuildHasher;
```

It is owned by `src/ir/from_manifest/support/sort_utils.rs`, is crate-private,
and has one production caller, which passes `RandomState::new()` so the keyed
hasher resists manifest hash-flooding. Tests access it through the support
module and inject a deterministic hasher, making their equality counts
reproducible without weakening production. No dependency changes are authorized
or needed; `HashSet`, `Hash`, `BuildHasher`, and `slice::sort_by` come from the
standard library, and Camino is already a dependency.

## Revision note

- 2026-12-02: Initial plan drafted from the approved coding plan, with the
  live-tree discovery that `insertion_sort_by` has no remaining non-production
  consumer and therefore must be deleted (D2).
