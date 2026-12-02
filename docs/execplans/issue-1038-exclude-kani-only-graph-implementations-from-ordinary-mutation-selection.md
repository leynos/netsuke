# Exclude Kani-only graph implementations from ordinary mutation selection (issue #1038)

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances (exception triggers)`, `Risks`, `Progress`,
`Surprises & discoveries`, `Decision log`, `Outcomes & retrospective`,
`Conformance basis`, and `Verification plan` must be kept up to date as work
proceeds.

Status: COMPLETE

## Purpose / big picture

The ordinary, test-based mutation lane reported six false survivors from four
implementations in [`src/ir/graph/mod.rs`](../../src/ir/graph/mod.rs) that
exist only under `#[cfg(kani)]`. Those implementations are absent from the
`cargo test` binaries the lane judges mutants with, so no mutation inside them
can ever make those tests fail.

The six, from `mutation-report-root-0/missed.txt` of run
[40850417835](https://github.com/leynos/netsuke/actions/runs/40850417835) at
`e52d3ef4`:

| Location                  | Mutant                                                                 |
| ------------------------- | ---------------------------------------------------------------------- |
| `src/ir/graph/mod.rs:77`  | `insert_edge -> EdgeId` with `Default::default()`                      |
| `src/ir/graph/mod.rs:138` | `output_index` with `Box::leak(Box::new(Default::default()))`          |
| `src/ir/graph/mod.rs:152` | `edge_id_for_output -> Option<EdgeId>` with `None`                     |
| `src/ir/graph/mod.rs:152` | `edge_id_for_output -> Option<EdgeId>` with `Some(Default::default())` |
| `src/ir/graph/mod.rs:194` | `target_for_output` with `None`                                        |
| `src/ir/graph/mod.rs:194` | `target_for_output` with `Some((Box::leak(..), Box::leak(..)))`        |

The fix is four item-level `#[mutants::skip]` attributes at the original base.
What needs proving is not that the attributes exist but that the lane's
**selection** changed: those four are gone from the inventory, and nothing else
was lost.

That four-skip description is the original-base scope. #1198 later consolidated
`edge_id_for_output` and `target_for_output` into shared logic, so the final
tree carries two skips (`insert_edge` and `output_index`); the contract's
fourteen subjects are two proof-only, one production twin, and eleven shared
methods. The inventory comparison below records both bases.

## Constraints

- Use the CI-pinned cargo-mutants — `27.1.0`, now pinned in
  [`tools/cargo-mutants/VERSION`](../../tools/cargo-mutants/VERSION) — and
  observe selection from it rather than modelling it.
- Do not exclude the graph file, the `impl` block, or every function sharing
  these names. The `cfg(not(kani))` counterparts stay selected.
- Keep `replace_edge_for_output` and the other shared graph logic eligible.
- Preserve the Kani proof lane, the proof inventory, and the mutation-evidence
  compile gate.
- Do not describe removal from the ordinary lane as improved proof strength or
  as newly killed mutants.
- Preserve the workflow's resource limits and scheduling.
- The contract must not become a second implementation of cargo-mutants.

## Tolerances (exception triggers)

- Scope: if the work needs changes outside `src/ir/graph/mod.rs`, the
  `tests/mutation_selection*` support, `tools/cargo-mutants/`, the caller
  workflow contract, `ci.yml`, the developers' guide, and this plan, stop and
  re-plan.

  Scope revision recorded 2026-12-02 at assessment: the implementation
  necessarily also adds the `mutants` dependency and the `quote`/`proc-macro2`
  development dependencies to `Cargo.toml` and `Cargo.lock`, the
  `test-mutation-selection` Makefile target and its target-contract entry, and
  the caller workflow's `cargo-mutants-version` input. These are part of the
  accepted design rather than out-of-scope drift; the original list omitted the
  dependency and target plumbing.
- Oracle: if the pinned tool cannot answer the selection question through
  `--list --json`, stop rather than fall back to source inspection.
- Kani compatibility: if the attributes break the Kani lane, stop; that lane is
  a hard constraint.

## Risks

- **Treating a model as an oracle.** The first design did exactly this; see
  *Surprises & discoveries*.
- **Absence as weak evidence.** "The proof-only mutants are not listed" is also
  what an empty or wrongly scoped inventory produces, so the contract needs a
  positive witness and a vacuity guard.
- **Brittleness.** Pinning a total or a rendered name would fail on edits that
  leave the requirement intact.

## Progress

- [x] (2026-11-25) Confirmed the branch had no `issue-1038` remote counterpart;
      renamed the branch; set the session title.
- [x] (2026-11-25) Added the `mutants` dependency and the four skips. Measured
      with the pinned tool: `--list` drops exactly the six reported survivors
      (31 entries to 25) and adds nothing.
- [x] (2026-11-25) `make kani-full`: `Complete - 17 successfully verified
      harnesses, 0 failures`.
- [x] (2026-11-26) Added a source-shape contract with a handwritten selection
      model. Fifteen CodeRabbit rounds hardened it; each round found another
      distinction the model lost.
- [x] (2026-11-30) **Replaced that model entirely** on review guidance. The
      contract now observes the tool. The model and its tests were deleted, not
      repaired.
- [x] (2026-11-30) New contract: `tests/mutation_selection_tool_tests.rs` plus
      five support modules; `make test-mutation-selection`; a `mutation-selection`
      CI job; the pin file.
- [x] (2026-11-30) Removed the issue-specific YAML exclusion-list comparison.
      The caller's globs are now fed to the real inventory run, where a broad
      exclusion that touches a designated implementation shows up as a missing
      mutant. The residual gap is recorded rather than closed: an exclusion
      naming some *other* proof-only file is not detected, because the contract
      pins fourteen implementations rather than the whole inventory.
- [x] (2026-12-02) Rebased onto `main` at `689d364bf`. #1198 had consolidated
      the `cfg(kani)` and production halves of `edge_id_for_output` and
      `target_for_output` into `stored_output` and `edge_entry_for_output`, so
      two of the original four proof-only implementations no longer exist. The
      final branch carries two skips; the fourteen subjects are two proof-only,
      one production twin, and eleven shared methods.
- [x] (2026-12-02) Fixed the recorder contract: it now observes the `mutants`
      subcommand and exercises a temporary path containing spaces and shell
      metacharacters. Raised #1240 for the wider exclusion guarantee and
      recorded the lost whole-set assertion.

## Surprises & discoveries

**A handwritten model of another tool's selection is a second implementation,
and it will be validated against itself.** The first contract's reader
eventually modelled exclusion inheritance, `cfg_attr` parsing, eligibility
(`unsafe`, `new`, empty bodies), `Default` impls, cfg satisfiability over 12
atoms, and the rendered identity of implementations. Each round of review found
the next distinction it lost: a bare method name, then the last path segment,
then the module path, then the implemented trait, then generic arguments, then
a string literal inside a const-generic expression. Fixing the class rather
than the case did not end it, because the tool has more classes than a test
should enumerate. The lesson is that the reader's probes tested the model's
self-consistency, not its fidelity; only the tool can be the oracle.

**`--list --json` is both the oracle and cheap.** It emits structured records
with `span`, `function.span`, `replacement`, `genre`, and `name`, and it
compiles nothing. The whole contract — ordinary tree, counterfactual, and five
seeded defects — runs in about five seconds.

**Attribution must be by containment, not by name or by span equality.** The
tool's `function.span` includes leading doc comments, so it does not equal a
`syn` item's span, and the reported function name is identical for both halves
of a `cfg(kani)`/`cfg(not(kani))` pair. A record is attributed to the
implementation whose lines contain the record's own start line.

**Line numbers are not comparable across the pair.** Removing the attribute
lines shifts everything below them, so the counterfactual comparison uses each
mutation's offset within its implementation, not its absolute line.

**The base moved under the contract.** #1198 consolidated the `cfg(kani)` and
production halves of `edge_id_for_output` and `target_for_output` into
`stored_output` and `edge_entry_for_output`. Rebasing therefore removed two of
the four skips rather than resolving a textual conflict around them: those
implementations are now shared, judged by the ordinary lane, and must stay
selected. The subject table changed with the code, which is the same signal the
contract exists to give.

**An `impl`-level skip produces an empty inventory, not a partial one.** The
first version treated an empty inventory as an error; it is in fact the
strongest form of over-exclusion and had to be reported as such.

## Decision log

- **Item-level `#[mutants::skip]`, not a path or name exclusion.** The file
  glob is path-scoped; a function-name regex matches both halves of a pair; a
  location-qualified regex is pinned to line numbers. Only the item attribute
  is both narrow and stable.
- **`mutants` as a regular dependency.** The attribute path must resolve where
  `cfg(kani)` holds; an ordinary build strips the item before resolution, so it
  compiles clean there and raises no `unused_dependencies` warning.
- **The tool is the oracle.** Selection is observed, never modelled. The
  narrow syntax locator identifies the *subject*, and decides nothing about
  selection.
- **Relations, not totals.** Fourteen designated implementations with a
  counterfactual. No golden inventory and no expected count, so unrelated
  mutations may evolve.
- **`#[ignore]`d tests behind a make target.** The contract needs the pinned
  binary, and it must not run inside the mutation lane's own `cargo test`
  invocation, where the tool would re-invoke itself once per mutant.
- **The YAML exclusion list is no longer compared to a hardcoded copy.** The
  caller's globs are fed to the real inventory run; a hardcoded list could only
  agree with itself.
- **The lost whole-set assertion is recorded, not papered over.** The branch
  removes the exact `exclude-globs` comparison and checks each entry's shape
  plus fourteen designated implementations. That is narrower than the assertion
  it replaced, so #1240 tracks the wider behavioural guarantee and the
  tool-based evidence that effective exclusions suppress no ordinary mutation
  opportunity elsewhere. The replacement does not preserve every previous
  guarantee.
- **The upstream command boundary is not re-implemented here.** The lane's
  command construction lives in `leynos/shared-actions`
  (`workflow_scripts/mutation_run_cargo.py`, `build_arguments`), which is not
  vendored. What this repository can exercise is its own runner's command
  construction, which a recording executable does, and the *resulting
  selection*, which the inventory run does. A local re-implementation of the
  upstream boundary would not be workflow coverage.

## Conformance basis

- `AGENTS.md` — dependency policy, doc-comment rules, the 400-line file limit,
  en-GB-oxendict spelling, and the rule that a test exercises the boundary that
  owns the promise.
- [ADR-0073](../adrs/adr-0073-split-the-kani-mutation-compile-gate.md) — the
  split Kani mutation compile gate and its negative control.
- [ADR-0039](../adrs/adr-0039-run-the-kani-proofs-on-a-pull-request-only-when-their-inputs-change.md)
  — the proof lane's trigger policy.
- [ADR-0059](../adrs/adr-0059-keep-compile-time-contracts-out-of-timed-tests.md)
  — compile work outside timed tests.

## Verification plan

Selection, from the pinned tool:

```sh
make test-mutation-selection
```

which asserts the installed `cargo-mutants` matches
`tools/cargo-mutants/VERSION`, then runs the ignored contract tests:

```sh
cargo nextest run --test mutation_selection_tool_tests --all-features \
  --run-ignored all
```

Gate set, run sequentially: `make check-fmt`, `make lint`, `make doc-coverage`,
`make test`, `make test-workflow-contracts`, `make markdownlint`.

The Kani lane is exercised by `make kani-full`. The mutation compile gate is
`make test-kani-mutations`; see *Outcomes* for its state on this host.

## Outcomes & retrospective

The issue's acceptance criteria were met at the branch's original base:
`--list` returned 25 entries instead of 31, exactly the six reported survivors
were gone, and nothing was added. After rebasing onto #1198, two of those four
implementations were consolidated into shared logic, so the final tree carries
two skips. It lists 29 entries with them and 31 without; the two extra records
are the proof-only `insert_edge` and `output_index`. The former Kani halves of
`edge_id_for_output` and `target_for_output` are shared and stay selected.

The delivery was redesigned at review. The first version shipped a roughly
2,400-line contract that modelled cargo-mutants in order to predict it. The
replacement is about 1,300 lines of test support that asks the tool, and it is
smaller, faster, and able to fail for its own reasons: five seeded defects —
removed skip, skip moved to the twin, `impl`-level skip, file-wide lane
exclusion, name-wide `--exclude-re` — each produce the specific violation the
contract names, rather than any failure at all.

Two things were corrected rather than accommodated during the work. A test
expectation about `any(kani, all(unix, not(unix)))` was wrong under exact
evaluation and was fixed in the test, not in the code. And the invocation-shape
test's expected argument list omitted the `mutants` subcommand; the recorder
caught it, and it now observes that subcommand as well as a temporary path
containing spaces and shell metacharacters.

### Residual risk

`--list` establishes what the lane *would* mutate. It says nothing about
whether a mutant is killed, and nothing about any proof. Those remain the
mutation lane's and the proof lane's business, and the guide says so.

`make test-kani-mutations` did not complete on this host: it timed out twice at
its 900 s prewarm allowance under compile-admission starvation, with zero
compilation units admitted in the second run. The one thing this change could
have broken there — line shifts displacing the committed proof patches — was
checked directly: all 43 patches on the final tree pass `git apply --check`
(the original base had 30). The timeout is filed as separate work rather than
recorded as a pass.
