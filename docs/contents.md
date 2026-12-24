# Documentation contents

This index groups the primary Netsuke documentation by purpose so design,
operator, user, and contributor references are easier to find.

## Documentation index

- [contents.md](contents.md): This index for the Netsuke documentation set.
- [repository-layout.md](repository-layout.md): Path ownership and repository
  structure guide for contributors, including the
  [module ownership](repository-layout.md#internal-support-module-ownership).

## Core design and planning

- [terms-of-reference.md](terms-of-reference.md): Problem statement, target
  users, scope, non-goals, success criteria, and open questions that the design
  and roadmap trace back to.
- [netsuke-design.md](netsuke-design.md): Primary architecture, manifest, and
  execution design document.
- [netsuke-cli-design-document.md](netsuke-cli-design-document.md): Command-line
  interface design and user-experience requirements.
- [git-change-detection-helpers-design.md](git-change-detection-helpers-design.md):
  Git change-detection and glob-matching contracts and verification guidance
  for maintainers, reviewers, and manifest authors.
- [UX and semantic design](netsuke-test-framework-ux-design.md): Test
  dialect, mocking model, and command surface for the Netsukefile testing
  framework.
- [Technical design](netsuke-test-framework-technical-design.md):
  Implementation architecture for the Netsukefile testing framework.
- [netsuke-linter-design.md](netsuke-linter-design.md): Manifest linter design,
  covering the rule model, compiler-stage hooks, suppression grammar, policy
  configuration, and output schemas behind `netsuke check`.
- [netsuke-linter-rules.md](netsuke-linter-rules.md): Reference for every lint
  rule `netsuke check` ships, with its category, default severity, rationale,
  and remediation.
- [roadmap.md](roadmap.md): Phased implementation plan and tracked delivery
  work.
- [roadmap-composition.md](roadmap-composition.md): Roadmap continuation for
  local includes, versioned bundles, explicit external acquisition, and
  composition-specific execution-context integration.
- [roadmap-progressive-enhancement.md](roadmap-progressive-enhancement.md):
  Phases 20 to 25 for shallow-end compatibility, optional typed inputs,
  contention classes, states and probes, owned cleanup, and maturity policies.
- [roadmap-hexagonal-hardening.md](roadmap-hexagonal-hardening.md):
  Proposed phases 26 to 29 for semantic hardening, architecture checking, and a
  compatibility-gated Paralegal experiment.
- [hexagonal-hardening-inventory.md](hexagonal-hardening-inventory.md):
  Revision-pinned constructors, mutators, consumers, findings, and
  compatibility obligations for the semantic-hardening work.
- [archive/roadmap-completed-foundations.md](archive/roadmap-completed-foundations.md):
  Archived completed roadmap foundations with relevance assessments and
  traceability notes.
- [formal-verification-methods-in-netsuke.md](formal-verification-methods-in-netsuke.md):
  Recommended scope and delivery order for Kani, Proptest, and optional Verus
  checks.

## Requests for comments

- [rfcs/rfc-0001-structured-command-blocks-and-argv-templates.md](rfcs/rfc-0001-structured-command-blocks-and-argv-templates.md):
  Proposed structured command blocks, shell-free argv templates, typed Jinja
  interpolation, stream routing, and pipeline semantics.
- [rfcs/rfc-0009-structured-command-working-directories.md][rfc-0009]:
  Normative amendment adding capability-scoped per-command working directories
  to RFC 0001.
- [rfcs/rfc-0010-runtime-bindings-and-secure-execution-contexts.md][rfc-0010]:
  Normative amendment adding bounded stdout environment capture, standard-error
  pipelines, environment-selected working directories, and secure temporary
  execution directories to RFC 0001.
- [rfcs/rfc-0011-allow-listed-structured-command-shells.md][rfc-0011]:
  Normative amendment adding finite built-in and trusted configured shell names
  to RFC 0001 structured command blocks.
- [rfcs/rfc-0002-repository-relative-manifest-includes.md][rfc-0002]:
  Deterministic repository-relative manifest includes with cycle detection,
  provenance, namespaces, and duplicate rejection.
- [rfcs/rfc-0003-versioned-local-manifest-bundles.md](rfcs/rfc-0003-versioned-local-manifest-bundles.md):
  Versioned local bundles with typed parameters, explicit exports, SemVer
  selection, canonical digests, and lock records.
- [rfcs/rfc-0004-digest-pinned-external-bundles-and-git-provenance.md][rfc-0004]:
  Later digest-pinned external Git bundles with exact tag resolution, immutable
  object provenance, bounded acquisition, caching, and offline verification.
- [RFC 0005: Harden release integrity and
  admission](rfcs/rfc-0005-harden-release-integrity-and-admission.md): Proposed
  release-profile invariants, secret and dependency policy, and exact-commit
  release admission.
- [rfcs/rfc-0006-ansible-inspired-template-standard-library-expansion.md](rfcs/rfc-0006-ansible-inspired-template-standard-library-expansion.md):
  Survey of the ansible-core Jinja standard library, with an explicit
  disposition for every candidate helper and Netsuke-native contracts for the
  accepted set.
- [rfcs/rfc-0013-structured-data-interchange-helpers.md](rfcs/rfc-0013-structured-data-interchange-helpers.md):
  First focused child of RFC 0006: the JSON and YAML interchange helpers and
  the cross-cutting contract discharged for them.
- [rfcs/rfc-0014-mapping-and-sequence-transform-helpers.md](rfcs/rfc-0014-mapping-and-sequence-transform-helpers.md):
  Second focused child of RFC 0006: the mapping and sequence transform helpers
  and the cross-cutting contract discharged for them.
- [rfcs/rfc-0015-ordered-collection-algebra-and-truth-predicates.md](rfcs/rfc-0015-ordered-collection-algebra-and-truth-predicates.md):
  Third focused child of RFC 0006: the ordered set algebra, the bounded
  combinatorial filters, and the collection and truth predicates.
- [rfcs/rfc-0016-pattern-and-version-predicates.md](rfcs/rfc-0016-pattern-and-version-predicates.md):
  Fourth focused child of RFC 0006: the `netsuke-regex-v1` pattern family, the
  bounded pattern cache, and the strict version predicate.
- [rfcs/rfc-0017-lexical-path-composition.md](rfcs/rfc-0017-lexical-path-composition.md):
  Fifth focused child of RFC 0006: the `dialect` path parsers, the lexical
  composition filters, and the pure `abs` test.
- [rfcs/rfc-0018-host-state-predicates-and-environment-expansion.md](rfcs/rfc-0018-host-state-predicates-and-environment-expansion.md):
  Sixth focused child of RFC 0006: the filesystem predicates, the `files_only`
  option on `glob`, and the environment-expanding filter.
- [rfcs/rfc-0019-encoding-identity-and-formatting-helpers.md](rfcs/rfc-0019-encoding-identity-and-formatting-helpers.md):
  Seventh focused child of RFC 0006: the Base64 and URL codecs, the
  deterministic UUID derivation, the shell quoter, the comment decorator, the
  size formatters, and the text digest.
- [rfcs/rfc-0020-date-and-time-conversion-helpers.md](rfcs/rfc-0020-date-and-time-conversion-helpers.md):
  Eighth and final focused child of RFC 0006: the shared conversion-specifier
  set, the timestamp parser, and the locale-pinned formatter.
- [rfcs/rfc-0007-netsukefile-testing-framework.md](rfcs/rfc-0007-netsukefile-testing-framework.md):
  Proposed Netsukefile testing framework: the `netsuke test` command, the YAML
  test dialect, and its mocking model.
- [rfcs/rfc-0012-property-based-testing-of-generated-build-scripts.md][rfc-0012]:
  Proposed property-testing extension to RFC 0007: the `result.actions` view,
  bounded declarative generation, and built-in metamorphic relations over
  generated build scripts.
- [RFC 0008: Repository-wide code-health contracts and
  fuzzing](rfcs/rfc-0008-repository-wide-code-health-contracts-and-fuzzing.md):
  Proposed workflow-policy validation, gate self-consistency, health-signal
  ownership, and scheduled coverage-guided fuzzing.
- [RFC 0021: Managed states and functional probes][rfc-0021]: Optional
  preparation contracts, default built-in checks, and bounded external probes.
- [RFC 0022: Optional typed task inputs][rfc-0022]: Gradual input annotation,
  shared bundle-parameter validation, and explicit source provenance.
- [RFC 0023: Artefact ownership and scoped cleanup][rfc-0023]: Exact output
  ownership, bounded previews, and capability-scoped deletion.
- [RFC 0024: Named contention classes][rfc-0024]: Optional per-edge limits
  lowered to Ninja pools, with explicit invocation-only scope.
- [RFC 0025: Progressive enhancement and maturity policies][rfc-0025]:
  Shallow-end compatibility and opt-in, scoped, trust-aware enforcement.

- [RFC 0026](rfcs/rfc-0026-harden-the-compiler-and-execution-boundaries.md):
  Proposed resolved operations, shell binding, application execution, and
  diagnostic boundaries.
- [RFC 0027](rfcs/rfc-0027-check-an-executable-architecture-contract.md):
  Proposed structural policy, explicit analysis coverage, migration debt, and
  qualified checking.
- [RFC 0028](rfcs/rfc-0028-evaluate-paralegal-for-architectural-flow-checks.md):
  Proposed bounded Paralegal trial, starting with Netsuke toolchain
  compatibility.
- [RFC 0029: First-class host facts][rfc-0029]: Ansible-informed, typed
  platform observations, explicit collection, privacy-preserving discovery, and
  reproducible planning without ambient environment probes.
- [RFC 0036: Shell parsing and verified transformations][rfc-0036]: Proposed
  parser qualification, shared validation contracts, Kani checks, Verus proofs,
  and mandatory harmonization of immediate fixes through a post-merge programme.

[rfc-0009]: rfcs/rfc-0009-structured-command-working-directories.md
[rfc-0012]: rfcs/rfc-0012-property-based-testing-of-generated-build-scripts.md
[rfc-0010]: rfcs/rfc-0010-runtime-bindings-and-secure-execution-contexts.md
[rfc-0002]: rfcs/rfc-0002-repository-relative-manifest-includes.md
[rfc-0004]: rfcs/rfc-0004-digest-pinned-external-bundles-and-git-provenance.md
[rfc-0011]: rfcs/rfc-0011-allow-listed-structured-command-shells.md
[rfc-0021]: rfcs/rfc-0021-managed-states-and-functional-probes.md
[rfc-0022]: rfcs/rfc-0022-optional-typed-task-inputs.md
[rfc-0023]: rfcs/rfc-0023-artefact-ownership-and-scoped-cleanup.md
[rfc-0024]: rfcs/rfc-0024-named-contention-classes.md
[rfc-0025]: rfcs/rfc-0025-progressive-enhancement-and-maturity-policies.md
[rfc-0029]: rfcs/rfc-0029-first-class-host-facts.md
[rfc-0036]: rfcs/rfc-0036-shell-parsing-and-verified-transformations.md

## Decision records

- [adr-0001-replace-serde-yml-with-serde-saphyr-for-yaml-parsing-in-netsuke.md](adrs/adr-0001-replace-serde-yml-with-serde-saphyr-for-yaml-parsing-in-netsuke.md):
  YAML parser migration decision record.
- [adr-0002-replace-cucumber-rs-with-rstest-bdd-for-behavioural-tests.md](adrs/adr-0002-replace-cucumber-rs-with-rstest-bdd-for-behavioural-tests.md):
  Behavioural-testing framework migration decision record.
- [adr-0003-keep-foreach-and-when-scoped-to-manifest-targets.md](adrs/adr-0003-keep-foreach-and-when-scoped-to-manifest-targets.md):
  Manifest control-key scoping decision record.
- [adr-0004-render-the-graph-subcommand-in-process.md](adrs/adr-0004-render-the-graph-subcommand-in-process.md):
  Graph rendering architecture decision record.
- [adr-0005-use-a-typed-which-resolver-error.md](adrs/adr-0005-use-a-typed-which-resolver-error.md):
  Typed executable resolver error decision record for `which` and
  `command_available`.
- [adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md](adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md):
  Pinned-nightly Polonius borrow-checker adoption decision record.
- [adr-0007-publish-the-crates-io-package-as-netsuke-build.md](adrs/adr-0007-publish-the-crates-io-package-as-netsuke-build.md):
  crates.io package rename decision record, and the package-versus-target
  naming rule it establishes.
- [adr-0008-environment-seam-taxonomy.md](adrs/adr-0008-environment-seam-taxonomy.md):
  Environment seam taxonomy decision record: three sanctioned shapes for
  injecting environment-dependent input instead of reading the process directly.
- [adr-0009-bounded-redacted-telemetry-for-manifest-evaluation.md](adrs/adr-0009-bounded-redacted-telemetry-for-manifest-evaluation.md):
  Manifest telemetry decision record, separating observability from evaluation
  and bounding and redacting the emitted metrics and spans.
- [adr-0010-scope-the-glob-metadata-capability-to-the-literal-prefix.md](adrs/adr-0010-scope-the-glob-metadata-capability-to-the-literal-prefix.md):
  Glob capability-scoping decision record, opening the metadata capability at a
  pattern's literal directory prefix instead of an ambient root.
- [adr-0011-use-ninja-dyndep-for-serial-dependency-ordering.md](adrs/adr-0011-use-ninja-dyndep-for-serial-dependency-ordering.md):
  Serial `deps` ordering decision record, covering staged Ninja dyndep bundles,
  their scoped execution guarantee, and generated-state ownership.
- [ADR-0012](adrs/adr-0012-bound-dyndep-sidecar-retention.md):
  Deterministic retention, lease, and failure-boundary policy for generated
  dyndep sidecars.
- [ADR-0013](adrs/adr-0013-application-owned-configuration-observability.md):
  Application-owned configuration-load metrics, verbose snapshots, and bounded
  label vocabulary.
- [ADR-0014: backend text escaping](adrs/adr-0014-use-a-typed-ninja-text-escaping-seam.md):
  Ninja backend escaping boundary decision record, preserving ordinary shell
  dollar syntax in manifests without coupling the IR to Ninja.
- [ADR-0015](adrs/adr-0015-use-bounded-git-cli-queries-for-change-detection.md):
  Feature-private, bounded Git CLI queries for standard-library change
  detection.
- [ADR-0016: public CLI metadata source of truth](adrs/adr-0016-public-cli-metadata-source-of-truth.md):
  Release-help metadata composition boundary for configuration fields,
  parser-only selectors, and subcommands.
- [ADR-0017](adrs/adr-0017-require-utf-8-ninja-invocation-paths.md):
  UTF-8 Ninja invocation-path boundary decision record, with early diagnostics
  for unsupported build-file and working-directory encodings.
- [ADR-0018](adrs/adr-0018-terminate-ninja-options-before-build-targets.md):
  Ninja target operand-boundary decision record, preventing forwarded targets
  from being parsed as Ninja options.
- [ADR-0019](adrs/adr-0019-select-allow-listed-structured-command-shells.md):
  Allow-listed structured-command shell selection, trusted configuration
  authority, resolution, lowering, diagnostics, and safety boundaries.
- [ADR-0020](adrs/adr-0020-bounded-release-admission-observability.md):
  Bounded metrics and operator-facing export for release admission and
  staging/publication operations.
- [ADR-0021](adrs/adr-0021-keep-project-fetch-policy-below-the-operator-ceiling.md):
  Trust-aware merging of project fetch-policy requests with operator-enforced
  network policy.
- [ADR-0022](adrs/adr-0022-isolate-pr-coverage-submission.md): Isolated
  pull-request coverage generation, hostile-artefact validation, and trusted
  CodeScene submission with bounded correlation observability.
- [ADR-0023](adrs/adr-0023-revalidate-every-fetch-redirect.md): Redirect policy
  decision record, making network policy an invariant of every outbound fetch
  hop.
- [ADR-0024](adrs/adr-0024-require-explicit-recursive-which-search.md):
  Explicit opt-in for recursive workspace executable discovery, preserving a
  PATH-only default and its manifest trust boundary.
- [ADR-0025](adrs/adr-0025-keep-pr-coverage-local.md): Local pull-request
  coverage ratcheting with persistent coverage data owned by `main`.
- [ADR-0026](adrs/adr-0026-keep-project-environment-policy-below-the-operator-ceiling.md):
  Exact-name manifest environment policy evaluated before the reader, with
  project allow entries quarantined below the operator ceiling.
- [ADR-0027](adrs/adr-0027-command-placeholder-contract.md): Command placeholder
  set, the backtick-handling boundary, and the scope of the `shlex` acceptance
  guard, stated for the uniform marker set ADR-0034 established.
- [ADR-0028](adrs/adr-0028-defer-replacing-the-split-build-dir-harness-test.md):
  Deferred trim of the split-build-dir harness test, with the serialized-lane
  measurements that made the figure unstable and the ten-run gate that reopens
  the question.
- [ADR-0029](adrs/adr-0029-make-mold-and-the-parallel-frontend-the-default-build.md):
  `mold` and the parallel `rustc` front end as the committed default build,
  with the release and coverage exclusions, the Cranelift refusal, and the
  toolchain-versus-tools boundary.
- [ADR-0030](adrs/adr-0030-ninja-emission-determinism-contract.md): The
  published process-level determinism guarantee for Ninja emission, its
  parameter tuple and preconditions, what is explicitly not promised, and why
  Kani cannot discharge insertion-order invariance.
- [ADR-0032](adrs/adr-0032-validate-the-windows-final-component-through-a-same-handle-reparse-point-open.md):
  Windows final component validation through a same-handle reparse-point open.
- [ADR-0033](adrs/adr-0033-record-split-build-cargo-messages.md): Recorded Cargo
  messages for split-build artefact discovery, preserving parser coverage
  without an always-cold nested workspace build. Superseded by ADR-0059.
- [ADR-0034](adrs/adr-0034-preserve-script-in-and-out-as-shell-variables.md):
  Script `$in` and `$out` shell-variable semantics and marker-token separation.
- [ADR-0035](adrs/adr-0035-own-semantic-compiler-and-execution-boundaries.md):
  Proposed semantic compiler/model ownership and application execution
  boundaries.
- [ADR-0036](adrs/adr-0036-enforce-architecture-through-complementary-checks.md):
  Proposed complementary architecture checks, explicit coverage, and reviewed
  migration exceptions.
- [ADR-0037](adrs/adr-0037-gate-paralegal-adoption-on-measured-evidence.md):
  Proposed evidence gates for the optional Paralegal experiment, without
  mandatory adoption.
- [ADR-0038](adrs/adr-0038-runtime-annotation-introspection-in-workflow-contracts.md):
  Runtime annotation introspection declared unsupported for the workflow
  contract tests, with the loader gate's stale `TYPE_CHECKING` claim corrected
  and a revisit gate that reopens on a real consumer.
- [ADR-0039](adrs/adr-0039-run-the-kani-proofs-on-a-pull-request-only-when-their-inputs-change.md):
  Change-scoped Kani proofs, running the required `kani-smoke` harnesses on a
  pull request only when a derived proof input changes, and in full on `main`
  and nightly.
- [ADR-0040](adrs/adr-0040-focused-child-rfcs-for-survey-rfcs.md): Splitting a
  survey RFC into focused child RFCs, each owning one or more capability
  groups, with the accepted set partitioned by a coverage map and guarded by a
  derivation-based coverage test.
- [ADR-0041](adrs/adr-0041-canonical-recipe-shell-quoting-surface.md):
  `shell_quote` and `shell_join` as the canonical recipe quoting surface, with
  two dialects and a host-dependent default.
- [ADR-0042](adrs/adr-0042-run-the-shared-cv-005-contract-checker.md): Running
  the pinned shared CV-005 contract checker beside the local workflow contracts.
- [ADR-0043](adrs/adr-0043-consolidated-structured-command-execution-contract.md):
  One structured-command execution contract across RFC 0001, RFC 0009, RFC
  0010, RFC 0011, and ADR-0019: the `cwd` stream-path base, absolute-`cwd`
  rejection, the two capture forms, the two temporary-directory spellings, and
  the reserved `1.1.0` manifest minor version.
- [ADR-0044](adrs/adr-0044-hermetic-help-targets-graph-json.md):
  Versioned graph JSON from the restricted help-targets query, with
  declaration-level nodes, authored edges, and raw legacy recipes.
- [ADR-0045](adrs/adr-0045-isolate-command-list-entries.md): Opt-in command-list
  entry isolation with shared mode preserved as the default.
- [ADR-056](adrs/adr-0056-manifest-linting-under-netsuke-check.md):
  Manifest-linting decision record, placing the linter under `netsuke check`,
  treating findings as data with a threshold-selected success or failure
  document, and fixing the rule-identifier and rule-text ownership rules.
- [ADR-057](adrs/adr-0057-anchor-tracing-test-callsite-interest-rebuilds.md):
  Retaining two inert test dispatches to prevent stale single-registrar
  callsite-interest writes during concurrent capture setup.
- [ADR-0046-agent-consistent-human-first-cli.md](adrs/adr-0046-agent-consistent-human-first-cli.md):
  Human-first, agent-consistent CLI doctrine decision record.
- [ADR-0047: Kani IR harnesses](adrs/adr-0047-bound-kani-intermediate-representation-ir-harnesses-to-small-n.md):
  Kani IR harness bound and Proptest hand-off decision record.
- [ADR-0048](adrs/adr-0048-explicit-config-selection-outside-orthoconfig.md):
  Explicit configuration selector ownership decision record.
- [ADR-0049: base-directory seam](adrs/adr-0049-base-directory-seam-and-c-anchoring.md):
  Base-directory seam for manifest and glob resolution, explicit-selector
  independence from `-C`, and the in-process environment-mutation gate.
- [ADR-0050-bound-manifest-template-evaluation.md](adrs/adr-0050-bound-manifest-template-evaluation.md):
  Manifest evaluation resource budget decision record.
- [ADR-0051](adrs/adr-0051-compile-the-build-script-module-slice-in-the-workspace-graph.md):
  Compiling the build-script module slice in the Cargo workspace graph rather
  than inside a timed test body.
- [ADR-0058](adrs/adr-0058-reveal-a-relay-phony-to-avoid-the-ninja-out-edge-reallocation-crash.md):
  Revealing a relay phony per staged serial dependency, to keep emitted bundles
  out of the Ninja out-edge reallocation crash.
- [ADR-0059](adrs/adr-0059-keep-compile-time-contracts-out-of-timed-tests.md):
  Compiling public-API contracts as a workspace library and rejections as
  pinned compile-fail doctests, retiring the direct-`rustc` test harness and
  moving package verification into `make test-package-verify`.
- [ADR-0060](adrs/adr-0060-readable-inline-recipe-progress.md):
  Bounded, localized Ninja progress labels for inline recipe edges.
- [ADR-0061](adrs/adr-0061-select-ninja-console-pool-per-build-edge.md):
  Select Ninja's console pool on individual build edges while preserving action
  identity and rejecting incompatible scheduling annotations.
- [ADR-0068](adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md):
  Include every prerequisite kind in whole-manifest cycle detection while
  keeping output aliases and serial scheduling semantics explicit.
- [ADR-0069](adrs/adr-0069-split-the-localization-key-tables.md): Splitting the
  Fluent key tables by audience under Whitaker's module line cap, while the
  build audit and `keys::ALL_KEYS` keep seeing one key set.
- [ADR-0070](adrs/adr-0070-deny-by-default-test-mode-stdlib.md):
  Deny-by-default stdlib surface for `netsuke test`, typed refusal stubs, and
  template overlays that replace withheld functions by name.
- [ADR-0071](adrs/adr-0071-bind-windows-recipe-interpreters-to-trusted-absolute-paths.md):
  Binding Windows recipe interpreters to a trusted absolute path, so Windows
  executable search cannot select a workspace-controlled decoy.
- [ADR-0072](adrs/adr-0072-display-policy-contract-and-terminal-verification.md):
  One resolved terminal display plan shared by status, tracing, diagnostics,
  and help, with policy snapshots and terminal-rendering tests.
- [ADR-0073](adrs/adr-0073-split-the-kani-mutation-compile-gate.md): Splitting
  the Kani mutation compile gate into a prewarm, a negative-compile check, and
  a patch sweep, with the cold dependency build paid once.
- [ADR-0074](adrs/adr-0074-typed-records-for-release-policy-boundaries.md):
  Frozen slotted records at release policy boundaries, with adapters owning
  external record shapes and domain-shaped mappings retained.
- [ADR-0075: Manifest schema versions and admission](adrs/adr-0075-manifest-schema-versions-and-admission.md):
  Schema-version meaning, feature admission, and allocation lifecycle.
- [ADR-0076: Progressive enhancement contract boundaries](adrs/adr-0076-progressive-enhancement-contract-boundaries.md):
  Shared feature identifiers, operation ownership, shallow-end, and operator
  ceilings.
- [ADR-0077: Managed state schema](adrs/adr-0077-managed-state-schema.md):
  Optional state declarations and readiness-operation contracts.
- [ADR-0078: Typed task input schema](adrs/adr-0078-typed-task-input-schema.md):
  Optional typed root inputs and their shared value contract.
- [ADR-0079: Artefact ownership schema](adrs/adr-0079-artefact-ownership-schema.md):
  Explicit output ownership and bounded cleanup declarations.
- [ADR-0080: Contention class schema](adrs/adr-0080-contention-class-schema.md):
  Optional named contention classes lowered through the existing scheduler.
- [ADR-0081: Maturity policy schema](adrs/adr-0081-maturity-policy-schema.md):
  Shallow-end policy composition and rule-to-feature requirements.
- [ADR-0082: Authorize release writes from the caller's policy](adrs/adr-0082-authorize-release-writes-from-the-callers-policy.md):
  Reusable release inputs bind publication whatever trigger reached the run.
- [ADR-0083: Accept environment Boolean digits and case-insensitive policy
  values](adrs/adr-0083-accept-environment-boolean-digits-and-case-insensitive-policies.md):
  Accepted configuration value forms and the indexed-list rejection.
- [ADR-0084: Declare phony and always work permanently dirty to Ninja](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md):
  Hidden outputs and a shared force node for `phony` and `always` lowering.
- [ADR-0085: Bound canonical admission resources](adrs/adr-0085-bound-canonical-admission-resources.md):
  Occurrence-based depth, node, and byte ceilings for canonical admission, so a
  shared host graph is refused rather than expanded without bound.
- [ADR-0086: Select the pinned mold through Cargo's linker key](adrs/adr-0086-select-the-pinned-mold-through-cargos-linker-key.md):
  The `linker` key as the setting an exported `RUSTFLAGS` does not displace,
  the wrapper that selects mold, and the opt-out the excluded lanes set.
- [ADR-0087: Share one resource-bounds module](adrs/adr-0087-shared-resource-bounds-for-stdlib-helpers.md):
  One resource-bounds module across stdlib helpers, so the RFC 0006 ceilings,
  checked arithmetic, and typed refusals are written once.
- [ADR-0088: Name an executable phony hidden output from its recipe](adrs/adr-0088-name-an-executable-phony-hidden-output-from-its-recipe.md):
  A typed `Action` opt-in exports the hidden `.netsuke/phony` path as
  `NETSUKE_PHONY_OUT` through an edge-level command override.
- [ADR-0089: Select one executable rule and reject delegation during
  lowering](adrs/adr-0089-select-one-rule-and-reject-delegation-during-lowering.md):
  One selected rule per entry, delegation rejected as a typed lowering error,
  and duplicate rule names settling as last-wins.
- [ADR-0090: Macro substitution rebinds imports to journalling wrappers](adrs/adr-0090-macro-substitution-rebinds-imports-to-journalling-wrappers.md):
  A manifest macro is substituted or spied by rebinding its prelude record, in
  place, to a generated journalling wrapper; spies capture the template.
- [ADR-0091: Query a private RPM copy through a fixed
  operand](adrs/adr-0091-query-a-private-rpm-copy-through-a-fixed-operand.md):
  A private, lead-checked RPM copy queried through `--nomanifest`, `--` and a
  fixed operand, so macro syntax cannot reach the package query.
- [ADR-0092: Manifest macro call blocks depend on definition
  order](adrs/adr-0092-manifest-macro-call-blocks-depend-on-definition-order.md):
  The existing order-dependent binding is kept, documented and given a
  localized remedy hint; order independence is deferred to roadmap 7.1.5.

## Proposals

- [rfcs/](rfcs/): Requests for Comments proposing changes that need technical
  review before they become binding.

## User and operator guides

- [quickstart.md](quickstart.md): First-run walkthrough for building with
  Netsuke.
- [v0-1-0-migration-guide.md](v0-1-0-migration-guide.md): Migration notes for
  the v0.1.0 child-environment API, glob behaviour, and serial-dependency
  additions, plus the stability caveat that covers them.
- [Package installation checks](package-install-checks.md) describes the
  release rehearsal and pull-request package probes.
- [release-admission-canaries.md](release-admission-canaries.md): Pinned
  downstream v0.1.0 release-admission canaries, their shared bootstrap, and
  intentional Makefile and helper-script boundaries.
- [v0-1-1-migration-guide.md](v0-1-1-migration-guide.md): Pointers to the v0.1.0
  changes for dependency-only aggregates and `which` resolver counters.
- [v0-2-0-migration-guide.md](v0-2-0-migration-guide.md): Migration signpost
  for the `netsuke check` linter and its rule, severity, and suppression
  policy, with pointers to the v0.1.0 changes a beta upgrader still owes.
- [users-guide.md](users-guide.md): End-user reference for authoring and
  running Netsuke manifests, including executable discovery and
  `command_available` branch selection.
- [stdlib-yaml-and-jinja-guide.md](stdlib-yaml-and-jinja-guide.md): Complete
  template standard-library reference with executable YAML and Jinja examples.

- [ortho-config/README.md](ortho-config/README.md): Provenance, regeneration
  commands, and link policy for the generated OrthoConfig guides and the
  pristine imports they are built from.
- [ortho-config/users-guide.md](ortho-config/users-guide.md): Configuration
  system guide and precedence reference, with its relative links rewritten for
  this repository. Generated by `make ortho-config-guides` from
  [ortho-config-users-guide.md](ortho-config-users-guide.md), a byte-for-byte
  import from <https://github.com/leynos/ortho-config> at tag `v0.12.0`. The
  upstream text's examples are not executed by
  `make test-documentation-contracts`, so a `tested-example` marker inside a
  vendored file records upstream's intent rather than a contract this
  repository enforces.
- [ortho-config/v0-9-0-migration-guide.md](ortho-config/v0-9-0-migration-guide.md):
  Migration guidance for the OrthoConfig v0.9.0 release. Generated from the
  pristine import
  [ortho-config-v0-9-0-migration-guide.md](ortho-config-v0-9-0-migration-guide.md),
  which carries a local adaptation and so differs from the upstream file.
- [ortho-config/v0-10-0-migration-guide.md](ortho-config/v0-10-0-migration-guide.md):
  Migration guidance for the OrthoConfig v0.10.0 release. Generated from the
  pristine import
  [ortho-config-v0-10-0-migration-guide.md](ortho-config-v0-10-0-migration-guide.md).
- [ortho-config/v0-11-0-migration-guide.md](ortho-config/v0-11-0-migration-guide.md):
  Migration guidance for the OrthoConfig v0.11.0 release. Generated from the
  pristine import
  [ortho-config-v0-11-0-migration-guide.md](ortho-config-v0-11-0-migration-guide.md).
- [ortho-config/v0-12-0-migration-guide.md](ortho-config/v0-12-0-migration-guide.md):
  Migration guidance for the OrthoConfig v0.12.0 release. Generated from the
  pristine import
  [ortho-config-v0-12-0-migration-guide.md](ortho-config-v0-12-0-migration-guide.md).
- [translators-guide.md](translators-guide.md): Localization workflow,
  translation guidance, the locale registry that owns the supported-tag list,
  and the fallback policy that keeps regional and script variants distinct.
- [localization-glossary.md](localization-glossary.md): Terminology source of
  truth for Netsuke product names, manifest concepts, and identifiers, with
  per-locale term mappings for every shipped locale.
- [localization-styleguide.md](localization-styleguide.md): House style for
  user-facing text and how voice, tone, register, and mechanics carry across
  Netsuke locales.

## Contributor guidance

- [developers-guide.md](developers-guide.md): Engineering workflow, quality
  gates, Lading release configuration, the build standard, testing strategy,
  and stdlib resolver-boundary conventions.
- [polonius.md](polonius.md): Polonius migration audit, borrow-centric API
  evolution log, and principled refusals.
- [documentation-style-guide.md](documentation-style-guide.md): Documentation
  conventions, roadmap-writing rules, and Markdown requirements.
- [scripting-standards.md](scripting-standards.md): Python scripting standards
  for repository automation scripts, covering the Cyclopts CLI pattern,
  `cuprum` command execution, `pathlib` usage, pytest coverage rules, and
  script-local input-parser ownership.
- [debugging/debugging-plan-2026-10-24-nested-cargo-timeout.md](debugging/debugging-plan-2026-10-24-nested-cargo-timeout.md):
  Falsification plan for a nested Cargo fixture timeout under shared compiler
  admission pressure.
- [execplans/](execplans/): Execution plans and implementation handoff notes.
  - [4-3-2-manifest-expansion-invariant-proptests.md](execplans/4-3-2-manifest-expansion-invariant-proptests.md):
    Proptest coverage for the manifest expansion invariants, the key-order
    defect its `C-2` clause fixed, and the mutation evidence behind each
    obligation.
  - [MiniJinja macro overlay spike](execplans/7-1-3-spike-mini-jinja-overlay-shadowing.md):
    Executable evidence for roadmap 7.1.3 macro substitution: per-record
    prelude rebinding, journalling wrappers, and spy passthrough.

## Testing and quality references

- [ci-performance/README.md](ci-performance/README.md): Attempt-scoped CI
  observations, missing evidence, and the cost and fidelity analysis protocol
  for issue #894.
- [CI speedup investigation](execplans/ci-test-speedups-investigation.md):
  Living evidence gates and independent candidate decisions before adoption.

- [behavioural-testing-in-rust-with-cucumber.md](behavioural-testing-in-rust-with-cucumber.md):
  Historical behavioural-testing background.
- [reliable-testing-in-rust-via-dependency-injection.md](reliable-testing-in-rust-via-dependency-injection.md):
  Dependency-injection testing patterns used by the project.
- [rstest-bdd-users-guide.md](rstest-bdd-users-guide.md): Current behavioural
  testing framework reference. Imported byte-for-byte from `leynos/rstest-bdd`
  tag `v0.6.0` at commit `72fb2263`; see
  [adopt-rstest-bdd-v0-6-0.md](execplans/adopt-rstest-bdd-v0-6-0.md) for the
  recorded checksums.
- [rstest-bdd-v0-5-0-migration-guide.md](rstest-bdd-v0-5-0-migration-guide.md):
  Migration notes for the previous `rstest-bdd` release.
- [rstest-bdd-v0-6-0-migration-guide.md](rstest-bdd-v0-6-0-migration-guide.md):
  Migration notes for the current `rstest-bdd` release. Imported byte-for-byte
  from `leynos/rstest-bdd` tag `v0.6.0` at commit `72fb2263`.
- [rstest-bdd-link-compatibility.md](rstest-bdd-link-compatibility.md): How the
  relative links inside the two imported `rstest-bdd` documents resolve in this
  repository, which upstream names change on import, and which upstream files
  are not carried locally.
- [v0-6-0-migration-guide.md](v0-6-0-migration-guide.md): Compatibility path
  for the upstream filename of the `rstest-bdd` 0.6.0 migration guide. It
  supplies the upstream name and the `#migrate-a-stateful-gpui-test` anchor,
  then forwards readers to the imported guide rather than restating it.
- [rust-doctest-dry-guide.md](rust-doctest-dry-guide.md): Doctest workflow and
  dry-run guidance.
- [rust-testing-with-rstest-fixtures.md](rust-testing-with-rstest-fixtures.md):
  `rstest` fixture patterns used in the repository.
- [whitaker-users-guide.md](whitaker-users-guide.md): Installing and
  configuring the Whitaker Dylint lint suite enforced by `make lint`.
- [snapshot-testing-in-netsuke-using-insta.md](snapshot-testing-in-netsuke-using-insta.md):
  Snapshot-testing strategy and examples.
- [test-isolation-with-ninja-env.md](test-isolation-with-ninja-env.md): Test
  isolation strategy for Ninja process interactions.
- [security-network-command-audit.md](security-network-command-audit.md):
  Security review of network and command-execution surfaces.

## Crate decomposition programme (proposed)

- [GIST roadmap](roadmap-crate-decomposition.md): Goals, hypotheses, dependency
  gates, bounded tasks, and evidence-led decisions for phases 30 to 34.
- [RFC 0030](rfcs/0030-build-performance-benchmark-extension.md): Representative
  edit/check/test benchmarks, cache isolation, resource budgets, and evidence.
- [RFC 0031](rfcs/0031-staged-crate-decomposition.md): Initial component ownership,
  staged extraction, compatibility, and package/test dependency obligations.
- [RFC 0032](rfcs/0032-localisation-crate-boundary.md): `netsuke-l10n`, upstream
  `ortho_l10n`, compatibility re-exports, and documentation IR coordination.
- [RFC 0033](rfcs/0033-component-test-support.md): General, component, and
  application fixture ownership with executable test-graph isolation checks.
- [RFC 0034](rfcs/0034-forthcoming-component-ownership.md): Compiler, linting,
  testing, parameters, execution, policy, resources, states, and artefacts.
- [RFC 0035](rfcs/0035-lading-backed-workspace-publication.md): Existing Lading
  extension, rstest-bdd prior art, shared CI adapters, and trusted publication.
- [ADR-048](adr-048-defer-core-microcrate-decomposition.md): Defer further core
  microcrates without deferring semantic hardening or the initial shared core.
- [ADR-049](adr-049-gate-command-schema-extraction.md): Consumer/evidence gates
  for command-schema extraction and host/target build-context obligations.
- [ADR-050](adr-050-shared-resource-identities-and-leases.md): Shared
  `netsuke-resource` identities and leases, independent of feature engines.
- [ADR-051](adr-051-keep-runner-as-application-orchestration.md): Initial runner
  placement, application requests, and the distinct structured executor.
- [ADR-052](adr-052-lockstep-component-release-and-api-policy.md): One component
  release train, public API obligations, and private fixture exclusions.
- [ADR-053](adr-053-separate-policy-findings-from-runtime-authority.md): Separate
  suppressible quality findings from mandatory runtime authority decisions.
- [ADR-054](adr-054-preserve-validated-operation-construction.md): Checked
  construction, private invariants, and persisted-plan authority revalidation.
