# Bound the graph projection's dependency-output cross product (issue #981)

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: COMPLETE

Implementation, documentation, and commit-gate verification are complete; the
pull-request delivery is tracked on PR #1283.

Branch: `issue-981-bound-graph-projection-s-dependency-output-cross-product`

Roadmap item: none. Roadmap item 3.15.6 remains open; this change does not add
pagination, graph selection, or truncation hints.

## Purpose / big picture

`netsuke graph` renders the in-process build graph as Graphviz DOT or as a
self-contained HTML page. Before this change the projection expanded every
dependency/output pair of every build edge into its own owned edge, and cloned
the output path and action metadata for each pair. A manifest can describe that
cross product compactly: a single target with 320 outputs and 640 dependency
entries expands to 204,800 edges while the manifest itself stays under two
thousand lines and inside every manifest-loader budget. The projection had no
aggregate limit, and the renderers buffered the complete artefact before
writing it, so the same manifest also produced an unbounded publication cost.

After this change a user running `netsuke graph` sees either the same DOT or
HTML bytes as before, or a localized refusal that names the exceeded ceiling. A
projection refusal reports the measured size of the graph. A publication
refusal reports a lower bound on the bytes the artefact required, because
rendering stops at the ceiling and the full size is never known; the two
measurements are distinct. A refused command exits non-zero, writes nothing to
stdout, and leaves an absent or pre-existing `--output` destination untouched.
The `--json` envelope is bounded separately.

The following terms are used throughout:

- A *projection* is the sorted, renderer-ready view of the build graph.
- An *edge candidate* is one dependency/output pair before deduplication.
- A *reference* is one output or dependency entry registered by a build edge,
  plus one per default target.
- The *model* is the checked byte estimate of the expanded projection. It
  counts path and metadata text plus a fixed structural allowance; it is not an
  allocator measurement or a resident-set measurement.

## Constraints

- The public Rust interfaces stay source compatible. `GraphView` keeps
  `GraphView::from_build_graph`, its `NodeView` fields keep `Option<String>`,
  and the `GraphRenderer` trait and `GraphArgs` are unchanged. The checked path
  is a crate-internal borrowed projection used by the command.
- The command limits are fixed and inclusive: 100,000 edge candidates, 200,000
  node and default-target references, and 32 MiB of modelled projection text.
  Rendered DOT and HTML are capped at 16 MiB, and the serialized JSON result is
  capped at 32 MiB. No configuration key is added.
- No dependency is added. The existing localization, `camino`, and
  `serde_json` facilities are reused.
- The renderers never read `BuildGraph` directly. Domain policy stays in
  `src/graph_view`; publication stays in `src/runner/graph`.
- Files stay under 400 lines, every module and item is documented, and errors
  are typed rather than opaque strings.
- The text model is an upper bound on expanded work, not an exact allocation
  oracle. Duplicate candidate work is charged even when the final edge set
  deduplicates it.
- `tests/features_unix/graph.feature` and the DOT and HTML golden snapshots
  must keep passing.
- The implementation follows Red-Green-Refactor: the reported trigger is
  demonstrated by a failing regression test before the guard is added.

## Tolerances (exception triggers)

- Files: stop and escalate if the change touches more than 70 non-ExecPlan
  files. This ExecPlan is excluded from every count. The survey found that the
  35 localization catalogues alone account for most of the expected count, with
  the remaining files split between source, tests, and documentation.
- Code: stop and escalate if production and test code changes exceed 2,000 net
  lines, measured with `git diff --numstat` against the branch base and
  excluding this ExecPlan and documentation-only paths.
- Configuration: stop and escalate if configuration changes exceed 50 net
  lines. Localization catalogues are counted as documentation for this plan.
- Documentation: stop and escalate if documentation changes exceed 1,000 net
  lines, excluding this ExecPlan.
- Interface: stop and escalate if a public API change beyond the preservation
  constraint is required.
- Dependencies: stop and escalate before adding any crate or configuration key.
- Architecture: stop and escalate if publication would need to move into
  `src/graph_view`, or if renderers would need direct `BuildGraph` access.
- Iterations: stop and escalate if the same gate failure survives three
  evidence-backed fix attempts.
- Ambiguity: stop and present options if a limit interpretation would change
  observable acceptance, for example counting unique nodes instead of
  references.

No comparable ExecPlan history exists for this issue; the budgets above are
estimated from the current `src/graph_view`, `src/runner/graph`, localization,
and documentation surfaces rather than from an earlier revision. The
localization requirement is fixed at 35 catalogues because every key must exist
in each shipped locale, so the file budget is dominated by that one constraint
rather than by source growth.

## Risks

- Risk: a limit is set too low and refuses a realistic manifest.
  Severity: high. Likelihood: low. Mitigation: the HTML design's 5 MB
  realistic-project benchmark sits below the 16 MiB artefact cap, and the
  boundaries are pinned by exact-limit and one-over tests.
- Risk: the borrowed projection diverges from the owned projection.
  Severity: high. Likelihood: medium. Mitigation: both feed the same
  `RenderGraph` renderer logic, and the manifest fidelity property still
  compares owned projections; DOT and HTML snapshots are unchanged.
- Risk: a renderer ignores a bounded-buffer refusal and publishes partial
  output. Severity: high. Likelihood: low. Mitigation: `handle_graph` renders
  fully before invoking the output routing sink, and tests cover absent and
  pre-existing destinations.
- Risk: the model under-counts a large description or long path because the
  destination node is not allocated separately. Severity: medium. Likelihood:
  low. Mitigation: the model charges the description once per edge and both
  endpoint path products, and the published artefact has its own independent 16
  MiB cap.
- Risk: localization drift across 35 catalogues.
  Severity: medium. Likelihood: medium. Mitigation: the build-time audit is
  exercised by `make test`, and every catalogue carries the same `$required` and
  `$limit` variables.

## Progress

- [x] (2026-12-07) Reproduced the reported trigger with a compact manifest and
  captured the failing regression before adding the guard.
- [x] (2026-12-07) Added the checked projection model and fixed ceilings in
  `src/graph_view/budget.rs`, with exact-limit, one-over, deduplication, and
  saturation tests.
- [x] (2026-12-08) Added the borrowed `CommandGraphView` and the shared
  `RenderGraph` surface; the graph command now projects borrowed paths and
  metadata while the owned public API remains unchanged.
- [x] (2026-12-08) Added bounded publication: `BoundedBuffer`, streaming
  HTML-escaped `<noscript>` DOT, a JSON writer, and refusal tests for stdout,
  JSON, and file destinations.
- [x] (2026-12-15) Added bounded graph telemetry in
  `src/runner/graph/telemetry.rs`: `netsuke_runner_graph_renders_total` (by
  outcome and format) and `netsuke_runner_graph_refusals_total` (by reason and
  surface), admitted in the production `ConfigMetricsRecorder` by
  `src/observability/recorder/graph.rs`; covered by graph-emission tests
  through that recorder, command-level `handle_graph` tests in
  `src/runner/graph/tests/telemetry_tests.rs` (success, projection refusal,
  artefact refusal), a JSON-refusal counter test, and a `NotUtf8` buffer test.
- [x] (2026-12-18) Merged `origin/main` at `31c5b199b` into the branch,
  resolving the migration-guide conflict alongside main's reorganized guide,
  and re-ran every local gate: `make check-fmt`, `make lint` (Clippy, all four
  Whitaker passes, Python, Actions), `make typecheck`, `make test` (8,563 tests
  plus doctests), `make doc-coverage` (98.55%), `make markdownlint`,
  `make nixie`, and `make test-documentation-contracts`. Clarified the
  telemetry wording in the guides and recorder module, asserted that a success
  records no refusal series under any labels, and covered the `NotUtf8` to
  `artefact_encoding` mapping.
- [x] (2026-12-19) Addressed the hosted review on `1a815a492`: `render_artefact`
  and `render_json_result` now return typed `RenderFailure` values with no
  telemetry side effects, while command-side helpers record refusals for the
  DOT, HTML, and JSON surfaces; added projection reason and label tests, an
  HTML success telemetry case, publication ceiling assertions, refusal
  diagnostic tests, and a render-purity test; clarified the lower-bound and
  metrics-snapshot documentation and limited the migration-guide
  refusal-counter claim; corrected Russian and Ukrainian byte-count agreement.
  `make check-fmt`, `make lint`, `make typecheck`, `make test` (8,575 tests
  plus doctests), `make doc-coverage` (98.55%),
  `make test-documentation-contracts`, `make markdownlint`, and `make nixie`
  pass.
- [x] (2026-12-19) Addressed the second hosted review on `becee7608`: split the
  graph runner so `src/runner/graph/mod.rs` owns dispatch, projection, and
  bounded rendering, `src/runner/graph/refusal.rs` owns refusal classification,
  diagnostics, and counters, and `src/runner/graph/output.rs` owns stdout,
  file, and JSON routing. `RenderFailure::into_command_error` is a pure
  conversion; `handle_graph` records DOT and HTML refusals in its explicit
  render-error arm next to the projection refusal, and `write_json_result`
  records the JSON envelope refusal. Publication tests now drive the real
  command through `run`, and the ExecPlan `make nixie` expectation matches the
  passing gate while the earlier failure stays recorded as history.
  `make check-fmt`, `make lint`, `make typecheck`, `make test` (8,574 tests
  plus doctests), `make doc-coverage` (98.55%),
  `make test-documentation-contracts`, `make markdownlint`, and `make nixie`
  pass.
- [x] (2026-12-19) Addressed the third hosted review on `82e5211a9`: pinned the
  production projection ceilings and `ProjectionLimits::default()` wiring in
  `src/graph_view/tests/ceilings.rs`, added a production-default reference
  overflow refusal through `CommandGraphView::try_from_build_graph`, and kept
  the publication byte-ceiling assertions beside them; those tests moved out of
  `src/graph_view/tests/budget.rs` to keep the module under the 400-line limit.
  `make check-fmt`, `make lint`, `make typecheck`, `make test` (8,576 tests
  plus doctests), `make doc-coverage` (98.55%),
  `make test-documentation-contracts`, `make markdownlint`, and `make nixie`
  pass.
- [x] (2026-12-13) Hosted assessment follow-up: publication refusals now name a
  lower bound on the required bytes, the owned and borrowed projections are
  shown byte-identical for escaped paths and every edge class, and the CLI
  regression asserts empty stdout. All 35 catalogues carry the new variable.
- [x] (2026-12-09) Added the reference ceiling and its localization key in all
  35 catalogues.
- [x] (2026-12-09) Updated the users' guide, developers' guide, design,
  migration guide, ADR-0004 amendment, and Polonius classification.
- [x] (2026-12-09) `make check-fmt`, `make markdownlint`, and
  `make test-workflow-contracts` pass on the refactored head.
- [x] (2026-12-12) `make typecheck` passes on the final sources: workspace, all
  targets, and all features.
- [x] (2026-12-12) `make lint` stages pass: rustdoc, Clippy, all four Whitaker
  passes, Python lint, and GitHub Actions lint.
- [x] (2026-12-12) `make doc-coverage` passes at 98.47% against the 80%
  threshold.
- [x] (2026-12-12) `make test` passes: 7,700 nextest tests and all doctests,
  including the public-API fixture.
- [x] (2026-12-12) `make test-workflow-contracts` (2,660 plus 70) and
  `make markdownlint` pass.

Delivery is tracked on PR #1283: push the refactor, refresh the hosted checks
and assessments, squash-merge, and verify post-merge continuous integration.

## Surprises & discoveries

- Observation: the host wiped the worktree `target/` directory between
  milestones, so later gates rebuilt from a cold cache while other agents held
  the shared compile-admission pool. Evidence: the build log showed only 142
  MiB of dependencies before a full recompile. Impact: gate timings are
  dominated by admission and cache state, not by this change; gates must be
  started early and allowed to queue.
- Observation: the JSON envelope embeds the rendered artefact, so a single
  32 MiB cap for both would not bound the doubled in-memory representation.
  Evidence: `write_json_result(Some(content))` serializes the artefact twice
  inside the document. Impact: the rendered artefact and the JSON envelope keep
  independent ceilings, and the peak is a small multiple of the larger cap.
- Observation: the `<noscript>` block restated the DOT source, which would have
  held a complete second copy of a near-limit artefact. Evidence: the previous
  HTML path rendered DOT into a `String` and escaped it. Impact:
  `EscapeTextWriter` streams the escaped DOT into the bounded sink, so no
  complete copy is held.
- Observation: `make nixie` fails on `docs/netsuke-design.md` diagram 7 with
  `Diagram parse error (flowchart-v2): unexpected identifier`. Evidence: the
  same failure reproduces against `git show HEAD:docs/netsuke-design.md` in a
  scratch directory, before this branch's documentation edits. Impact: the
  failure is pre-existing and unrelated to the graph limits; the local
  `merman-cli` version rejects the multi-line `accDescr:` form. The diagram
  needs a separate fix (or the local validator version reconciled) and is not
  counted as acceptance evidence for this plan. Historical note: the current
  head passes `make nixie`; this entry records the earlier local failure.

## Decision log

- D1. Decision: enforce fixed, inclusive limits rather than configurable ones
  or pagination. Rationale: the command is a diagnostic whose useful output
  sits far below the ceilings, the supported manifest domain stays inside them,
  and configuration would add a new failure surface without changing manifest
  acceptance. Pagination and graph selection remain roadmap item 3.15.6.
  Date/Author: 2026-12-05, coding plan on issue #981.
- D2. Decision: keep the public owned `GraphView` API and add a crate-internal
  borrowed `CommandGraphView` for the command. Rationale: the affected trust
  boundary is the manifest-driven command. Changing public constructor
  signatures and node field types would break library callers for no safety
  gain. Both projections implement the internal `RenderGraph` surface so
  renderer logic has one implementation. Date/Author: 2026-12-09, plan
  conformance review.
- D3. Decision: check limits in the order edges, references, bytes.
  Rationale: edges are the reported failure mechanism, references bound wide
  zero-output graphs, and bytes bound long-path and metadata amplification. The
  order makes the diagnostic deterministic when more than one ceiling binds.
  Date/Author: 2026-12-09.
- D4. Decision: charge action metadata once per contributing build edge, not
  per output. Rationale: the borrowed projection stores one IR string and
  references it, so per-output charging would refuse graphs whose actual
  metadata cost is linear in the edge count. The owned projection is a library
  API and is not subject to the command limits. Date/Author: 2026-12-09.
- D6. Decision: record the render counter only after publication succeeds, and
  use fixed label vocabularies. Rationale: the projection, artefact-budget, and
  encoding refusals return before publication, so a render counter on those
  paths would claim work that never happened; a refusal therefore records only
  the refusal counter. Labels are drawn from fixed vocabularies so no path,
  description, or size can reach a metric label or span field. Date/Author:
  2026-12-15.
- D5. Decision: keep the rendered artefact and JSON caps independent.
  Rationale: the JSON envelope embeds the artefact, and a shared cap would
  admit a document that cannot be serialized within its own ceiling.
  Date/Author: 2026-12-09.

## Outcomes & retrospective

The reported trigger is closed for the command path. A compact cross product
above 100,000 edge candidates is refused before allocation, wide graphs are
bounded by the reference ceiling, and oversized artefacts are refused before
publication. The owned public projection keeps its previous behaviour and is
documented as not applying the command limits.

What remains is delivery work tracked on PR #1283: pushing the refactor,
refreshing the hosted checks and assessments, squash-merging, and confirming
post-merge continuous integration. Lessons: compile-admission contention
dominates gate latency on this host, and the plan-conformance review caught an
interface direction that would have broken library callers; preserving the
public API while sharing renderer logic was both smaller and safer.

## Context and orientation

The graph command starts at `src/runner/graph/mod.rs::handle_graph`. It
resolves and loads the manifest, builds a `BuildGraph`, projects it, renders
it, and publishes it. The projection and its budget live in `src/graph_view`:

- `src/graph_view/mod.rs` owns the public `GraphView`, `NodeView`,
  `EdgeView`, `NodeKind`, and `EdgeClass`, and still provides
  `GraphView::from_build_graph`.
- `src/graph_view/command.rs` owns the borrowed `CommandGraphView`,
  `CommandNode`, and `CommandEdge`, plus the checked constructors.
- `src/graph_view/budget.rs` owns `ProjectionLimits`, `ProjectionSize`,
  `GraphViewError`, the five fixed ceilings, and the checked byte model.
- `src/graph_view/render/view.rs` owns the internal `RenderGraph` trait and the
  borrowed `RenderNode` and `RenderEdge` shapes both projections produce.
- `src/graph_view/render/limit.rs` owns `BoundedBuffer` and
  `ArtifactBudgetError`.
- `src/graph_view/render/dot.rs`, `render/html/mod.rs`, and the HTML submodules
  render through `RenderGraph`; `render/html/escape.rs` owns `EscapeTextWriter`.
- `src/runner/graph/mod.rs` owns dispatch, projection, and bounded rendering;
  `src/runner/graph/refusal.rs` owns refusal classification, diagnostics, and
  counters; `src/runner/graph/output.rs` owns stdout, file, and JSON routing;
  `src/runner/graph/tests/` owns the unit tests.
- `src/localization/keys.rs` and `locales/*/messages.ftl` own the diagnostics.
- `tests/runner_graph_tests.rs` owns the command-level regression.
- `tests/features_unix/graph.feature` owns the Ninja-free behavioural
  scenarios; `tests/manifest_load_options/fidelity_property/` compares the
  full-loader and test-loader paths through the owned projection.

Existing error channels are `GraphViewError` for projection refusals,
`ArtifactBudgetError` for publication refusals, and `GraphRenderError` for
renderer failures. The runner maps them to the localized diagnostic path with
bounded fields. The build uses the pinned `nightly-2026-11-10` toolchain,
`cargo-nextest` 0.9.133 from the CI pin, and Linux `mold`. Commit gates are
documented in `AGENTS.md`; `make check-fmt`, `make lint`, `make doc-coverage`,
`make test`, `make test-workflow-contracts`, and `make markdownlint` are the
relevant targets. The graph BDD scenarios run through the Unix behavioural
suite.

The inspected base revision for the reported mechanism is
`e52d3ef49429392eebeb484aa4d6622ca79782dd`; the branch implementation base is
the first commit on this branch. Use
`rg -n "CommandGraphView|ProjectionSize|BoundedBuffer" src` to relocate the
symbols if line numbers drift.

## Conformance basis

There is no Terms of Reference or technical-design revision dedicated to this
issue. The governing artefacts are:

- Issue #981, including the reported trigger and acceptance criteria.
- The CodeRabbit coding plan comment of 2026-12-05 on issue #981, which fixes
  the limits, the source-compatible interface choice, and the delivery
  verification.
- `AGENTS.md`, `docs/documentation-style-guide.md`, and
  `docs/adrs/adr-0004-render-the-graph-subcommand-in-process.md` as amended.

Trace links:

- Issue acceptance criterion "focused regression test before fixing" ->
  `EP-M1` ->
  `tests/runner_graph_tests.rs::graph_refuses_projection_above_the_edge_budget`.
- Coding plan "checked preflight and borrowed projection" -> `EP-M2` ->
  `src/graph_view/budget.rs` unit boundaries and
  `src/graph_view/tests/budget.rs`.
- Coding plan "byte ceilings before publishing" -> `EP-M3` ->
  `src/graph_view/render/limit.rs` tests and
  `src/runner/graph/tests.rs::render_artefact_refuses_an_undersized_ceiling`.
- Coding plan "documentation and gates" -> `EP-M4` -> the documentation
  update and the recorded gate results.
- Coding plan "preserve existing output" -> `EP-M4` -> the DOT and HTML
  snapshots and
  `tests/runner_graph_tests.rs::graph_is_deterministic_across_repeated_runs`.

## Verification plan

The obligations introduced by this change are:

- V1. The measured edge, reference, and byte counts never wrap; an
  unrepresentable value is recorded as `usize::MAX` and refused. Method:
  `ProjectionSize` uses checked addition and multiplication, with
  `src/graph_view/tests/budget.rs::unrepresentable_measurements_saturate_rather_than_wrap`.
- V2. A projection equal to a ceiling is admitted and one unit over is refused.
  Method: exact-boundary unit tests for each ceiling, plus a proptest over
  small cross products.
- V3. Candidate work is charged before deduplication.
  Method: `repeated_dependencies_are_charged_before_deduplication` asserts four
  candidates and two deduplicated edges.
- V4. A refused projection allocates no projection and publishes nothing.
  Method: the command-level regression asserts failure, an absent output file,
  and an empty stdout.
- V5. A refused artefact leaves an absent or pre-existing destination
  unchanged. Method: `refused_publication_leaves_the_destination_unchanged`
  covers both an absent and a pre-existing destination.
- V6. Bounded rendering preserves admitted bytes, including escaped HTML and
  JSON content. Method: exact-length, one-byte-short, and mid-escaped-content
  tests, plus `render_json_result_matches_the_unbounded_serializer`.
- V7. Both projections render identically for supported graphs and remain
  deterministic under insertion order. Method: the owned projection proptest
  and the unchanged DOT and HTML snapshots; the command path adds no new
  ordering rule.
- V8. Every catalogue defines the four graph diagnostics with identical
  variables. Method: the build-time catalogue audit and
  `make test-workflow-contracts`.

Non-vacuity: each boundary test asserts the exact reported `required` and
`limit` values, not merely that an error occurred; the one-over cases are
paired with an exact-limit witness; the deduplication test exhibits both a
four-candidate measurement and a two-edge projection. The command regression
uses a manifest that the loader accepts, so the failure is attributable to the
projection guard. The negative control is the exact-limit acceptance case,
which would fail if the guard rejected inclusive boundaries.

External assumptions: the pinned nightly toolchain enables Polonius by default;
`camino`, `serde_json`, and `fluent` behave as documented; the compile
admission pool merely queues builds and does not alter compiler output. The
repository's own logic is verified against the real `BuildGraph`, renderer, and
localization interfaces rather than mocks.

Commands and expected evidence:

```sh
make check-fmt
make lint
make doc-coverage
make test
make test-workflow-contracts
make markdownlint
make nixie
```

Every command exits `0`, including `make nixie` on the current tooling. An
earlier local `merman-cli` rejected a pre-existing design-doc diagram, recorded
under Surprises as history; the current validator accepts every diagram. The
focused graph suites can be run first:

```sh
cargo nextest run --lib --all-features -E 'test(graph_view) | test(runner::graph)'
```

Expected: all selected tests pass. The command-level regression is exercised by
`cargo nextest run --test runner_graph_tests --all-features`. The Unix
behavioural scenarios are exercised by the crate's behavioural test target and
must remain green.

## Milestones

- `EP-M1` (complete): the failing-first command regression and its accepted
  neighbour.
- `EP-M2` (complete): checked projection, borrowed command projection, shared
  renderer surface.
- `EP-M3` (complete): bounded publication and JSON envelope.
- `EP-M4` (complete): documentation, full gates, and pull request are complete;
  post-merge verification is the only remaining item.

## Revision note

2026-12-09: created the ExecPlan after the plan-conformance refactor restored
the public `GraphView` API and the coding-plan limits. Remaining work was gate
re-execution and pull-request delivery; no implementation milestone remained
unfinished.

2026-12-12: recorded the terminal gate results and marked the implementation
complete. Pull-request delivery remains tracked on PR #1283.
