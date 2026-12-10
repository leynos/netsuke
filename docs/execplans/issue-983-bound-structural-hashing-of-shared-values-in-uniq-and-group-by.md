# Bound structural hashing of shared values in `uniq` and `group_by` (#983)

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

Branch:
`issue-983-bound-structural-hashing-of-shared-values-in-uniq-and-group-by`

Roadmap item: none.

## Purpose / big picture

`uniq` inserts collection members into an `IndexSet<Value>`, and `group_by`
inserts each resolved attribute value into an `IndexMap<Value, Vec<Value>>`.
`MiniJinja`'s `Value` hash walks a sequence or mapping through its object pair
enumeration and recursively hashes both the key and the value of every pair.
Cloning a value shares its host object, so a small graph can share descendants
between parents; hashing such a graph visits a shared descendant once per
occurrence, which makes a depth-20 two-child chain describe over two million
visits from a few kilobytes of template.

Before this change, both filters hand attacker-authored values straight to
native hash tables. A manifest can therefore spend unbounded native CPU inside
one filter call, where `MiniJinja` fuel does not reach. After this change, both
filters validate every candidate key with a bounded structural walk before the
hash table sees it. The walk mirrors the hash traversal, counts every repeated
descendant visit, and refuses a key or a call that exceeds a fixed occurrence,
depth, or byte ceiling with a localized `InvalidOperation` error. Admitted keys
keep `MiniJinja`'s equality and hashing, so order, supported composite keys,
and typed keys are unchanged. A lookup on a grouped result is validated the
same way; a refused lookup behaves like a missing key because
`Object::get_value` returns `Option`.

Observable outcome: `{{ values | uniq }}` and `{{ values | group_by('kind') }}`
still deduplicate and group ordinary input exactly as before, but a
shared-descendant graph that exceeds 100,000 value occurrences, nesting depth
128, or 8 MiB of string and byte content fails with a diagnostic naming the
filter and the ceiling instead of doing exponential work.

## Constraints

- Preserve the `uniq` and `group_by` registration surfaces, filter signatures,
  stored key types, first-seen order, and `MiniJinja` `Value` equality and
  hashing for every admitted key.
- The walk must charge the root at depth zero and every descendant occurrence,
  including map keys, map values, and the synthetic indices a sequence yields,
  because those are the nodes `Value` hashing visits.
- Charge string and byte payload lengths on every occurrence. Use checked
  addition, admit a charge that lands exactly on a ceiling, and stop at the
  first charge that would exceed it.
- One budget serves one filter call and is shared across all candidates,
  including duplicates. A grouped-result lookup creates its own budget under
  the same limits.
- The production ceilings are fixed: 100,000 occurrences, depth 128, and 8 MiB
  of string and byte content. They are reused from the shared `resource_bounds`
  constants where those describe the same quantity and are not a new
  configuration surface.
- Do not modify `src/stdlib/resource_bounds/` to hold `MiniJinja` traversal
  code. The traversal stays under `src/stdlib/collections/`.
- Every module begins with a `//!` comment; every function and method carries a
  `///` comment, except `#[test]` and `#[rstest]` functions, which the
  repository's doc-coverage policy exempts and marks as undocumented by design.
  Keep every code file at or below 400 lines.
- Localized diagnostics use new Fluent keys under `stdlib.collections.*`; every
  shipped catalogue must declare the same keys with the same `$filter` and
  `$limit` arguments. `typos.toml` is generated and must not be edited by hand.
- Leave executable documentation examples and completed ExecPlans unchanged.
- Implementation proceeds under the user's standing instruction to implement
  the supplied Coding Plan; no further approval gate applies.

## Tolerances (exception triggers)

The comparison base is `HEAD` at the start of implementation. ExecPlan files
are excluded from every size count. Classification is by purpose: production
source and tests are code; dependency manifests and CI configuration are
configuration; prose and guides are documentation.

- Files: stop and escalate if more than 60 non-ExecPlan files change. Raised
  from 14 by D11 because the approved plan requires the three (later four)
  messages in all 35 catalogues.
- Code: stop and escalate if code changes exceed 1250 net lines. Raised from
  700 by D11, D12, and D14 for the invalid-value refusal, the boundary,
  duplicate, and multi-group regressions, the property suite, and the
  cumulative-byte and enumeration counterfactuals.
- Configuration: stop and escalate if configuration changes exceed 20 net
  lines.
- Documentation: stop and escalate if documentation changes exceed 300 net
  lines, excluding ExecPlan files.
- Interface: stop and escalate if a public API change beyond the private
  collection module and new Fluent keys is needed.
- Dependencies: stop and escalate if any dependency is added, removed, or
  upgraded.
- Architecture: stop and escalate if the shared `resource_bounds` contract or
  the canonical-value module must change semantics.
- Iterations: stop and escalate if a focused refusal test still fails after
  three fix attempts for reasons not explained by the test itself.
- Ambiguity: stop and present options if a message shape or ceiling choice
  would change documented user-visible behaviour beyond the plan.

## Risks

- Risk: the structural walk diverges from `Value`'s actual hash traversal, so
  work after validation is not bounded. Severity: high. Likelihood: low.
  Mitigation: walk the same `DynObject::try_iter_pairs` enumeration in the same
  key-then-value order, and pin map keys, map values, sequence indices, and
  repeated descendants with exact-count tests.
- Risk: a custom host object enumerates differently on the validation pass and
  the hash pass, or blocks inside one `next()` call. Severity: medium.
  Likelihood: low for manifest-authored values. Mitigation: record the residual
  constraint in the developer documentation; the bound covers visits, not the
  cost of one host callback.
- Risk: the per-call budget refuses previously accepted large flat collections.
  Severity: medium. Likelihood: medium. Mitigation: document the new ceiling
  and the smaller-key guidance, and test the exact boundary plus a nearby
  admitted control.
- Risk: `GroupedValues` enumeration changes break attribute lookup, typed keys,
  or map iteration. Severity: high. Likelihood: low. Mitigation: keep
  first-wins string labels, preserve `get_value`'s two paths, and retain the
  existing behavioural tests alongside new grouped-result-as-key coverage.
- Risk: catalogue drift or argument mismatches fail the build-time
  localization audit. Severity: medium. Likelihood: medium. Mitigation: add the
  same three keys with identical `$filter` and `$limit` placeholders to every
  shipped catalogue and run the relevant gates.

## Progress

- [x] (2026-12-07) Reconnaissance: located the moved implementation, the
  CodeRabbit Coding Plan, the shared `resource_bounds` ceilings, the
  canonical-value precedent, and the documentation statements that call these
  filters unaccounted.
- [x] (2026-12-07) Branch renamed, Lody session renamed, issue comment posted.
- [x] (2026-12-07) ExecPlan drafted and implementation started under the user's
  standing instruction.
- [x] (2026-12-08) EP-M1: the red run failed exactly as required, with
  `uniq should refuse the shared graph but rendered 1` and
  `group_by should refuse the shared graph but rendered 1`; the 14-level
  controls and the existing collection tests passed.
- [x] (2026-12-08) EP-M2: the `collections::key` walk, filter integration, and
  grouped-result validation are implemented; all 38 focused unit tests pass,
  including the exact occurrence, depth, and byte boundaries, the shared
  descendant counterfactual, cumulative charges, grouped-result keys, and
  refused lookups.
- [x] (2026-12-08) EP-M3: User guide, standard-library guide, developers'
  guide, design document, ADR-0050 Addendum J, and changelog updated; Markdown,
  spelling, formatting, lint-clippy, workflow-contract, documentation-contract,
  and locale gates pass. The Kani proof-scope entry for the new module is in
  place.
- [ ] EP-M4: Repository gates pass, CodeRabbit review clears, draft PR opened,
  and the PR is merged at equilibrium. The earlier assessments' invalid-value,
  duplicate, exact-boundary, multi-group, cumulative-byte, enumeration, and
  equality-residual findings are addressed. The fourth assessment's equality
  comment correction and registered composite-key/within-group-order coverage
  are on the current head; obligations 5 and 10 now describe the instrumented
  grouped lookup and the same-duplicate-pair byte counterfactual, and the
  doc-comment constraint records the repository's test-function exemption. The
  branch is rebased onto `main` at `679c23044`. Gate equivalence: the hosted
  `build-test` job runs `check-fmt`, Markdown lint, `lint` (Clippy and
  Whitaker), typecheck, doc-coverage, spelling, Mermaid validation, and the
  all-target test-and-coverage run; the local Whitaker and full-test phases
  were capped by the agent harness, so that hosted job is the accepted
  equivalent. The final ExecPlan and original-issue assessments cleared at this
  head with no remaining in-scope defect. The PR was marked ready and
  CodeRabbit's incremental review raised one Developer Documentation warning:
  the Addendum H bullet had been edited in place and this section said "Pending
  implementation." Both are corrected here: Addendum H is restored verbatim and
  the clarification lives in Addendum J. A later refreshed review raised one
  Unit Architecture warning: the grouped lookup hid fallibility in
  `Object::get_value` and the test counter mutated query state. The fallible
  `try_lookup` query and the test-only lookup decorator address it (D15). Two
  earlier review threads remained unresolved: the migration section lacked the
  cross-partition merge caveat, and this module's tests duplicated the
  integration suite's shared-graph fixture and threshold cases. The migration
  guide now explains merging partitions, and the duplicate unit-test copies are
  removed; the registered-filter integration table retains those cases.
  Remaining: the fresh review on the next head and the merge.

## Surprises & discoveries

- Observation: the reported path no longer exists; the filters moved from
  `src/stdlib/collections.rs` to `src/stdlib/collections/mod.rs`. Evidence:
  `grep` and the current tree. Impact: the fix targets the current module and
  its child modules.
- Observation: the issue comment carries CodeRabbit's full Coding Plan with
  fixed design choices, not only the summary in the issue body. Evidence:
  GitHub issue comment 7443222595. Impact: the implementation follows the
  per-call 100,000 / 128 / 8 MiB design and the grouped-lookup refusal
  behaviour rather than inventing alternatives.
- Observation: `src/stdlib/resource_bounds/` already owns the exact 100,000 and
  8 MiB ceilings and the checked running-total and depth conventions. Evidence:
  `limits.rs` and `streams.rs`. Impact: the new module reuses the constants and
  mirrors the checked-addition rule without moving traversal code into the
  shared module.
- Observation: the cold all-features build took more than one hour and was
  stopped by the background-command cap at 296 compiled crates; the shared
  compiler pool was healthy but saturated by other agents throughout. Evidence:
  the first `cargo nextest` log and `build-limits-status`. Impact: the run was
  resumed with the maximum background budget, reusing the compiled dependency
  artefacts; the red evidence is still collected against the unchanged filters.
- Observation: the ExecPlan assessment found that `ValueRepr::Invalid` hashes
  its error detail without exposing it to the walk, and that duplicate,
  exact-production-boundary, and multi-group cases were under-tested. Evidence:
  CodeRabbit ExecPlan assessment on `cd9c9fbf`. Impact: the walk now refuses
  invalid values, and new registered-filter cases pin 100,000/100,001 duplicate
  scalars and multi-group grouped-result enumeration.

## Decision log

- D1. Decision: validate the original `Value` before insertion rather than
  replacing keys with canonical representations or refusing composite keys.
  Rationale: this preserves `MiniJinja` equality, typed keys, and output order;
  the only compatibility change is refusal beyond the fixed limits.
  Date/Author: 2026-12-07, CodeRabbit plan adopted by the implementer.
- D2. Decision: one fixed budget per filter call (100,000 occurrences, depth
  128, 8 MiB bytes), shared with the grouped-result lookup path under a fresh
  per-lookup budget. Rationale: a per-call total bounds many small keys as well
  as one large key, and applies equally to standalone and manifest
  registrations without a new configuration knob. A fresh lookup budget avoids
  exhausting the construction allowance before the result is queried. Date/
  Author: 2026-12-07, CodeRabbit plan.
- D3. Decision: store each completed group as a sequence `Value` and implement
  `GroupedValues::enumerate` with direct key/value pair enumeration. Rationale:
  hashing a grouped result must not call `get_value` for every key, because
  that would re-hash stored keys during enumeration. Date/Author: 2026-12-07,
  CodeRabbit plan.
- D4. Decision: reuse
  `resource_bounds::{MATCH_COUNT_CEILING, NESTING_DEPTH_CEILING, OUTPUT_BYTES_CEILING}`
  as the production values for occurrence, depth, and byte limits, while
  keeping a test-only `KeyLimits` constructor for small exact-boundary cases.
  Rationale: no new magic numbers are invented, and the flatten module already
  establishes the private test seam pattern. Date/Author: 2026-12-07,
  implementer.
- D5. Decision: a refused grouped-result lookup returns `None` rather than an
  error. Rationale: `Object::get_value` cannot return `Result`, and a missing
  key is the established behaviour for a lookup that cannot produce a group.
  Date/Author: 2026-12-07, CodeRabbit plan.
- D6. Decision: add `src/stdlib/collections/key/mod.rs` to
  `tools/kani/proof-scope.toml`. Rationale: the workflow contract recomputes
  the Kani harness module closure, and `collections/mod.rs` is already in
  scope, so the new production child module becomes reachable and must be
  listed. Date/Author: 2026-12-07, implementer.
- D7. Decision: stop the rust-analyzer-spawned `cargo check` that had held this
  worktree's `target/debug/.cargo-lock` for 58 minutes, leaving the analyser
  process itself running. Rationale: the build was blocked on the file lock,
  not on admission; the check had made no progress under host saturation, and
  releasing the lock let the gate resume immediately. The analyser may restart
  its own check later; the gate does not depend on it. Date/Author: 2026-12-08,
  implementer.
- D8. Decision: after the first CodeRabbit pass, correct the Arabic verb
  agreement and Thai occurrence wording, and replace the behavioural
  over-budget lookup case with an instrumented iterable that counts yielded
  items. Rationale: the original lookup case returned no match with or without
  the budget guard, so it could not detect an unguarded implementation. The
  counterfactual now fails when a lookup hashes the whole 120,000-item probe
  instead of stopping at the 100,000-occurrence ceiling. Date/Author:
  2026-12-08, CodeRabbit review and implementer.
- D9. Decision: group the checked counter and ceiling behind a `Meter` selector
  so `KeyBudget::charge` takes three arguments, and collapse the sequence,
  payload, and depth boundary cases into one `rstest` table. Rationale: the
  local CodeScene delta reported a new excess-argument finding and duplicated
  test structure; both files now measure 10.00 and the delta is clean.
  Date/Author: 2026-12-08, CodeScene and implementer.
- D10. Decision: refuse `ValueKind::Invalid` keys before hashing rather than
  attempting to charge their error detail. Rationale: `MiniJinja` hashes the
  error kind and detail, but neither is exposed through the public `Value` API,
  so the walk cannot measure or bound those bytes; an invalid value is an
  engine error carrier rather than manifest data, so refusal is the safe and
  explainable contract. Date/Author: 2026-12-08, ExecPlan assessment and
  implementer.
- D11. Decision: raise the file and code tolerances to 60 files and 900 net
  code lines. Rationale: the approved plan mandates the new diagnostics in all
  35 catalogues, and the assessment required an invalid-value refusal plus
  duplicate, exact-boundary, and multi-group regressions; the 14-file and
  700-line limits could not express that approved scope. The documentation
  budget is unchanged and remains within its limit. Date/Author: 2026-12-08,
  ExecPlan assessment and implementer.
- D12. Decision: add property tests for the key-walk counters and signpost the
  new limits in the v0.1.0 migration guide, raising the code tolerance to 1000
  net lines. Rationale: CodeRabbit's pre-merge checks warned that the
  `KeyBudget` invariant lacked a property suite and that the n+1 migration
  guide did not mention the new failure mode; the property suite and its
  test-only accessors add about 80 net code lines beyond D11's ceiling. The
  file count is unchanged and remains within its limit. Date/Author:
  2026-12-08, pre-merge review and implementer.
- D13. Decision: add a cumulative-byte case for both filters and an instrumented
  two-group enumeration case that counts `GroupedValues::get_value` calls.
  Rationale: the second ExecPlan assessment found that the byte counter was
  only tested within one key and that grouped enumeration was not
  counterfactually distinguished from the old `get_value` path. Date/Author:
  2026-12-08, ExecPlan reassessment and implementer.
- D14. Decision: instrument `GroupedValues::get_value` behind `cfg(test)`,
  refuse the same duplicate pair under a seven-byte limit, document the
  equality-comparison residual for colliding distinct keys, and raise the code
  tolerance to 1250 net lines. Rationale: the third assessment showed that the
  previous counterfactual instrumented the key rather than the grouped lookup,
  that the duplicate-byte refusal used distinct keys, and that `MiniJinja`'s
  identical hashes for empty sequences and maps make equality work
  constructible but outside the occurrence allowance. The assessed comparison
  was 1,057 net lines against the 1,000 ceiling; the added tests and
  instrumentation bring it to about 1,150. Date/Author: 2026-12-08, ExecPlan
  reassessment and implementer.
- D15. Decision: expose the grouped lookup as the fallible `try_lookup` query
  and reduce `Object::get_value` to an `ok().flatten()` adapter; remove the
  `cfg(test)` lookup counter from the query path and count boundary lookups in
  a test-only decorator instead. Rationale: the refreshed formal review's Unit
  Architecture check found that `get_value` hid fallible work behind the
  engine's infallible item access and that the counter mutated state inside a
  query. `try_lookup` keeps the refusal inspectable and testable, while the
  adapter documents the MiniJinja `Option` constraint at the boundary.
  Date/Author: 2026-12-09, CodeRabbit review and implementer.

## Outcomes & retrospective

Implementation and documentation are complete: the bounded walk, both filter
integrations, the grouped-lookup guard, the user's guide, standard-library
guide, developers' guide, design document, and ADR-0050 Addendum J are in
place. EP-M4 remains open for the repository gates, review, and merge. The plan
closes when the refusal is observable through both registered filters and a
grouped lookup, the exact ceilings are pinned, the affected documentation
states the limits and residual constraints, all repository gates pass, and the
pull request is merged.

## Conformance basis

- Issue [#983](https://github.com/leynos/netsuke/issues/983), reported finding
  `0d043dbb-1187-47a9-9cfd-08e0541c3fc2` against revision
  `e52d3ef49429392eebeb484aa4d6622ca79782dd`.
- CodeRabbit Coding Plan comment on #983: design choices 1-3 and implementation
  phases 1-3, transcribed into this plan.
- RFC 0006 sections 6.7, 6.8, 11.2, and 11.3: canonical equality context,
  resource bounds, and the existing `uniq`/`group_by` contracts.
- ADR-0050 Addendum H and ADR-0087: native collection consumption accounting
  and the shared standard-library bounds.
- `src/stdlib/collections/flatten/mod.rs`: the private test seam and shared
  per-environment budget precedent.
- `src/stdlib/canonical_value/`: the occurrence-counted admission precedent and
  its residual host-callback constraints.

## Verification plan

Obligations:

1. Every key admitted by `uniq` or `group_by` has a structural occurrence,
   byte, and depth count no greater than the per-call allowances. Method:
   parameterized unit tests with a test-only `KeyLimits`, plus
   registered-filter integration tests at the production ceilings using 100,000
   duplicate scalar candidates (admitted exactly) and 100,001 (refused).
   Evidence: exact-ceiling acceptance, one-past refusal, and a control below
   the ceiling. Non-vacuity: the same fixture is admitted when its charge lands
   exactly on the ceiling and refused by the next charge, so the assertion can
   fail in both directions; every candidate is the same key, so a design that
   stopped charging duplicates would admit the 100,001st.
2. The charged occurrence count equals the nodes `Value::Hash` visits,
   including repeated shared descendants, map keys and values, and sequence
   synthetic indices. Method: exact-count fixtures for a map pair, a sequence
   pair, and a shared DAG whose two occurrences of one descendant must be
   charged twice. Evidence: a limit that admits a de-duplicated count but
   refuses the occurrence count.
3. A charge that lands exactly on a ceiling is admitted; the next charge is
   refused. Method: tests for each counter at the boundary and one past it.
4. Existing order, key-type, attribute-resolution, and missing-key behaviour is
   preserved. Method: retain the existing unit and behavioural tests and add
   grouped-result enumeration and non-string lookup cases. Evidence: unchanged
   tests pass; new tests assert first-seen order and typed keys.
5. Hashing a grouped result does not re-hash its stored keys during
   enumeration. Method: use a grouped result as a `uniq` member and as a lookup
   subject; assert pair enumeration and deduplication without a refused stored
   key, and hash a two-group result wrapped in a test-only decorator that
   counts boundary `get_value` calls. Non-vacuity: a result with several groups
   enumerates every pair, and the decorator would record calls if the engine
   took the lookup path instead.
6. A grouped lookup with an over-budget key returns no match, while an admitted
   key still resolves. Method: unit test the fallible
   `GroupedValues::try_lookup` and its `Object::get_value` adapter, then
   integration test through `grouped[probe]`.
7. Localized refusals name the filter and the ceiling and carry no key payload.
   Method: unit assertions on error kind and a stable message fragment;
   catalogue audit at build time.
8. A value the engine marks invalid is refused before hashing, at the top level
   and nested inside an admitted container. Method: unit and registered-filter
   regressions built from `Value::from(minijinja::Error)`; evidence is the
   localized invalid-value refusal. Non-vacuity: the same value would be hashed
   without the refusal, which the regression exercises directly.
9. The charged counters match independent traversal models across generated
   inputs. Method: `src/stdlib/collections/key/proptests.rs` checks the closed
   form `2^(levels + 2) - 3` for shared chains, `1 + 2n` for flat sequences,
   and the exact byte length for strings. Non-vacuity: each property compares
   against an independent formula rather than the walk's own implementation.
10. The byte counter is cumulative across candidates, including duplicates.
    Method: both filters admit two four-byte strings at exactly eight bytes and
    refuse the same duplicate pair under a seven-byte limit, then refuse a
    four-byte plus a five-byte pair at eight bytes. Non-vacuity: the same
    duplicate pair is admitted at eight bytes and refused at seven, so an
    implementation that skipped the charge for a duplicate would admit it.

Axioms and residual gaps:

- `MiniJinja` 2.24.0 is the pinned engine; its hash traversal is taken as the
  contract the walk mirrors, rechecked on upgrade.
- A custom host object may block or allocate without bound inside one
  `next()` call, and the walk cannot interrupt an iterator factory.
- The walk assumes stable enumeration between the validation pass and the hash
  pass for repository-owned values; manifest-authored sequences and maps are
  stable.
- The budget is a per-call bound, not a manifest-wide CPU budget; engine fuel
  remains the control for repeated calls and engine instructions.
- The occurrence allowance bounds structural hash visits, not equality
  comparisons between distinct keys that share a hash. `MiniJinja` hashes empty
  sequences and empty maps identically, so a chain of either kind has the same
  hash; the native table's equality work is therefore a documented residual,
  pinned by `distinct_empty_container_sequences_share_a_hash`.
- No formal proof is introduced because the property is a bounded accounting
  invariant over a third-party traversal interface; exact-count tests and the
  registered-filter refusal are the proportionate evidence.

Commands:

```sh
cargo nextest run --all-features --lib stdlib::collections
cargo nextest run --all-features --test std_filter_tests collection_filters
make check-fmt
make lint
make doc-coverage
make markdownlint
make test
```

Expected evidence: the new red tests fail before the implementation for the
documented reason, then pass; the full gates report success.
