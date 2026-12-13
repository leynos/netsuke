# Retain Configuration Provenance Without Re-resolving Mutable Project Aliases

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

Branch:
`issue-985-retain-configuration-provenance-without-re-resolving-mutable-project-aliases`

Issue: <https://github.com/leynos/netsuke/issues/985>

## Purpose / big picture

Netsuke grants configuration authority according to where a file occurrence was
loaded from. An automatically discovered project `.netsuke.toml` is
project-scoped: its environment grants, fetch grants, manifest budgets, and
executable shell definitions are quarantined behind operator policy. A system
or user configuration file is operator-scoped and may grant those powers.

The project configuration path is a mutable filesystem alias. A lower-trust
actor that can replace it while Netsuke is running can currently make the
identity comparison disagree with the content that was loaded. Discovery then
treats the loaded occurrence as unmatched and reconstructs its authority from a
later filesystem observation, which defaults to operator scope. Project content
can therefore bypass grant quarantine. Three reports share this root cause: the
loaded occurrence does not retain the authority of the root that selected it,
and an inconsistent observation fails open instead of closed.

After this change, authority is fixed when a root is selected and carried with
its loaded chain. A candidate whose spelling names the project configuration
path is always project-scoped, whatever its target resolves to later. An
unresolved or inconsistent root is quarantined rather than promoted. Ordinary
operator configuration, unrelated explicit selectors, stable project files, and
the documented precedence order keep working unchanged.

Observable outcomes:

- A focused regression test proves that a project-spelling candidate whose
  resolution disagrees with the project key is not trusted.
- A regression test proves that an unmatched occurrence from an untrusted root
  has its `env_allow_var` grants removed and its `shells` declarations rejected.
- `cargo nextest run --locked --all-features -E 'test(cli::discovery)'` passes.
- The full commit gate set passes, documentation is updated, and a draft pull
  request closes issue #985.

## Context and orientation

Configuration discovery lives under `src/cli/discovery/`:

- `layers/mod.rs` walks candidate roots, loads their `extends` chains, appends
  the project-scope pass, and assigns each occurrence a `ScopedFileLayer`.
- `layers/project_key.rs` classifies the project configuration path and decides
  whether a candidate is the project file (`CandidateIdentity`).
- `layers/automatic.rs` performs the restricted first-success walk and decides
  `is_trusted_root` for the chain it returns.
- `layers/user_candidate/mod.rs` runs the Netsuke-owned user pass and refuses to
  adopt a candidate that could be the project file.
- `project_policy.rs` carries `FileScope` and `RootAuthority` on each occurrence
  and performs grant quarantine in `retain_layers_and_resolve_json`.
- `mod.rs` resolves the explicit selector and loads an explicit chain before
  `scope_selected_primary_layer` classifies it.

The `ortho_config` 0.12.0 loader canonicalizes every file it reads and records
that canonical path in the `MergeLayer`. The project pass loads the mutable
project path a second time. Authority must therefore come from the selected
root, not from a fresh resolution after loading: the recorded path is
diagnostic metadata, while the selection decision is authority evidence.

## Constraints

- Preserve ordinary configuration precedence (defaults < files < environment <
  CLI), automatic discovery order, and the user-before-system pass.
- Preserve the documented explicit-selector rule: an unrelated explicit chain
  remains operator-scoped; an explicit chain whose selected primary is the
  project file is project-scoped.
- Do not change the public CLI or configuration schema.
- Do not mutate process-wide environment or the working directory in tests.
- Keep files under the 400-line limit and document every private helper.
- Keep ordinary precedence, policy scope, and executable authority as separate
  decisions; do not conflate diagnostic path metadata with authority evidence.
- Red-Green-Refactor: add the failing regression tests and observe their
  failure before changing production code.

## Tolerances (exception triggers)

- Scope: stop and escalate if the change grows beyond the discovery modules,
  their tests, and the documentation named below.
- Dependency: stop and escalate if the fix requires changing or patching
  `ortho_config`; the remediation must work with the locked 0.12.0 interface.
- Semantics: stop and escalate if a documented stable case (operator config,
  unrelated explicit config, stable project config) must change authority.
- Gates: stop and escalate if the full commit gate set cannot pass after two
  remediation rounds for the same failure.

## Risks

- Conservative failure closes may remove grants from an operator file whose
  identity cannot be established. That is a deliberate denial, not a privilege
  escalation, and is documented as a tightening.
- The loader does not record the literal spelling of an `extends` parent, so a
  project file reached as an ancestor of an operator chain can still be
  misclassified if an attacker swaps the alias and restores it between every
  observation. Selection-time provenance closes the reported root-candidate
  path, and a post-load consistency check withholds authority when the project
  path no longer resolves to the recorded identity. The residual double-swap
  race is bounded by operator configuration naming the mutable path and will be
  documented.
- Adding normalization calls could invalidate the chain-depth invariant; keep
  the call count independent of chain depth.

## Progress

- [x] (2026-12-07) Renamed the branch, set the Lody session title, and linked
  the session from issue #985.
- [x] (2026-12-07) Read the discovery, project-policy, and upstream loader
  sources; identified the fail-open branches.
- [x] (2026-12-07) Added three regression tests: a project-spelling candidate
  keeps its identity when resolution moves, an untrusted discovered occurrence
  loses `env_allow_var`, and an explicit project selector stays quarantined
  when its alias target moves. The focused red run is queued behind host
  compile admission.
- [x] (2026-12-08) Observed the focused red run fail for the expected reasons:
  the project spelling classified as `Other`, the untrusted occurrence retained
  `env_allow_var`, and the explicit project selector retained its grant. The
  run exited 100 after building under the host's compile-admission queue.
- [x] (2026-12-08) Carried selection-time root provenance into occurrence
  scoping; inconsistent, unresolved, and project roots are project-scoped.
- [x] (2026-12-08) Captured the explicit project key before loading and applied
  the literal project-spelling rule; `still_matches` withholds trust when the
  identity changed during loading.
- [x] (2026-12-07) Updated the users' guide, design document, developers'
  guide, and the ADR-0021 / ADR-0026 amendments.
- [x] (2026-12-08) Focused green: all three regression tests pass with
  `cargo nextest run --locked --all-features --lib -E ...` (3 passed, 3827
  skipped); the full `cli::discovery` library suite is running next.
- [ ] Run the full commit gates.
- [ ] Push, open a draft PR, and shepherd it through review and merge.

## Surprises & discoveries

- The automatic walk classifies `is_trusted_root` *after* the chain has loaded,
  so a single alias swap before the load can grant operator trust. Moving the
  decision before the load is necessary but not sufficient: the resolved target
  can still differ from the key, so the project path's spelling must itself
  identify the project file.
- A single swap is already masked by the second project-scope pass when the
  alias stays on the new target. The reported exploit needs the alias to
  disagree between the automatic pass and the project pass; the regression
  tests therefore exercise both the trust decision and the scoping decision
  rather than relying on wall-clock interleaving.
- `scope_discovered_occurrence` currently returns operator *scope* for every
  non-operator outcome, which is what lets environment grants escape even when
  executable authority is withheld.
- The cold all-features test build took over two hours and exceeded the
  harness's background time limit while queued for compile admission. The
  worktree's `rust-analyzer` held the shared `target/` lock for its
  `cargo check --workspace --all-targets`, so the focused run was relaunched
  detached with `setsid` and a log file; the repository memory's target-lock
  guidance (wait, do not kill `rust-analyzer` or split the target directory)
  was followed.
- `ProjectKey::classify` and `still_matches` need
  `pub(in crate::cli::discovery)` visibility, not `pub(super)`: the explicit
  discovery branch calls them from outside `layers`.
- The local `coderabbit review --agent` pass raised five findings: two
  doc-style ADR findings and three correctness findings that deepen the same
  invariant. All were valid. The three correctness findings were an ambiguous
  key could be caught by an early match before the whole-chain quarantine; a
  key that resolved at capture then stopped resolving returned consistent; and
  the user pass compared against the stale scan-start key. The first is fixed
  by quarantining the whole explicit chain whenever the key is ambiguous, the
  second by recording `ProjectKey::resolved` and returning inconsistent when a
  captured resolution later fails, and the third by re-deriving the key after
  the candidate loads. The two ADR findings are fixed by converting ADR-0021
  and ADR-0026 to the style guide's `## Amendments` section with an
  `Amended <date>` Status banner.

## Decision log

- Authority is a property of the selected root, decided before its chain is
  loaded. Post-load path comparisons may only reduce authority.
- `ProjectKey` retains the project path's absolute lexical spelling. A
  candidate with that spelling is the project file even when it resolves
  elsewhere, because the path is a mutable alias and its current target says
  nothing about which file the selection named.
- Non-operator roots are project-scoped. `RootAuthority::Untrusted` with
  `FileScope::Operator` remains reserved for an explicit chain that is provably
  unrelated to the project file.
- The explicit project key is captured before the explicit chain loads, and the
  selector path is compared literally with the project path before resolution.
- After a chain loads, `ProjectKey::still_matches` rechecks that the project
  path resolves to the recorded identity. A mismatch withholds authority from
  the discovered chain instead of promoting it; the check can only reduce
  authority and adds one constant normalization call.
- Diagnostics keep recording canonical layer paths; authority no longer depends
  on re-reading them.
- A `ProjectKey` records whether it resolved at capture. A captured resolution
  that later fails is a change, not a stable absence, so `still_matches`
  returns inconsistent for it while a never-resolved key at the same spelling
  stays consistent.
- An ambiguous key quarantines the whole explicit chain before any early
  match, because no occurrence can be proven distinct from the project file.
- The user pass re-derives the project key after loading its candidate, because
  a candidate unrelated at scan start may resolve to the project file later.

## Outcomes & retrospective

To be completed when the change is delivered.

## Conformance basis

- Issue #985 and its three reports
  (`98bbde01-b72f-4f82-994b-374ebd532843`,
  `15e46057-41a7-49c6-818b-5175987a285c`,
  `15dc468f-b256-45bf-92f3-2239249fcdbb`).
- ADR-0021 (project fetch policy below the operator ceiling) and ADR-0026
  (project environment policy below the operator ceiling), amended by this
  change.
- `docs/netsuke-design.md`, `docs/developers-guide.md`, and
  `docs/users-guide.md` configuration sections.
- `ortho_config` 0.12.0 as locked by `Cargo.lock`.

## Verification plan

Invariants:

1. A candidate whose absolute lexical spelling is the project configuration
   path is classified `CandidateIdentity::Project` and is never trusted,
   regardless of what it resolves to.
2. A resolved candidate that names a different file is trusted; one that cannot
   be resolved is not.
3. Every occurrence loaded from a project or unresolved root carries
   `FileScope::Project`, so environment and fetch grants are quarantined and
   executable shell declarations are rejected.
4. An operator root's unrelated occurrences keep `FileScope::Operator` and
   `RootAuthority::Operator`; occurrences matching the project key keep project
   scope.
5. The explicit chain key is observed before the chain loads; a selector whose
   spelling is the project path is project-scoped even if its target changed.
6. Normalization calls do not grow with `extends` chain depth.

Methods and artefacts:

- Written `rstest`/`#[test]` cases in
  `src/cli/discovery/layers/tests/authority/cases.rs` for invariants 1-4,
  including a scripted `PathNormalizer` that resolves the project path to a
  stale target while the loader reads the current one.
- Written cases in `src/cli/discovery/layers/tests/` for invariant 5, driving
  `discover_file_layers` with an explicit selector and a scripted normalizer.
- The existing `project_layer_scan_does_not_normalize_each_inherited_layer`
  test for invariant 6.
- Commands:
  `cargo nextest run --locked --all-features -E 'test(cli::discovery)'`, then
  `make check-fmt`, `make lint`, `make test`, `make doc-coverage`, and
  `make markdownlint`.
- Non-vacuity: each regression test is run against the unmodified code first
  and must fail for the reported reason (trust granted or grants retained). The
  stable operator and explicit-selector cases are retained as witnesses that
  the tightening did not quarantine ordinary configuration.
