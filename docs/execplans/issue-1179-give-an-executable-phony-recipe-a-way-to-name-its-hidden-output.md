# Issue 1179: Give an executable phony recipe a way to name its hidden output

This ExecPlan is a living document. Keep `Progress`, `Surprises & discoveries`,
`Decision log`, and `Outcomes & retrospective` current as implementation
proceeds.

Status: COMPLETE

The two approval gates named in the issue's plan — the shape of the new
`Action` field and the reserved variable name — were answered by the maintainer
before implementation: a Boolean field and `NETSUKE_PHONY_OUT`.

Issue: [#1179](https://github.com/leynos/netsuke/issues/1179)

Prerequisite pull request: [#1166](https://github.com/leynos/netsuke/pull/1166)
and
[ADR-0084](../adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md).

## Purpose and big picture

An executable `phony` edge runs its recipe against a hidden output under
`.netsuke/phony/edge-<digest>`, and the manifest name becomes a native Ninja
`phony` alias. Ninja 1.11.1's `ImplicitDepLoader::LoadDepFile` accepts a
Makefile-style depfile — a `depfile` binding without `deps` — only when the
depfile's primary target equals `edge->outputs_[0]`, which is now the hidden
path. No recipe can name that path today: `{{ outs }}` is lowered from the
declared names during IR construction, before the phony lowering runs, and
`$out` is a literal shell variable because the Ninja writer doubles every
dollar.

After this change a programmatic IR caller can mark an action so that its
recipe receives the hidden path in a reserved environment variable,
`NETSUKE_PHONY_OUT`. A recipe that writes `"$NETSUKE_PHONY_OUT: generated.h"`
into its `depfile` produces an entry Ninja loads on the next invocation, so the
discovered producer runs before the recipe. The first invocation cannot use a
depfile it is about to write; same-invocation discovery stays out of scope and
is documented as such.

The change is confined to the IR and the Ninja backend. Generation stays a pure
translation of the graph, the hidden output stays unmaterialized, public phony
aliases and reserved namespaces are untouched, action deduplication still emits
one rule per action, and graphs that do not opt in keep byte-identical output
and byte-identical action digests.

## Conformance basis

- Issue [#1179](https://github.com/leynos/netsuke/issues/1179): acceptance
  criteria, corrected on the issue by the maintainer to second-invocation
  ordering.
- [ADR-0084](../adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md):
  the hidden-output lowering this work extends.
- [ADR-0088](../adrs/adr-0088-name-an-executable-phony-hidden-output-from-its-recipe.md):
  the decision this plan implements.
- `docs/documentation-style-guide.md` and `AGENTS.md`: prose, testing, and
  change-size conventions.

Requirement identifiers used below:

- `REQ-REF-1`: an opted-in recipe can name its edge's hidden output through one
  reserved environment variable, on POSIX, Bash, and PowerShell.
- `REQ-REF-2`: a Makefile-style depfile written against that name is loaded on
  the next invocation and orders the discovered producer first.
- `REQ-ELIG-1`: an opted-in action on an edge without a hidden output is
  refused before any text is written.
- `REQ-DET-1`: generation is byte-identical for one graph, environment,
  platform, shell selection, and Netsuke version.
- `REQ-COMPAT-1`: existing action digests and non-opted-in output are unchanged.

## Constraints

- Do not add a manifest surface, an AST field, `deps_from`, or any new marker
  syntax. Only programmatic IR construction reaches the new field, because the
  manifest loader never sets `Action.depfile` or `Action.deps_format` in beta4.
- Preserve `{{ outs }}` semantics, literal recipe dollars, public phony aliases,
  all three reserved namespaces, force-node placement, and action deduplication.
- Keep `ActionHasher` golden digests unchanged for actions that do not opt in.
  An opted-in action must hash differently, because it emits differently.
- Generation must not read the filesystem and must not remove the hidden output
  or the force node.
- Refuse ineligible edges before writing any rule or edge text in both writers,
  with one typed error shared by the string writer and the bundle writer.
- No `unsafe`, no new dependency, no build-configuration change.
- Prose wraps at 80 columns; use en-GB-oxydict spelling and Oxford style.

## Context and orientation

The pipeline this plan touches:

1. `src/ir/graph/mod.rs` defines `Action` (shared, hashed) and `BuildEdge`
   (per-target paths and the `phony`/`always` flags).
2. `src/ir/from_manifest/support/mod.rs::register_action` builds every manifest
   action with `depfile: None` and `deps_format: None`, so manifests cannot
   reach the depfile path at all.
3. `src/ninja_gen/edge_metadata.rs::for_edge` resolves an edge's action,
   classifies the edge as `DependencyOnly`, `Executable`, or `ExecutablePhony`,
   and selects the hidden output through `force_run::hidden_output`.
4. `src/ninja_gen/display_edge.rs` writes either one statement or the hidden
   statement plus the public alias.
5. `src/ninja_gen/mod.rs::generate_into_with_binding` and
   `src/ninja_gen/dyndep/mod.rs::generate_bundle_inner` are the two writers.
   Both call `write_action_rules`, then `edge_metadata::for_edge`, then
   `DisplayEdge`.
6. `src/ninja_gen/rule_utils.rs::write_action_rules` renders one rule per
   action through `NamedAction::write_into_with_interpreter`, which converts
   the recipe to `ShellText` and passes it to `RecipeShell::command_value_*`.

Size survey. The change touches roughly 20 files. The code category is
estimated at 900 net lines: about 250 for the new emission module and its
prelude, 150 for the field and its construction sites, 250 for generation and
determinism tests, 200 for real-Ninja tests, and 50 of adjustments. The 90
`Action` struct literals already in the tree are mechanical one-line additions
and are counted in that figure. Documentation is estimated at 250 net lines
across four files. Configuration is expected to be zero lines. No comparable
historical plan measured these categories, so the tolerances below are a first
estimate rather than a refinement.

## Evidence

Probed against Ninja 1.11.1 in a scratch directory before designing the
emission:

- An edge-level `command` binding overrides the rule's command and honours
  `$$`-escaped literal dollars, so a recipe can read a shell variable the
  generator set.
- Edge-level bindings are evaluated eagerly against the file scope. Inside an
  edge-level `command`, `$in`, `$out`, `$rspfile`, and any variable declared on
  that edge expand to the empty string. The override therefore carries literal
  text only, and the response-file path must be baked in rather than referenced
  through `$rspfile`.
- Empty `rspfile =` and `rspfile_content =` bindings clear values inherited
  from the rule, and Ninja accepts them on an edge that declares neither.
- A rule-level `depfile` stays visible on an edge that carries an edge-level
  `command`; a pre-written depfile naming the hidden output loaded at scan time
  and ordered the producer first.
- A depfile whose primary target differs from `outputs_[0]` is refused by
  `LoadDepFile`, matching the issue's measurement.

## Plan of work

Milestone `EP-M1` establishes the prerequisites and the records. It ends when
the branch sits on the #1166 head, ADR-0084 and the `.netsuke/phony` lowering
are reachable, and the ExecPlan plus the Proposed ADR are committed.

Milestone `EP-M2` adds the typed opt-in. It ends when `Action` carries
`names_hidden_output`, every construction site sets it, the public API fixture
constructs an opted-in action, and the hasher suite proves unchanged golden
digests plus a different digest for an opted-in action.

Milestone `EP-M3` binds the hidden output at emission. It ends when an opted-in
executable phony edge emits an edge-level `command` override carrying the
prelude, the rule stays shared, ineligible edges are refused by one typed error
in both writers, and generation tests pin the shapes, the PowerShell decode,
the response-file fallback, and literal-dollar preservation.

Milestone `EP-M4` proves the runtime and determinism contracts. It ends when
real-Ninja two-invocation tests show the discovered producer running before the
recipe with and without `deps`, for ordinary and serial-bundle generation, and
when determinism properties cover opted-in phony graphs.

Milestone `EP-M5` documents the reference and closes the records. It ends when
the users' guide, developers' guide, design document, ExecPlan, and ADR agree
with the implementation and the full gate set passes.

## Verification plan

Obligations and their methods:

- `REQ-REF-1`, ordinary POSIX. A real-Ninja test runs a phony consumer whose
  recipe writes a depfile naming `"$NETSUKE_PHONY_OUT"` and leaves a copy of
  it, because a `deps = gcc` statement makes Ninja delete the depfile once it
  records the inputs. Witness: the copy's first line names the hidden path as
  its primary target and lists the generated input, and `ninja -t deps` records
  that input against the same hidden output. Both routes — the generator's
  translation and an explicit `deps = gcc` — are covered, and the second
  invocation orders the producer before the recipe.
- `REQ-REF-1`, PowerShell. A generation test decodes the Base64 UTF-16LE
  payload and asserts the `$env:NETSUKE_PHONY_OUT = '…'` assignment precedes
  the recipe text. PowerShell is not installed on the gate host, so this
  obligation is discharged at the encoding boundary; that gap is recorded in
  `Risks`.
- `REQ-REF-2`. Real-Ninja, two invocations, without `deps` and with
  `deps = gcc`. The producer is `always`-dirty so both invocations can be
  observed. Acceptance is `order.log` ending `produce`, `consume` on the second
  invocation, and the first invocation logging `consume` only. No timestamp
  comparison. Non-vacuity: the existing control test shows that the same graph
  without a matching depfile never runs the producer.
- `REQ-ELIG-1`. Table tests over a non-phony edge, a dependency-only edge, and
  an outputless edge, run through both public entry points, asserting the typed
  error identifies the action and the edge outputs, and that no partial text
  was produced.
- `REQ-DET-1`. A proptest arm materializes one graph under two insertion orders
  and compares the complete bundle, now including an opted-in phony edge with
  generated content. Non-vacuity: the arm already fails when the orders
  genuinely differ and none of the observed cases perturbed insertion, so the
  tally cannot go quiet. A process test emits the same graph in two child
  processes and compares bytes.
- `REQ-COMPAT-1`. The existing golden-digest table must pass unchanged. A new
  row asserts an opted-in action differs from its non-opted-in twin.

Axioms. Ninja 1.11.1's `LoadDepFile` target check and its edge-binding
evaluation order are treated as documented external behaviour, evidenced by the
probes above and by the real-Ninja tests rather than by inspecting Ninja's
internals in the suite. `shell_quote`'s PowerShell single-quote encoder is
treated as correct for literal values; the prelude only ever encodes a
generated reserved-namespace path.

No new lemma requires a formal prover: the decision is an emission-shape
change, and every property is an equality over generated text or a two-process
observation.

## Tolerances (exception triggers)

- Code: 900 net lines exclusive of ExecPlan files. Escalate at 1,000.
- Documentation: 250 net lines exclusive of ExecPlan files. Escalate at 350.
- Configuration: 0 net lines. Any change to `Cargo.toml`, a workflow, or build
  configuration is an escalation.
- Files touched: 30, excluding the ExecPlan. Escalate at 35.
- If the PowerShell response-file fallback needs more than 60 net lines of new
  transport code, stop and record options rather than growing it silently.
- If an existing snapshot or golden digest changes for a graph that does not opt
  in, stop: the change is not byte-compatible.

## Risks

- The reserved variable could collide with a user's own environment variable of
  the same name. Mitigation: the name is documented as reserved, and the recipe
  only reads it if the action opts in; a user variable of the same name is
  overwritten for that recipe only.
- A recipe that opts in but is emitted for a shell whose transport cannot carry
  the prelude would silently lose the variable. Mitigation: one prelude builder
  covers Posix, Bash, and PowerShell, and every branch is covered by a
  generation test.
- The PowerShell override cannot be executed on this Linux gate host.
  Mitigation: assert at the encoding boundary, and record the residual gap here
  and in the ADR.
- An opt-in action with an oversized PowerShell payload could exceed the
  response-file path's direct-command limit. Mitigation: the literal
  response-file transport is implemented and tested by decoding.
- The public `Action` struct gains a field, so an external struct literal stops
  compiling until it names the new field. Mitigation: record the break in the
  users' guide's migration note and in the ADR; the field has a documented
  default and the crate is pre-1.0.

## Progress

- [x] (2026-11-30) Baseline verified on the #1166 head: ADR-0084 exists, the
      `.netsuke/phony` lowering is reachable, and
      `tests/ninja_phony_depfile_tests.rs` pins four depfile outcomes.
- [x] (2026-11-30) Ninja 1.11.1 probes recorded under `Evidence`.
- [x] (2026-11-30) Maintainer answered both approval gates: Boolean field,
      `NETSUKE_PHONY_OUT`.
- [x] (2026-11-30) ExecPlan and Proposed ADR written.
- [x] (2026-11-30) `EP-M2` typed opt-in, construction sites, fixture, hasher
      coverage. The golden-digest table passes unchanged and the new case proves
      an opted-in action hashes differently.
- [x] (2026-11-30) `EP-M3` preflight, prelude, edge-level override, generation
      tests. Twelve generation tests pass and the library suite is green.
- [x] (2026-11-30) `EP-M4` real-Ninja two-invocation tests and determinism.
      Seven depfile tests pass, the rotation property passes, and the
      two-process comparison passes.
- [x] (2026-11-30) `EP-M5` documentation. The users' and developers' guides, the
      design document, and the migration guide describe the reference, the
      alternative, and the migration. The full gate set is green on
      `1a7b1cc67`: `check-fmt`, `lint` (including Whitaker, Python and Actions
      lint), `doc-coverage` at 98.45%, `test` (6916 nextest and every doctest),
      `test-workflow-contracts`, and `markdownlint`.
- [x] (2026-11-30) First CodeRabbit CLI review answered. Its three findings were
      verified and fixed: the design example now doubles the recipe dollar, the
      POSIX emission tests name `RecipeShell::Posix` instead of relying on the
      host default, and the process-test support moved into `opted_in.rs`.
- [x] (2026-12-01) Close-out of the implementation. Five CodeRabbit rounds were
      answered and the sixth reported zero findings; the hosted review's change
      request was answered in `fefd1fb63`. All six gates pass on that head:
      `check-fmt`, `lint` (four Whitaker passes, Python lint at 10.00/10, and
      the Actions lint), `doc-coverage` at 98.45%, `test` (6920 nextest cases
      and every doctest), `test-workflow-contracts`, and `markdownlint`.
- [x] (2026-12-01) Rebase and re-gate. The branch was replayed onto the current
      `#1166` head (`6e17ebae2`); the only conflict was additive in
      `docs/contents.md`, where the base adds the ADR-0087 index entry and this
      branch adds ADR-0088. All six gates pass on the rebased head `8c1333bab`:
      `check-fmt`, `lint` (rustdoc, Clippy, Whitaker, Python lint at 10.00/10,
      Actions lint), `doc-coverage` at 98.47%, `test` (7070 nextest cases and
      every doctest), `test-workflow-contracts`, and `markdownlint`. The hosted
      suite is also green on that head, including `build-test`, the Windows
      build and lint jobs, `kani-smoke`, and the whole release family.
- [x] (2026-12-06) Third rebase. The prerequisite head moved twice more, the
      second time rewriting its history; the branch was replayed onto
      `eb22825f3`. Four conflicts were additive or superseded-base text, and
      each resolution keeps the base's newer translation-aware wording.
      All six gates pass on the replayed head `981830959`: `check-fmt`, `test`
      (7553 nextest cases and every doctest), `typecheck`, `lint`,
      `doc-coverage` at 98.46%, and `markdownlint`. The semantic audit shows no
      diverged target-only path and no deletion beyond this branch's own.
- [ ] Delivery. The pull request is stacked on `#1166`, which is open with a
      change request of its own and is being revised by another session. Landing
      this branch first would carry the `.netsuke/phony` lowering into a feature
      diff rather than to trunk, and rebasing or merging that prerequisite is
      not this branch's decision. The replayed head is unpublished by
      instruction: the remote branch no longer shares this history, so
      publishing needs a force-with-lease, and the current instruction withholds
      it. Recovery refs under `refs/recovery/1179-r3-*` hold the pre-rebase
      head, its boundary, and the target.

## Surprises & discoveries

- Ninja evaluates edge-level bindings eagerly against the file scope. The
  consequence is larger than it first looks: an edge-level `command` cannot
  reference `$out`, `$in`, `$rspfile`, or a variable declared on the same edge.
  Every design that reads the hidden path through a Ninja variable inside the
  override is therefore wrong, and the design must bake the path into the shell
  payload. This confirms the plan's choice and rules out the cheaper
  `$netsuke_out` variant for PowerShell as well as POSIX.
- `ninja -t commands` is the fastest oracle for edge-binding evaluation,
  because it prints the expanded command without running anything.
- A rule-level `depfile` remains visible on an edge that carries an edge-level
  `command`, which is what makes the whole feature possible at all.
- Ninja deletes a depfile once a `deps = gcc` statement records it. The
  generator now translates an unbound `depfile` into `deps = gcc`, so every
  hidden-edge depfile is recorded and then deleted; the evidence is the
  dependency log (`ninja -t deps`) plus the copy the recipe leaves, not the
  depfile itself. An explicit `deps = msvc` is preserved and reads
  `/showIncludes` output instead, so the recording claim covers the translated
  route and explicit `deps = gcc` only.
- A staged serial bundle lowers every `phony` dependency to its own hidden
  statement, so a test that looks for "the" hidden output must identify it by
  the rule name. Searching for the prefix alone finds the first dependency.
- The new `Action` field reaches three doctest initializers, not just the two
  the module-level examples suggested: a function-level `no_run` example in
  `src/ninja_gen/dyndep/mod.rs` also constructs one, and only the doctest pass
  compiles it. `cargo check --all-targets` does not.
- The generator's extra parameters pushed several rendering entry points past
  Clippy's four-argument cap and pushed `recipe_shell/mod.rs` past Whitaker's
  400-line module cap. Both are worth checking before a gate batch:
  `make lint-clippy` for the first, and `wc -l` on every touched module for the
  second.
- Regenerating the mutation patches with `git diff` while the refactor was still
  uncommitted captured the refactor as well as the mutation, and the
  `git checkout --` that followed discarded the uncommitted refactor. The
  patches were regenerated from the committed baseline; the mishap is recorded
  in the repository's agent memory rather than fixed retroactively here.

## Decision log

- Boolean `Action::names_hidden_output`, default `false`, serialized only when
  true. Alternatives: a two-variant enum (more ceremony for one live variant)
  and a recipe marker (collision-prone, and needs the path before it exists).
  The maintainer chose the Boolean at the approval gate.
- `NETSUKE_PHONY_OUT` as the reserved variable. Alternatives:
  `NETSUKE_HIDDEN_OUT` and `NETSUKE_OUT_PATH`. The maintainer chose the first
  at the approval gate.
- The value is delivered through an edge-level `command` override whose content
  is shell text plus a generated prelude, not through a Ninja variable inside
  the command. Reason: Ninja expands edge bindings eagerly in file scope, and
  the encoded PowerShell payload cannot carry a Ninja expansion at all.
- The prelude is prepended to the completed `ShellText`, before any transport
  encoding. This keeps one insertion point for scalar commands, command lists,
  scripts, isolated subshells, and the isolated PowerShell parent, and it means
  no failure-attribution index moves.
- Ineligible edges are refused by one graph preflight in both writers, and it
  precedes console validation there, so console scheduling cannot mask it. The
  writers differ around it: the string writer validates paths and reserved
  names after the preflight, while the bundle writer does so before, so a
  reserved path on a bundle edge reports `ReservedOutputPath` instead.
  Alternative: refuse per edge while rendering (partial output, two writers to
  keep in step). The rebase onto the current `#1166` head also placed the
  branch's new action-identifier check first in both writers; the developers'
  guide states the order each writer now uses.
- The new `NinjaGenError` variant uses a plain English `#[error(...)]` message
  rather than a Fluent key, matching the recent command-list variants. A Fluent
  key would require synchronized entries in every catalogue, which is a
  separate localization change.
- The response-file path for an override is the literal
  `<hidden>.netsuke-<action-id>.ps1`, baked into both the command and the
  `rspfile` binding, because `$out`/`$rspfile` cannot expand there.
- An opted-in action stays reachable only from programmatic IR. The manifest
  loader keeps `depfile: None`, so the users' guide documents the mechanism for
  embedders and does not add manifest syntax.

## Outcomes & retrospective

The feature works as designed. A programmatic caller sets
`Action::names_hidden_output`, and an eligible executable `phony` edge then
emits an edge-level `command` that exports the hidden path as
`NETSUKE_PHONY_OUT`; the recipe writes a Makefile-style depfile naming that
path and Ninja orders the discovered producer before it on the next invocation.
Both writers, both shells, and the serial bundle path are covered, and graphs
that do not opt in are byte-identical.

What the work cost, and why:

- Three of the six review rounds found defects in the *tests*, not the feature:
  an assertion satisfied by an ordinary rule's command, a rotation property
  that sampled instead of enumerating, and a host-default shell assumption that
  would have failed on Windows. Each was a case where the test passed for the
  wrong reason, which is the failure mode a review is worth paying for.
- One round found a real layering defect: the Ninja-specific variable name had
  been placed in the domain IR. Moving it to the backend was the correct fix
  and the hexagonal boundary made the answer obvious once asked.
- The generator had a real bug the review caught: an implicit-only `phony` edge
  would have emitted `build  | stamp: phony …`, which Ninja cannot parse. It is
  now refused by the preflight and pinned by a test.
- Two Ninja facts were discovered by measurement rather than assumed: edge-level
  bindings are evaluated eagerly in file scope, and Ninja deletes a depfile
  after reading it in `deps` mode. Both are recorded in the repository's agent
  memory and in the developers' guide.

The remaining work is delivery, not implementation: the prerequisite pull
request must land first.

## Revision note

Initial draft, 2026-11-30. Records the corrected second-invocation acceptance
criterion, the maintainer's answers to both approval gates, and the Ninja
edge-binding discovery that shaped the emission design.
