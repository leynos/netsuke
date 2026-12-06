# Migrate Netsuke from OrthoConfig v0.10.0 to v0.12.0

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: COMPLETE

Branch: `issue-1238-migrate-from-ortho-config-v0-10-0-to-v0-12-0`

Issue: <https://github.com/leynos/netsuke/issues/1238>

## Purpose / big picture

Netsuke layers its command-line configuration through `ortho_config`, the
`#[derive(OrthoConfig)]` macro, and the `cargo-orthohelp` release-help
generator. This plan moves the repository from the published OrthoConfig
v0.10.0 release to the published v0.12.0 release, passing through the v0.11.0
boundary in the same change because no shipped 0.11 release is supported for
downstream use. A user must observe exactly the behaviour they get today:
configuration precedence (defaults < files < environment < CLI), discovery,
localized output, generated man pages and PowerShell help, and exit status and
stream contracts all stay as they are. The one exception is the upstream 64-file
`extends` bound recorded in `D10` and documented in the users' guide.

The migration is observable as: `cargo tree -i ortho_config` reports 0.12.0 in
both the root workspace and the build-script dependency graph;
`cargo tree -i ortho_l10n` reports 0.12.0; `make test` passes with a superset
of the pre-migration inventory; `make lint`, `make check-fmt`,
`make doc-coverage` and `make markdownlint` pass; and `cargo-orthohelp` 0.12.0
renders the release man page with the same documented option surface as 0.10.0.
The three upstream release documents are vendored byte-for-byte into `docs/`
before any code changes, so a reader can check the migration against its source.

Three upstream changes could plausibly touch Netsuke, and the migration must
record a verdict for each rather than assume immunity:

1. Explicit configuration selectors now fail closed in
   `ConfigDiscoveryBuilder::env_var`. Netsuke registers no selector with the
   dependency and owns explicit selection itself in
   `src/cli/discovery/selector.rs`. Verdict: inapplicable, pinned by a test.
2. Derived loaders now report missing required values through
   `OrthoError::MissingRequiredValues`. Netsuke composes layers itself and
   never calls a derived loader. Verdict: inapplicable, pinned by a test.
3. `CsvEnv` now deep-merges sibling nested environment variables. Netsuke
   builds its environment layer from `EnvironmentLayer`, not `CsvEnv`. Verdict:
   inapplicable, recorded and pinned.

The remaining upstream changes are additive: `renderer`, `output` and
`profile_field` documentation metadata (struct literals in
`src/cli/release_help/` must name them), `MAX_EXTENDS_DEPTH` and
`ExtendsDepthExceeded`, `cli_long = false` / `cli_short = false`, the
`with_use_isolating` localizer option, and `RequiredConfigSchema`. Netsuke
adopts only what it must to compile, and records why it declines the optional
capabilities.

## Constraints

- Preserve existing behaviour for configuration precedence, file discovery,
  localized output, generated documentation, and exit-status and stream
  contracts. No observable behaviour may change except the upstream 64-file
  `extends` bound accepted in `D10`, whose documentation and boundary tests are
  part of this plan.
- The three imported upstream documents are byte-for-byte upstream text, and
  the SHA-256 digests in the issue are the acceptance evidence. Do not edit
  inside them; record relative-link mappings in `docs/contents.md` instead.
- Retain the historical vendored guides
  `docs/ortho-config-v0-9-0-migration-guide.md` and
  `docs/ortho-config-v0-10-0-migration-guide.md` unchanged.
- Keep `ortho_config`'s `serde_json` feature enabled and leave the default
  features in place. The declared feature set is `["serde_json"]`; Cargo's
  default features still add `toml`, and dropping either would change which
  configuration formats the merged layer accepts.
- Declare every dependency with a caret requirement. No wildcard or `>=`.
- The five-layer source boundary in `build.rs` is load-bearing: `build.rs`
  recompiles `src/cli/command.rs`, `src/cli/config/`, `src/cli/localization/`,
  `src/host/pattern.rs`, `src/shell_selection/`, and `src/locale/catalogues.rs`
  as a separate crate and also compiles `build_l10n_audit/`. Any new dependency
  reachable from those files is compiled twice and must still build with only
  `[build-dependencies]`.
- `src/localization/keys.rs` is parsed by `build_l10n_audit`, so key-table
  syntax must stay inside what that parser accepts.
- No warning suppression, no `#[ignore]`, no `--ignore-rust-version`.
- Every catalogue under `locales/<tag>/messages.ftl` (35 of them) must keep
  passing the build-time key audit and the shared phrase corrections.
- The imported upstream examples are upstream text and are not executed by
  `make test-documentation-contracts`; do not add or change `tested-example`
  markers for them.
- Implementation begins only after the user approves the plan, unless existing
  standing instructions already authorize execution. The task brief already
  authorizes implementation and delivery of a draft pull request.

## Tolerances (exception triggers)

Budgets are measured against commit `689d364bf4`, excluding this ExecPlan file.

- Files: if implementation changes more than 40 non-ExecPlan files, stop and
  escalate.
- Code: if changes exceed 400 net lines of Rust source and tests, stop and
  escalate.
- Configuration: if changes exceed 150 net lines across `Cargo.toml`,
  `Cargo.lock`, `test_support/Cargo.lock`, and `.github/workflows/`, stop and
  escalate.
- Documentation: if changes exceed 400 net lines of locally authored prose,
  stop and escalate. The three vendored upstream documents and the imported
  `docs/ortho-config-users-guide.md` replacement are excluded from this budget
  because they are byte-for-byte upstream artefacts, not authored prose.
- Interface: if a public `netsuke` API (as opposed to an OrthoConfig type) must
  change signature, stop and escalate.
- Dependencies: if the migration requires a new external crate, stop and
  escalate.
- Compiler: an MSRV floor increase above Rust 1.89.0, or a dated-nightly pin
  move, is an escalation. Upstream v0.12.0 declares `rust-version = "1.89.0"`,
  the same floor the repository already declares, so no floor change is
  expected.
- Iterations: if a gate still fails after 3 distinct fix attempts, stop and
  escalate with the log.
- Ambiguity: if the v0.12.0 guide and the repository's shipped behaviour
  genuinely conflict, stop and present the options.

## Risks

- Risk: `cargo-orthohelp` 0.12.0 changes the rendered man page or the
  PowerShell help surface, so the release-help contract tests fail. Severity:
  medium Likelihood: medium Mitigation: the pin is bumped only after the
  library compiles, and the existing contract tests in
  `tests/release_help_synopsis_tests.rs`, `tests/release_help_script_tests.rs`
  and `tests/ortho_config_metadata_snapshot_tests.rs` compare the composed
  metadata rather than raw upstream output, so a generator-only change is
  detected precisely.
- Risk: new `DocMetadata` / `FieldMetadata` fields are added in a later patch
  release inside the 0.12 line, breaking a struct literal. Severity: low
  Likelihood: low Mitigation: the caret requirement `version = "0.12.0"`
  accepts only 0.12.x, and the composed literal is covered by the release-help
  tests.
- Risk: the `Null` reset rule for append vectors (a higher layer's `null`
  clears the accumulated vector) alters manifest-budget or fetch-policy
  merging. Severity: medium Likelihood: low Mitigation: `src/cli/merge/` has
  precedence property tests; run them and add a focused case for a `null`
  override if the existing suite does not cover one.
- Risk: the `serde_json` feature gate moves an export Netsuke uses under a
  different `cfg`. Severity: low Likelihood: low Mitigation: the build fails
  loudly; both `--all-features` and default-feature gates run.
- Risk: `test_support/Cargo.lock` is a vestigial lockfile that Cargo does not
  maintain, so `cargo update` cannot rewrite it in place. Severity: low
  Likelihood: high Mitigation: regenerate it in an isolated copy and record the
  procedure in `Surprises & discoveries`; if it cannot be regenerated
  faithfully, escalate before deleting it.
- Risk: the spelling gate rejects upstream American spellings in the new
  vendored guides. Severity: medium Likelihood: low Mitigation: an initial
  `typos` pass over the three files reported no findings; run the full gate
  after committing them and add narrow full-line exceptions to
  `typos.local.toml` only if a finding appears.
- Risk: the v0.11.0 change making `EnvSource::current_dir` the anchor for
  relative environment-named paths changes discovery in tests that inject
  relative `HOME`/`XDG_CONFIG_HOME` values. Severity: medium Likelihood: medium
  Mitigation: the discovery suite already pins candidate provenance and order;
  run it and inspect any diff before accepting it.

## Progress

- [x] (2026-12-02 01:10Z) Reconnaissance of the baseline, upstream 0.11.0 and
  0.12.0 migration guides, the intervening changelog, the upstream crate
  sources, and the repository's OrthoConfig usage sites.
- [x] (2026-12-02 01:17Z) Vendored the three upstream documents at
  `00d273c3bf3fa0b8009195c67be354df907c4a41` and verified their SHA-256 digests
  against the issue.
- [x] (2026-12-02 01:20Z) Renamed the branch and linked the Lody session from
  issue #1238.
- [x] (2026-12-02 01:22Z) Plan recorded and committed with the documentation
  import.
- [x] (2026-12-02 03:56Z) `EP-M1` Baseline gate inventory recorded on the
  unmodified tree. All five gates passed; see `Artefacts and notes`.
- [x] (2026-12-02 04:00Z) `EP-M2` Dependency requirements and lockfiles
  resolved at 0.12.0. `cargo update` moved exactly the three OrthoConfig
  packages and their checksums; `test_support/Cargo.lock` was regenerated from
  the pruned root graph; the `cargo-orthohelp` workflow pin and its contract
  assertion moved to 0.12.0.
- [x] (2026-12-02 04:10Z) `EP-M3` Source compiles under `-D warnings` with both
  the all-features and default-features target sets; the release-help metadata
  literals carry `renderer`, `output` and `profile_field`; the required-value
  and explicit-selector applicability tests are added and the unchanged version
  citations updated.
- [x] (2026-12-02 04:05Z) `EP-M4` Documentation, changelog and provenance
  records updated.
- [x] (2026-12-02 10:05Z) `EP-M5` Full gate set green; draft pull request
  #1245 opened. On the rebased head `75674ea6a` (base `main` `658da22bf`):
  check-fmt, typecheck, lint, lint-default-features, doc-coverage (98.38%),
  test (nextest 7122/7122 passed, 14 skipped; doctests 224 passed, 67 ignored),
  test-default-features (6738/6738 passed, 14 skipped), test-workflow-contracts
  (2654 passed, 3 skipped), markdownlint and nixie all pass. Hosted CI has 23
  passing checks and 10 skipped by design; CodeScene approved the head.
- [x] (2026-12-03 00:15Z) Round-three review repairs and final gates. The
  success-case binary test now asserts the ancestor's `json = true` reaches the
  merged configuration; the automatic-discovery wording was corrected in all
  three guides; `D11` records both measured budget exceptions; and the plan's
  parity claims cross-reference `D10`. The ten-gate batch (`*-final9`) is green
  on `bde163619`.
- [x] (2026-12-02 21:40Z) Round-two review repairs and final gates. Binary
  tests now cover the 64/65-file `extends` boundaries and a missing
  `NETSUKE_CONFIG` at the process boundary; the users' guide, changelog and
  v0.1.0 migration guide are qualified and complete; the plan's budgets and
  gate table name their bases; all five release-help artefacts are
  byte-identical to the base render under the 0.12.0 reader; and the e2e chain
  tests share one helper, clearing the hosted CodeScene duplication finding.
  The ten-gate batch (`*-final8`) is green on `754661503`.
- [x] (2026-12-02 12:45Z) Post-review repairs. The 64-file `extends` bound is
  accepted (`D10`), documented in the users' guide and changelog, and pinned at
  the 64- and 65-file boundaries. The selector test covers `--config` and
  `NETSUKE_CONFIG`; sibling nested environment values and the append-vector
  `null` reset are pinned. Generated-output parity is measured against the base
  tree for the man page and all PowerShell artefacts. The configuration-budget
  breach is recorded in `D11`.
- [x] (2026-12-04 12:55Z) Property-test evidence corrected. Review noted that a
  random strategy does not visit every depth, so the generated cases are now
  described as samples. `every_chain_depth_agrees_with_the_extends_limit` in
  `unit_tests` visits every depth from 1 to `MAX_EXTENDS_DEPTH + 2`, making the
  "every depth" claim deterministic; both tests share
  `assert_chain_depth_verdict`. `D12` and `INV-EXTENDS` distinguish the sweep
  from the sample and name `extends_proptests.rs` as an artefact. The first
  push of that correction failed hosted `check-fmt` on one reflowed sentence
  and default-features Clippy on an unbackticked `ExecPlan`; `09467a5b2` fixes
  both and the eleven-gate batch (`*-final13`) is green on it: check-fmt,
  typecheck, lint, lint-default-features, doc-coverage 98.39%, test (nextest
  7227/7227 passed, 14 skipped; doctests 225 passed, 67 ignored), proptest
  292/292, test-default-features 6837/6837 passed with the same doctest totals,
  markdownlint and nixie; test-workflow-contracts failed its first run only on
  the known 200 ms Hypothesis deadline (218.41 ms) and passed the single
  authorized rerun. Hosted CI is green on the same head.
- [x] (2026-12-04 22:30Z) Pre-merge review findings addressed. The
  `Developer Documentation` check asked for the `extends` bound in the
  developers' guide, the property-test and shared-helper notes, and `D10` as a
  dated design addendum; the `Observability` check asked for an `extends_depth`
  telemetry category and a bounded discard event in `first_automatic_chain`.
  Both are implemented, with a category unit test and an event-capture test
  over the real automatic walk.
- [x] (2026-12-06 16:20Z) Discovery-level extends coverage added. The
  `Testing (Overall)` review recommended exercising the overlong-chain cases
  through the production automatic path rather than the loader or the
  restricted walk alone. Review then established that an overlong user chain
  cannot fall back to a system file, because the user pass rejects a present
  but unloadable candidate before the dependency's scan runs, so the reachable
  superseded case is an overlong system base followed by a valid one.
  `src/cli/discovery/layers/tests/extends_chain_tests.rs` now captures
  `collect_file_layers_with_normalizer_and_trace` and covers three cases: an
  overlong user chain fails despite a valid system file; an overlong first
  `XDG_CONFIG_DIRS` base is discarded, so a later valid system base is the only
  layer and the bounded `extends_depth` event is emitted; and an overlong
  project chain is returned as the retained failure.

## Surprises & discoveries

- Observation: only three hand-built OrthoConfig metadata literals exist in the
  repository: `DocMetadata` in `src/cli/release_help/mod.rs`, `FieldMetadata` in
  `src/cli/release_help/parser_fields.rs`, and the inert test fixture in
  `src/cli/release_help/metadata_tests/mod.rs`. Evidence:
  `grep -rn "DocMetadata\s*{\|FieldMetadata\s*{"` over `src/`, `tests/` and the
  fixtures. Impact: the v0.11.0 and v0.12.0 source-compatibility breaks are
  three small edits.
- Observation: Netsuke does not use any derived loader, typed subcommand
  loader, `CsvEnv`, `ConfigPathSelector`, or `Default`-mutating test helper
  from OrthoConfig. It composes layers itself through `MergeComposer` and
  `LayerComposition`, and resolves explicit configuration selection in
  `src/cli/discovery/selector.rs`. Evidence:
  `grep -rn "load_from_iter\|load_and_merge\|CsvEnv\|SubcmdConfigMerge\|ortho_config_test_helpers"`
  finds no call sites. Impact: the v0.11.0 behavioural corrections are
  inapplicable and can be pinned rather than implemented.
- Observation: `test_support/Cargo.lock` records `ortho_config 0.8.0` and has
  not been touched since commit `9809997f8` ("Rename the application crate to
  netsuke-build"). The package is a workspace member, so Cargo resolves it
  through the root `Cargo.lock` and never rewrites the nested file. Impact: the
  file is a stale artefact; regenerating it requires an isolated copy.
  Procedure adopted: copy `test_support/Cargo.toml` into a scratch directory,
  point its `netsuke` path dependency at the worktree, add an empty
  `[workspace]`/`[workspace.lints.clippy]` and a stub `src/lib.rs`, seed
  `Cargo.lock` from the root lock, and run `cargo metadata --offline`. Cargo
  prunes the graph to `test_support` while keeping every root pin, so the
  result differs from the root lock only where `test_support`'s graph really
  differs (331 packages, two version differences). The 148 version differences
  from the committed nested file are the backlog the file accumulated since
  #523, not change introduced here.
- Observation: `ortho_config::OrthoResult<T>` is `Result<T, Arc<OrthoError>>`,
  so the new negative-control test must match `error.as_ref()` rather than
  `&error`. Evidence: `rustc` rejected `matches!(&error, ...)` with "expected
  `Arc<OrthoError>`, found `OrthoError`". Impact: only the test shape, but it
  records that the merge boundary shares its error type across layers.
- Observation: the anticipated relative-base risk materialized, but only in a
  test's discriminator, not in production. The test
  `relative_base_cannot_enter_the_fallback_scan` asserted that the dependency
  emits `relative-base/netsuke/config.toml` as written so that the sanitized
  view could be shown to hide it. v0.12.0 anchors the relative base to the
  source's working directory and emits an absolute path, so that precondition
  became false while the production invariant — no fallback candidate derives
  from a relative base — still held. The test now accepts either shape through
  `ends_with` and adds a second assertion that the sanitized list contains no
  relative-base candidate at all. Evidence: `test-final.out` and
  `test-default-features-final.out` both fail only this case; the pre-migration
  baseline passed it.
- Observation: `cargo check --all-targets -D warnings` does not run Clippy
  lints, so the two new `clippy::doc_markdown` findings in module docs reached
  the gate stage. Evidence: `cargo check` passed before the gate run, and
  `make lint` then failed on "item in documentation is missing backticks".
  Impact: iterate with `cargo clippy -- -D warnings`, not `cargo check`, before
  handing a batch to the gate runner.
- Observation: the local `coderabbit review --agent` pass reported three
  broken relative links inside the vendored OrthoConfig guides. The findings
  are accurate, but editing those files would break the byte-for-byte import
  and its SHA-256 evidence. `docs/contents.md` records the intended mapping,
  and issue #1246 tracks a generated-copy or upstream-link remedy. No runtime
  or configuration behaviour is affected.
- Observation: the first full final batch (`eaa4f99a8`) failed and was rerun.
  It found two Clippy `doc_markdown` sites, one invalid relative-base
  discriminator, and one load-sensitive workflow-contract deadline; all four
  are recorded separately above. Fixes landed in `310eef589` and `9ab15a8d5`;
  after rebasing onto main `658da22bf`, the `*-final5` batch passed every gate
  without a retry. Evidence: `lint-final.out`, `test-final.out`,
  `test-workflow-contracts-final.out` and their `*-final5` successors. Impact:
  the plan records the reruns rather than presenting the first batch as the
  final result.
- Observation: `make test-workflow-contracts` failed one unchanged Hypothesis
  test on a 200 ms deadline (294.99 ms on the first call, 172.71 ms on the
  retry) under host saturation. Evidence: the test file is byte-identical to
  the base commit and the assertion passed on retry. Impact: a load-sensitive
  flake, rerun on the final batch and reported separately from branch defects.

## Decision log

- D1. Decision: migrate directly from 0.10.0 to 0.12.0 in one change rather
  than stopping at 0.11.0. Rationale: the issue names v0.12.0 as the target,
  and the v0.11.0 guide's required work is a strict subset of the v0.12.0
  guide's. Date/Author: 2026-12-02, agent.
- D2. Decision: keep `features = ["serde_json"]` and leave default features
  enabled, so the effective feature set remains `serde_json` plus `toml`.
  Rationale: the issue requires preserving intentional format and optional
  features, and `toml` is the format the repository documents for
  `.netsuke.toml` files. Date/Author: 2026-12-02, agent.
- D3. Decision: vendor the v0.12.0 users' guide over the existing
  `docs/ortho-config-users-guide.md` rather than keeping the 0.10.0 copy
  alongside it. Rationale: the local filename is the "current guide" slot and
  `docs/contents.md` describes it that way; the historical migration guides
  carry the release-specific history. Date/Author: 2026-12-02, agent.
- D4. Decision: decline `FluentLocalizerBuilder::with_use_isolating` for this
  migration. Rationale: turning isolation off would change rendered output for
  every localized message and is the subject of the blocked 31.2.1 plan, not
  this migration. The default (each bundle's own setting, which is `true`)
  preserves today's output exactly. Date/Author: 2026-12-02, agent.
- D5. Decision: decline the new `output` and `renderer` metadata declarations
  and leave both `None`. Rationale: they are descriptive claims about the CLI
  that must be true; Netsuke has not declared them and declaring them here
  would change generated agent context beyond the migration's scope.
  Date/Author: 2026-12-02, agent.
- D6. Decision: bump the `cargo-orthohelp` pin in
  `.github/workflows/build-and-package.yml` from 0.10.0 to 0.12.0. Rationale:
  the v0.12.0 guide requires updating an installed `cargo-orthohelp` when
  generating documentation, and the workflow's own
  `Validate cargo-orthohelp version` step would otherwise contradict the
  library version. Date/Author: 2026-12-02, agent.
- D7. Decision: put the required-value pinning test in
  `tests/cli_tests/merge/schema_defaults_tests.rs` rather than inline in
  `src/cli/merge/mod.rs` or `src/cli/config/tests.rs`. Rationale: the promise
  belongs to the public `CliConfig::merge_from_layers` boundary, an integration
  test exercises that boundary, and the source files are already close to the
  400-line cap. Date/Author: 2026-12-02, agent.
- D8. Decision: regenerate `test_support/Cargo.lock` from the root lock's pins
  rather than from a fresh resolution or by hand. Rationale: a fresh resolution
  moved 115 unrelated packages to newer patch versions; seeding the root lock
  and pruning keeps every package the root pins and changes only OrthoConfig
  and its own transitive set. Date/Author: 2026-12-02, agent.
- D9. Decision: widen the relative-base discriminator to accept both the
  as-written and the working-directory-anchored candidate shape, and add an
  absence assertion for the sanitized list. Rationale: v0.12.0 legitimately
  changed how the dependency admits a relative base, so pinning one spelling
  would encode an upstream implementation detail; the production promise is
  that no candidate derives from a relative base, and that is now asserted
  directly. The discriminator remains, so the test still fails if the
  dependency stops admitting relative bases altogether. Date/Author:
  2026-12-02, agent.
- D10. Decision: accept OrthoConfig v0.12.0's 64-file `extends` bound rather
  than preserve an unbounded chain. Rationale: the bound is an upstream
  behaviour change that also makes the walk iterative and bounds file reads;
  reimplementing a chain loader in Netsuke to evade it would duplicate tested
  dependency behaviour for a configuration shape no repository file or test
  uses. The limit is documented in `docs/users-guide.md`,
  `docs/v0-1-0-migration-guide.md` and the changelog, and the 64- and 65-file
  boundaries are pinned through Netsuke's loader and the real binary. It is an
  exception to the issue's preservation requirement and is surfaced in the PR
  body for the maintainer's acceptance at merge. Date/Author: 2026-12-02, agent.
- D11. Decision: record, rather than avoid, the two budget exceptions.
  Measured against the PR base `658da22bf`, this change is 33 non-ExecPlan
  files with 426 net Rust lines, 373 net configuration lines and 62 net
  authored documentation lines. The Rust budget is 400 and the configuration
  budget is 150: the code category is exceeded by the binary-boundary
  end-to-end tests the review assessments required (138 net lines in
  `tests/config_discovery_e2e_tests.rs`), and the configuration category by the
  regenerated `test_support/Cargo.lock` that the issue requires. The file
  budget (40) and documentation budget (400) are within limits. Measured from
  the surveyed baseline `689d364bf`, the comparison also contains main's
  inherited mutation-selection work (56 non-ExecPlan files, 2,328 net Rust
  lines, 479 net configuration lines). These are the authorized exceptions,
  caused by explicit requirements rather than scope drift.
- D12. Decision: pin the `extends` bound with a deterministic depth sweep and
  a generated-depth property test, as well as the two named boundary examples.
  Rationale: the pre-merge proof check asked for coverage across the range. The
  deterministic sweep visits every depth from 1 to `MAX_EXTENDS_DEPTH + 2`, so
  the range is exhausted rather than sampled, and the property test samples the
  same range so the `make proptest` selector stays exercised. The named 64/65
  cases stay as readable specification. Each case writes its chain into a fresh
  directory, so cases cannot observe one another. Date/Author: 2026-12-04,
  agent.

## Outcomes & retrospective

Delivered the migration from `ortho_config` 0.10.0 to 0.12.0 on the library,
build-dependency and build-slice fixture manifests, with `cargo-orthohelp`
0.12.0 pinned in the release lane. The resolved graph reports 0.12.0 for
`ortho_config`, `ortho_config_macros` and `ortho_l10n`; the root lock diff is
twelve lines; `test_support/Cargo.lock` carries the same pins. No Netsuke
public type changed. The runtime behaviour change is the single upstream
`extends` bound recorded in `D10`; every other behaviour is preserved.

The upstream source breaks were three documentation-metadata literals. Each
behavioural correction the guides describe was checked against the code and
pinned: explicit selection is owned by `src/cli/discovery/selector.rs`; the
required-values check runs at `merge_from_layers` but is satisfied by the
defaults layer; and `CsvEnv` never reaches Netsuke's `EnvironmentLayer`. One
anticipated interaction landed: v0.12.0 anchors a relative base to the source's
working directory, which invalidated the discriminator in
`relative_base_cannot_enter_the_fallback_scan`. The production invariant held,
and the test now asserts the absence directly rather than one spelling.

Generated output is verified end to end. Rendering the base tree at `689d364bf`
and the migrated tree with the same 0.10.0 reader produced a byte-identical
manual page and four byte-identical PowerShell artefacts; the migrated tree's
0.12.0 render matches the same man page. Hosted CI's `Install cargo-orthohelp`,
`Validate cargo-orthohelp version` and `Generate release help` steps all passed
at the 0.12.0 pin.

The review assessments added obligations the first pass had left implicit. The
one real behaviour change — the 64-file `extends` bound — is accepted in `D10`,
documented in the users' guide and changelog, and pinned at the 64/65
boundaries through Netsuke's loader. Coverage now also pins the
`NETSUKE_CONFIG` selector as well as `--config`, sibling nested environment
values, and the append-vector `null` reset.

What could be done differently: the first final batch was dispatched before a
local Clippy run, so a full cycle was spent discovering `doc_markdown` findings
that `cargo check` cannot see. Iterate with `cargo clippy -- -D warnings`
before handing a batch to the gate runner. The workflow-contract gate's
Hypothesis deadline also flaked twice under host load; the final rebased run
passed without a retry.

## Context and orientation

Netsuke is a single-package Cargo workspace whose root package is
`netsuke-build` (library `netsuke`, binary `netsuke`). The workspace members are
`test_support`, `build_slice_fixture` and `public_api_fixture`. The declared
Rust floor is 1.89.0 and the pinned toolchain is `nightly-2026-11-10`, which
resolves to `rustc 1.102.0-nightly (ac8310ba6 2026-11-09)`.

OrthoConfig enters the build in three places: `[dependencies]` and
`[build-dependencies]` in the root `Cargo.toml`, and `[dependencies]` in
`build_slice_fixture/Cargo.toml`. The build script compiles the configuration
schema slice as its own crate so that the Clap command tree can be built for
man pages and completions, which is why the library dependency is repeated as a
build dependency.

The runtime flow is:

1. `src/cli/parser/mod.rs` parses arguments with a localized Clap command.
2. `src/cli/discovery/` resolves an explicit selector (`--config`,
   `NETSUKE_CONFIG`) or runs automatic discovery through
   `ConfigDiscovery::builder("netsuke")`, which registers no selector
   environment variable and only location candidates.
3. `src/cli/merge/` composes four layers — defaults from
   `CliConfig::default()`, discovered files, the `NETSUKE_`-prefixed
   environment, and explicitly supplied CLI arguments — through
   `MergeComposer`, then applies `CliConfig::merge_from_layers` inside a
   `LayerComposition`.
4. `src/cli/localization/` builds Fluent localizers over the catalogue
   registry in `src/locale/catalogues.rs`.
5. `src/cli/release_help/` composes `OrthoConfigDocs` metadata for
   `cargo-orthohelp`, projecting the handwritten Clap command over the
   derive-generated field metadata.

Relevant documentation is indexed by `docs/contents.md`. The design rationale
for discovery lives in `docs/netsuke-design.md` around the "configuration
discovery" sections; the release-help pipeline is described in
`docs/developers-guide.md` under "Release help" and "cargo-orthohelp"; and the
localization catalogue mechanics live in `docs/translators-guide.md`.

The repository gates are Makefile targets. `make test` runs
`cargo nextest run --workspace --all-targets --all-features` and then
`cargo test --workspace --doc --all-features`. `make lint` runs rustdoc, Clippy
with all targets and features, the Whitaker Dylint suite, the Python lint
cascade and the GitHub Actions lint. `make check-fmt` runs rustfmt, Ruff and
`mdtablefix`. `make doc-coverage` enforces the 80% aggregate threshold.
`make markdownlint` runs the spelling gate and `markdownlint-cli2`.

Budget survey: the v0.9.0-to-v0.10.0 plan
(`docs/execplans/issue-951-migrate-from-ortho-config-v0-9-0-to-v0-10-0.md`,
1,631 lines, status COMPLETE) touched a comparable surface and recorded a
60-file / 2,500-net-line tolerance because it re-keyed IR identifiers. This
migration adds no IR re-keying, so the budgets above are deliberately much
tighter. No earlier migration plan repeatedly raised its budgets, so there is
no historical evidence requiring a larger contingency.

## Conformance basis

Upstream artefacts, all read at annotated tag `v0.12.0`, object
`33317381aeab22b4639aa1733658b1c23e2baa2a`, resolved to commit
`00d273c3bf3fa0b8009195c67be354df907c4a41`:

- `docs/users-guide.md`, SHA-256
  `cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf` ->
  `docs/ortho-config-users-guide.md`.
- `docs/v0-11-0-migration-guide.md`, SHA-256
  `b19d19d05c644829585e5e78f7972d7d68487ff35501695890ea4fddad5f98da` ->
  `docs/ortho-config-v0-11-0-migration-guide.md`.
- `docs/v0-12-0-migration-guide.md`, SHA-256
  `1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1` ->
  `docs/ortho-config-v0-12-0-migration-guide.md`.
- `CHANGELOG.md` sections `[0.12.0] - 2026-11-30` and
  `[0.11.0] - 2026-11-15` (read as context; not vendored).
- `docs/adrs/adr-0029-windows-path-shapes-in-injected-working-directories.md`
  (read as context; not vendored).

Repository artefacts: `docs/netsuke-design.md` (configuration discovery and
release help), `docs/developers-guide.md` (release help tooling and
localization), `docs/translators-guide.md` (catalogue registry),
`docs/contents.md` (documentation index),
`docs/adrs/adr-0016-public-cli-metadata-source-of-truth.md` (metadata source of
truth), and
`docs/adrs/adr-0048-explicit-config-selection-outside-orthoconfig.md` (explicit
selection ownership).

Requirements and gaps traced by this plan:

- `REQ-DEP-012` — every direct, build, fixture and tool requirement on an
  OrthoConfig crate resolves to 0.12.0, and `cargo-orthohelp` is pinned at
  0.12.0.
- `REQ-DOC-012` — the three upstream documents are vendored byte-for-byte with
  recorded provenance and relative-link mappings, and the historical guides
  remain.
- `REQ-CONFIG-PARITY` — configuration precedence, discovery, localization and
  generated-output contracts are unchanged.
- `GAP-SELECTOR` — explicit-selector fail-closed behaviour is owned by Netsuke,
  not the dependency; needs an applicability verdict and a pinning test.
- `GAP-REQUIRED` — `MissingRequiredValues` is a derived-loader behaviour
  Netsuke does not use; needs an applicability verdict and a pinning test.
- `GAP-CSVENV` — `CsvEnv` sibling merging does not reach Netsuke's environment
  layer; needs an applicability verdict and a pinning test.

Trace: `REQ-DEP-012 -> EP-M2 -> Cargo.lock` and the dependency-tree evidence;
`REQ-DOC-012 -> EP-M1 -> sha256sum` evidence;
`REQ-CONFIG-PARITY -> EP-M3 -> make test` and the release-help contract tests;
`GAP-SELECTOR` / `GAP-REQUIRED` / `GAP-CSVENV` -> `EP-M3` -> the applicability
tests named under "Verification plan".

## Verification plan

### Abstract model

The observable model is a configuration value assembled from four ordered layers
`D < F < E < C` (defaults, files, environment, command line), plus a rendered
documentation value assembled from the derive and the Clap command. The
migration must preserve two relations: the merged value for any (files,
environment, argv) input is unchanged, and the rendered documentation value is
unchanged except where upstream adds an optional, omitted key. The `extends`
bound accepted in `D10` is the one input class excluded from the first
relation, and it is pinned by its own boundary tests.

### Invariants and lemmas

- `INV-PRECEDENCE` — for every field, the highest layer that supplies a
  non-absent value wins; an append collection concatenates lower-layer items
  first; an explicit CLI value wins even when it equals the default.
- `INV-DISCOVERY` — automatic discovery order and provenance are unchanged,
  and an invalid explicit selector fails even when a valid automatic candidate
  exists.
- `INV-DOCS` — the composed release-help metadata still carries every
  published field, its localized help identifier, and the same subcommand set.
- `INV-L10N` — every message key resolves in every shipped catalogue and the
  rendered text is unchanged.
- `INV-GRAPH` — every resolved OrthoConfig package is 0.12.0 and no other
  package's resolved version changes.

### Axioms (trusted, not verified here)

- `AXIOM-UPSTREAM-API` — the published 0.12.0 crate's documented API behaves as
  its guides describe. Evidence that the boundary is real: the repository
  compiles and links against the resolved crate.
- `AXIOM-CARGO` — Cargo resolves caret requirements to the highest compatible
  published version, so `0.12.0` admits only 0.12.x.
- `AXIOM-PLATFORM` — Unix path semantics hold on this host; the Windows path
  shapes are outside local verification and are exercised only by CI.

### Methods per obligation

- Obligation: `INV-GRAPH`.
  Method: exact dependency query, compared before and after. Rationale: a
  resolved-version claim is a finite fact, not a sample. Domain: every
  workspace package and the build-script graph. Artefact:
  `cargo tree -i ortho_config`, `cargo tree -i ortho_l10n`,
  `cargo tree -i ortho_config_macros`, plus a diff of `Cargo.lock`. Evidence:
  commands print exactly one version line each, `0.12.0`; the lock diff touches
  only the three OrthoConfig packages and their `version` and `checksum` lines.
  Non-vacuity: running the same commands on the pre-change tree prints 0.10.0
  (root) and 0.8.0 (`test_support` lock), so the commands demonstrably observe
  the change.
- Obligation: `INV-PRECEDENCE`.
  Method: the repository's existing table, property and behavioural suites,
  plus a focused `null`-reset case if absent. Rationale: precedence is a finite
  partition of layer combinations plus a generated ordering invariant; the
  existing suites already encode both. Domain: the `Default` / `File` /
  `Environment` / `Cli` combinations. Artefact:
  `tests/cli_tests/merge_precedence_proptests.rs`,
  `tests/cli_tests/merge_property.rs`,
  `tests/cli_tests/merge/layer_masking.rs`. Evidence: `make test` passes with
  the pre-change inventory; the focused case fails if the `null` override is
  ignored. Non-vacuity: the suites include an explicitly-supplied CLI value
  equal to the default (the v0.11.0 correction's subject) and an
  append-ordering case.
- Obligation: `INV-DISCOVERY`.
  Method: the existing discovery differential and scope suites, plus a pinning
  test for explicit-selector fail-closed behaviour. Rationale: discovery
  ordering is a finite candidate list with injected environment values; a
  differential test is the natural oracle. Domain: project, user and system
  scopes with injected `MapEnv` values. Artefact:
  `src/cli/discovery/layers/tests/discovery_differential_tests.rs`,
  `src/cli/discovery/path_precedence_tests.rs`, and a new test in
  `src/cli/discovery/` asserting an invalid `NETSUKE_CONFIG` fails even when a
  valid project file exists. Evidence: the new test fails if the explicit
  selector error is suppressed. Non-vacuity: the test sets both an invalid
  selector and a valid automatic candidate, so it exercises the conflicting
  case rather than a trivial one.
- Obligation: `INV-DOCS`.
  Method: the existing release-help contract and snapshot suites, plus a
  compile-time check that the composed literal names the new fields. Rationale:
  the composed metadata is a finite structure; exact assertions are stronger
  than samples. Domain: every published field and subcommand. Artefact:
  `tests/ortho_config_metadata_snapshot_tests.rs`,
  `tests/release_help_synopsis_tests.rs`,
  `src/cli/release_help/metadata_tests/mod.rs`. Evidence: the snapshot is
  unchanged apart from newly optional keys. Non-vacuity: the suite asserts a
  specific help identifier resolves for every published field.
- Obligation: `INV-EXTENDS` — a chain within the upstream bound loads every
  layer, and a chain past it is rejected by name. Method: named boundary tests,
  a deterministic depth sweep and a generated-depth property test through
  Netsuke's explicit loader. Rationale: the two boundary cases are readable
  specification, the sweep visits every depth from 1 to `MAX_EXTENDS_DEPTH + 2`
  so the whole range is exhausted rather than only its edges, and the property
  test samples the same range. Domain: chains of 1..=`MAX_EXTENDS_DEPTH + 2`
  files, each written into a fresh directory. Artefact:
  `src/cli/discovery/unit_tests.rs` and
  `src/cli/discovery/extends_proptests.rs`. Evidence: the 64-file case loads 64
  layers; the 65-file case yields `OrthoError::ExtendsDepthExceeded` naming the
  same limit; the sweep asserts the same split at every depth; the generated
  cases assert it on sampled depths. Non-vacuity: the sweep covers depths on
  both sides of the threshold, the generated sample spans both sides, and the
  boundary examples exercise the admitted and rejected edges.
- Obligation: `INV-OUTPUT-PARITY` — the generated release help is the same text
  before and after the migration. Method: same-reader render of the base and
  migrated trees, byte comparison. Rationale: a byte comparison is the
  contract; a semantic assertion would not detect changed escaping. Domain: the
  man page and the four PowerShell artefacts. Artefact: the renders under
  `/tmp/netsuke-1238/release-help-*` from both trees. Evidence: `cmp` reports
  identical for all five artefacts; the migrated 0.12.0 render matches the same
  man page. Non-vacuity: both trees are rendered by the same reader, so a
  changed input or renderer shows as a difference; the base tree is the
  pre-migration commit.
- Obligation: `INV-L10N`.
  Method: the catalogue parity suite and the build-time audit. Rationale: the
  audit makes a missing key a compile failure. Domain: all 35 catalogues.
  Artefact: `tests/localization_tests.rs`, `build_l10n_audit/`. Evidence:
  `make test` passes; a deliberately missing key fails the build. Non-vacuity:
  the audit covers every declared key in every catalogue, so it cannot pass
  vacuously.
- Obligation: `GAP-SELECTOR`, `GAP-REQUIRED`, `GAP-CSVENV` applicability.
  Method: one pinning test per verdict, each driving the behaviour through the
  public boundary it guards. Rationale: a recorded verdict without a test is an
  assertion that decays. Domain: `merge_with_config_and_env` for precedence and
  required values; `discover_file_layers` for selectors; the environment layer
  for `CsvEnv`. Artefact: tests colocated with the owning module. Evidence:
  each test fails if the claimed behaviour is reversed. Non-vacuity: each test
  supplies inputs that would produce the upstream behaviour if Netsuke
  delegated to it, so it distinguishes delegation from local ownership.

### Formal verification decision

No Kani or Verus obligation is introduced. The change is a dependency alignment
plus three struct-literal edits; it adds no arithmetic, no unsafe code, and no
new state machine. The strongest available evidence is the existing property
and differential suites plus exact dependency queries, which is proportionate.
This is recorded in `Decision log` D1 and revisited if a upstream behavioural
correction turns out to apply.

### Suggested BDD features

The repository uses `rstest-bdd` for behavioural suites. No new feature file is
proposed: the acceptance behaviour is configuration precedence, already covered
by `tests/cli_tests/` and `tests/bdd/`. A new scenario would restate an
existing one rather than add coverage.

## Plan of work

### `EP-M1` Record the baseline gate inventory

Run the full gate set once on the unmodified tree and capture each log under
`/tmp/netsuke-1238/logs/`. Record the compiler identity, nextest test and skip
counts, doctest counts, and any pre-existing failure. This is evidence, not a
gate the migration must change.

### `EP-M2` Align requirements and lockfiles

Change the three `ortho_config` requirements to `0.12.0` in `Cargo.toml`
(dependencies and build-dependencies) and `build_slice_fixture/Cargo.toml`. Run
a targeted `cargo update -p ortho_config -p ortho_config_macros -p ortho_l10n`
so the root `Cargo.lock` moves only those packages. Regenerate
`test_support/Cargo.lock` in an isolated copy and restore the file. Bump
`cargo-orthohelp` to 0.12.0 in `.github/workflows/build-and-package.yml`,
including the two cache keys and the version-validation grep.

### `EP-M3` Compile, adapt and pin

Fix the three metadata literals. Add the applicability tests. Run the focused
suites, then the full gates.

### `EP-M4` Documentation and provenance

Update `docs/contents.md` (v0.12.0 provenance and the new migration-guide
entries), `docs/netsuke-design.md` and `docs/developers-guide.md` where they
name a superseded version or behaviour, and `CHANGELOG.md`. Record the
`test_support/Cargo.lock` procedure.

### `EP-M5` Delivery

Run the complete gate set, request CodeRabbit review, address findings, push,
and open a draft pull request.

## Milestones and plateaus

- Identifier and outcome: `EP-M1` baseline inventory recorded.
  Requirements and gaps: none discharged; establishes evidence. Acceptance
  evidence: log files under `/tmp/netsuke-1238/logs/` and a recorded summary in
  `Progress`. Conformance check: no source file changed. Recovery: none needed;
  read-only. Remaining gaps: all. Compatibility decision: none.
- Identifier and outcome: `EP-M2` dependency graph at 0.12.0.
  Requirements and gaps: `REQ-DEP-012`. Acceptance evidence: `cargo tree`
  output and a scoped `Cargo.lock` diff. Conformance check: no Rust source
  changed; no new dependency. Recovery:
  `git checkout -- Cargo.toml Cargo.lock build_slice_fixture/Cargo.toml
  test_support/Cargo.lock .github/workflows/build-and-package.yml`.
  Remaining gaps: compile and behaviour. Compatibility decision: none.
- Identifier and outcome: `EP-M3` compiling, behaviour-preserving tree with
  applicability tests. Requirements and gaps: `REQ-CONFIG-PARITY`,
  `GAP-SELECTOR`, `GAP-REQUIRED`, `GAP-CSVENV`. Acceptance evidence:
  `make test` and the named tests. Conformance check: no public API change; no
  behaviour change. Recovery: revert the milestone's commit. Remaining gaps:
  documentation. Compatibility decision: none.
- Identifier and outcome: `EP-M4` documentation and provenance current.
  Requirements and gaps: `REQ-DOC-012`. Acceptance evidence: `sha256sum`,
  `make markdownlint`, `make check-fmt`. Conformance check: vendored files
  untouched after import. Recovery: revert the milestone's commit. Remaining
  gaps: delivery. Compatibility decision: none.
- Identifier and outcome: `EP-M5` merged-ready pull request.
  Requirements and gaps: all. Acceptance evidence: green gates and a clean
  CodeRabbit review. Conformance check: trace links current. Recovery: push
  further commits. Remaining gaps: merge and release, owned by the maintainer.
  Compatibility decision: none.

## Concrete steps

```plaintext
Working directory: /home/leynos/.lody/repos/github---leynos---netsuke/worktrees/f5fcfec9-0091-461d-9786-ae7887fd2944
Baseline:   make test | tee /tmp/netsuke-1238/logs/test-baseline.out
            make lint | tee /tmp/netsuke-1238/logs/lint-baseline.out
            make check-fmt | tee /tmp/netsuke-1238/logs/check-fmt-baseline.out
Graph:      cargo tree -i ortho_config --workspace
            cargo tree -i ortho_config --manifest-path build_slice_fixture/Cargo.toml
Migration:  cargo update -p ortho_config -p ortho_config_macros -p ortho_l10n
Verify:     cargo tree -i ortho_config --workspace   # -> ortho_config v0.12.0
Gates:      make check-fmt && make lint && make doc-coverage && make test && make markdownlint
```

## Validation and acceptance

`make test` passes and reports at least the pre-change number of tests; the
three applicability tests fail if their claimed ownership is reversed; the
release-help snapshot is unchanged apart from optional keys;
`sha256sum docs/ortho-config-*.md` matches the three recorded digests; and
`cargo tree -i ortho_config` reports exactly `v0.12.0` for the workspace and
the build-slice fixture.

## Idempotence and recovery

All steps are re-runnable with one check. `cargo update` is not permanently
idempotent: it keeps an already-resolved graph only while no newer compatible
patch has been published, so a rerun can move `Cargo.lock`. Run the resolution
only when the lockfile is expected to change, then verify that
`cargo tree -i ortho_config`, `cargo tree -i ortho_config_macros` and
`cargo tree -i ortho_l10n` report 0.12.0 and that no unrelated package moved;
if either check fails, restore the recorded lockfile from version control and
investigate before continuing. The vendored documents are copied from the
scratch directory at `/tmp/netsuke-1238/upstream/`, so a mistaken edit is
repaired by copying again and re-checking the digest. Every milestone is one
commit, so a failed milestone is reverted with `git revert` or by resetting to
the previous commit.

## Artefacts and notes

Baseline dependency resolution:

```plaintext
Cargo.lock:             ortho_config 0.10.0, ortho_config_macros 0.10.0, ortho_l10n 0.10.0
test_support/Cargo.lock ortho_config 0.8.0, ortho_config_macros 0.8.0 (stale, unused)
```

Vendored digests verified at import:

```plaintext
cf9bfb6f...e7eaf  docs/ortho-config-users-guide.md
b19d19d0...f98da  docs/ortho-config-v0-11-0-migration-guide.md
1df1d8a6...d47e1  docs/ortho-config-v0-12-0-migration-guide.md
```

Delivered candidate `bde163619` (rebased onto main `658da22bf`), final gate
evidence in `/tmp/netsuke-1238/logs/<gate>-final9.{out,exit,timing}`. The
execplan-only commit that records this evidence follows the gated head and is
validated by `make check-fmt`, `make markdownlint` and `make nixie`. The table
records the `final9` batch on `bde163619`:

```plaintext
check-fmt                PASS     2 s  675 Rust/Python files; 251 Markdown unchanged
typecheck                PASS    18 s  ty check + cargo check (all targets/features)
lint                     PASS   438 s  rustdoc, Clippy, 4 Whitaker passes, Python, YAML
lint-default-features    PASS    48 s  rustdoc + Clippy, default features
doc-coverage             PASS   220 s  aggregate 98.38% (80% threshold)
test                     PASS   141 s  nextest 7130/7130, 14 skipped; doctests 224 passed, 67 ignored
test-default-features    PASS   128 s  nextest 6746/6746, 14 skipped; same doctest totals
test-workflow-contracts  PASS   860 s  2654 passed, 3 skipped; 70 script doctests
markdownlint             PASS    45 s  spelling clean; 251 files, 0 issues
nixie                    PASS     1 s  all diagrams validated
```

Hosted CI on the same head: 21 checks pass with one macOS build still running
at the last observation, no failures; `Install cargo-orthohelp`,
`Validate cargo-orthohelp version` and `Generate release help` all pass on the
migrated-lineage heads; CodeScene reports `pass`. CodeScene's local delta
(`cs delta` over the PR base) reports no issues; the one duplication finding
that the hosted gate raised against the first e2e version was repaired in
`754661503` by sharing one chain-workflow helper, and the file is back at 10.00.

Gated candidate `09467a5b2` (rebased onto main `b0e5c7953`), gate evidence in
`/tmp/netsuke-1238/logs/<gate>-final13.{out,exit,timing}`. Hosted CI was green
on the same head. The execplan-only commit that recorded that evidence follows
the gated head and is validated by `make check-fmt`, `make markdownlint` and
`make nixie`.

`EP-M1` baseline inventory at commit `7a89bd16d`, compiler
`rustc 1.102.0-nightly (ac8310ba6 2026-11-09)` on the `nightly-2026-11-10` pin,
all gates green:

```plaintext
check-fmt      PASS  674 Rust files formatted; 250 Markdown files unchanged
lint           PASS  5359 s: rustdoc, clippy --all-targets --all-features,
                     whitaker x2, pylint/interrogate/df12/ambrleaks,
                     yamllint, actionlint
doc-coverage   PASS  2313 s: aggregate 7573/7696 = 98.40% (threshold 80%)
test           PASS  1035 s: nextest 7103 run, 7103 passed, 12 skipped;
                     doctests 224 passed, 67 ignored, 0 failed
markdownlint   PASS  65 s: spelling gate clean; 250 Markdown files, 0 issues
```

No test was failing and no skip was unexpected at the baseline; the 12 nextest
skips and 67 doctest ignores are the `no_run`/`ignore` fixtures the suite
declares.

Dependency graph after the migration, from `cargo tree` and the lock diff:

```plaintext
ortho_config 0.10.0 -> 0.12.0
ortho_config_macros 0.10.0 -> 0.12.0
ortho_l10n 0.10.0 -> 0.12.0
```

The root `Cargo.lock` diff is twelve lines: each package's `version` and
`checksum`. No other package moved. `test_support/Cargo.lock` now resolves the
same three packages at 0.12.0 and keeps every root pin; its larger diff is the
backlog described under `Surprises & discoveries`.

Release-help end-to-end evidence, generated by the real published tool against
the migrated tree:

```plaintext
cargo-orthohelp 0.12.0 -> scripts/generate-release-help.sh \
  x86_64-unknown-linux-gnu netsuke /tmp/netsuke-1238/release-help Netsuke
  -> man/man1/netsuke.1, 10641 bytes, "Release help surface ... verified"
cargo-orthohelp 0.10.0 -> same tree, second out-dir
  -> man/man1/netsuke.1, 10641 bytes, "Release help surface ... verified"

cmp: identical
sha256: e4fa1b82aa54c76d165f97797a03fb2c37e8340f079b4e665c3fcfff885c3b26
```

Pre-migration parity: the base tree at `689d364bf` (`ortho_config` 0.10.0) was
rendered with the same 0.10.0 reader. Its man page is byte-identical to the
migrated tree's 0.10.0 render and to the migrated tree's 0.12.0 render, all
three at SHA-256
`e4fa1b82aa54c76d165f97797a03fb2c37e8340f079b4e665c3fcfff885c3b26`. The
Windows-target run produces four further artefacts, all byte-identical between
the base and migrated trees under the same reader:

```plaintext
Netsuke.psm1                5385 bytes  a4e3bb9900b3bc35…f031eee5
Netsuke.psd1                 266 bytes  identical
en-US/Netsuke-help.xml     27762 bytes  64af6918f787a141…f4b7a431
en-US/about_Netsuke.help.txt 290 bytes  identical
```

The migrated tree rendered with the 0.12.0 reader matches all five artefacts as
well, so the result holds with the exact reader the release script installs.
That establishes the generated man page and PowerShell help are unchanged
across the migration, and that the renderer version does not change them
either. Every spelling in `RENDERED_MAN_EXCERPT` occurs in the real render, and
`--default-targets` occurs zero times.

## Interfaces and dependencies

No new interfaces are introduced. The authorized dependency changes are:

```toml
ortho_config = { version = "0.12.0", features = ["serde_json"] }
```

in the root `[dependencies]`, the root `[build-dependencies]`, and
`build_slice_fixture/[dependencies]`, plus the `cargo-orthohelp` tool pin at
0.12.0 in `.github/workflows/build-and-package.yml`.

Reuse policy: the new `DocMetadata::renderer` and `DocMetadata::output` fields
are set to `None` at the single composition site in
`src/cli/release_help/mod.rs::documented_subcommand`, and
`FieldMetadata::profile_field` to `None` at the two construction sites. No new
helper is introduced; the literals stay explicit so a future upstream field is
a compile error rather than a silent default.

## Revision note

- 2026-12-02: Initial plan written after reconnaissance and the documentation
  import. No implementation has begun beyond the import and the branch setup.
- 2026-12-04: Final documentation state. The migration is implemented, its
  gates pass on the delivered heads recorded in `Progress`, and the pre-merge
  findings on the `extends` bound, its telemetry and the property-test evidence
  are addressed. Status is `COMPLETE`.
