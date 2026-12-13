# Architectural decision record (ADR) 0021: Keep project fetch policy below the operator ceiling

## Status

Accepted 2026-09-02: keep project fetch policy below the operator ceiling, so
project configuration can never self-authorize network grants. Amended by
ADR-0021 (2026-10-16), ADR-0021 (2026-11-12), and ADR-0021 (2026-12-07) —
inline amendments recorded in [Amendments](#amendments). The decision and
consequences below record the original boundary.

## Date

2026-09-02

## Context and problem statement

Netsuke combines configuration from built-in defaults, system and user files,
the primary project `.netsuke.toml`, environment variables, and CLI options.
That ordinary precedence is suitable for presentation and build preferences,
but it is not a safe merge rule for network-policy grants. A project checkout
is less trusted than the operator who launches Netsuke. If generic scalar
precedence or vector append semantics are applied to fetch policy, a project
can turn off an operator's default-deny setting or add hosts and schemes to an
explicit allowlist.

The configuration-selection seam is owned by the CLI adapter, as recorded in
[ADR-0048](adr-0048-explicit-config-selection-outside-orthoconfig.md). The
network boundary also follows the least-authority principle recorded for
filesystem capabilities in
[ADR-0010](adr-0010-scope-the-glob-metadata-capability-to-the-literal-prefix.md):
the source of a value determines the authority it may exercise.

## Decision

The following decision and consequences record the original primary-only
boundary. The 2026-10-16 addendum below defines the current project-chain rule.

Treat only the primary project `.netsuke.toml` as a project policy request
before generic configuration merging. Discovery preserves primary-file
provenance and removes that layer's `fetch_default_deny`, `fetch_allow_scheme`,
`fetch_allow_host`, and `trust_project_fetch_policy` fields from the generic
layer, while retaining `fetch_block_host` there so blocks remain cumulative.

Without an operator opt-in, reconcile the captured request as follows:

- Project `fetch_default_deny = true` tightens the resolved operator policy.
- Project `fetch_default_deny = false` cannot weaken an operator default-deny
  setting.
- Project allow-scheme and allow-host entries are discarded.
- Block entries continue to accumulate across all layers, and a block wins over
  an allow.

An operator may explicitly set `trust_project_fetch_policy` from system or user
configuration, the `NETSUKE_TRUST_PROJECT_FETCH_POLICY` environment variable, or
`--trust-project-fetch-policy`. The operator value is selected using the
ordinary trusted-layer precedence. With that opt-in, project allow-scheme and
allow-host entries append to the operator values. A present project
`fetch_default_deny` value applies directly. No project layer can
self-authorize because its field is removed before merging.

Reconciliation is owned by the network-policy domain module. It accepts
domain-shaped operator and project requests, returns the reconciled policy and
bounded outcome counts, and has no tracing or metrics side effects. The CLI
adapter only converts configuration values at the seam and writes the result
back to its configuration object. The merge composition boundary emits one
bounded observer event after successful merge and reconciliation; the event
contains trust state, project-request presence, a fixed default-deny decision,
and requested, accepted, and ignored grant counts, never policy values or paths.

## Rationale

Capturing the primary project's request at discovery preserves provenance
without making generic scalar precedence or vector append semantics define the
security boundary. Keeping blocks in the ordinary merge makes their union
monotonic: a lower-trust project can add a restriction but cannot remove one.
Keeping grants out of the generic primary-project layer prevents accidental
authority transfer, while the explicit opt-in provides a clear choice for
operators who trust a checkout. Returning bounded outcome data lets the merge
observer explain the decision without exposing configuration content. The
original decision treated files loaded through `extends` as ordinary file
layers; the addendum below supersedes that rule for project-chain occurrences.

## Consequences

- The effective fetch policy is no longer defined by ordinary file precedence
  alone; its grant-bearing fields have an explicit trust-aware reconciliation
  step.
- Project configuration can make fetch access stricter by enabling
  default-deny or adding blocked hosts, but cannot grant new schemes or hosts
  by default.
- Operators who enable the opt-in accept project grants being appended and a
  project default-deny value being applied directly.
- The original decision quarantined only the exact primary project path; the
  2026-10-16 addendum below supersedes that boundary for the selected project
  chain.

## Alternatives considered

- **Exclude all project fetch fields.** Rejected because project default-deny
  and block entries are useful restrictions that can be safely monotonic.
- **Thread provenance through generic merging and intersect allowlists.**
  Rejected for this change because it would expand the merge model and require
  new policy-set operations without improving the explicit trust contract.
- **Merge once for operator values and once for project values.** Rejected
  because the cached discovery and merge pipeline is deliberately one-pass and
  a second pass would duplicate merge-side effects and telemetry.
- **Let the project set the opt-in.** Rejected because an untrusted source must
  not be able to grant itself authority.
- **Instrument reconciliation directly.** Rejected because the domain operation
  must remain a pure policy decision. The explicit merge-observer seam records
  bounded outcome data after successful reconciliation.

## Implementation references

- Discovery, provenance, and project-request capture:
  [`src/cli/discovery/layers/mod.rs`](../../src/cli/discovery/layers/mod.rs)
- Domain reconciliation:
  [`src/stdlib/network/policy/reconciliation/mod.rs`][reconciliation-module]
- Configuration composition and observer event:
  [`src/cli/merge.rs`](../../src/cli/merge.rs) and
  [`src/cli/merge/observability.rs`](../../src/cli/merge/observability.rs)
- Runtime policy evaluation:
  [`src/cli/policy/mod.rs`](../../src/cli/policy/mod.rs)
- User-facing policy guidance:
  [`users-guide.md`](../users-guide.md#configure-network-access)

## Related decisions

- [ADR-0048: Explicit config selection outside OrthoConfig][ADR-0048]
- [ADR-0010: Scope the glob metadata capability to the literal prefix][adr-0010]

[ADR-0048]: adr-0048-explicit-config-selection-outside-orthoconfig.md
[adr-0010]: adr-0010-scope-the-glob-metadata-capability-to-the-literal-prefix.md
[reconciliation-module]: ../../src/stdlib/network/policy/reconciliation/mod.rs

## Amendments

### Amendment (2026-10-16): Quarantine the project chain

Issue #845 extends the project request boundary from the primary project file
in the accepted decision above to every occurrence in its selected `extends`
chain. This amendment supersedes the primary-only boundary for current
implementations while preserving the original decision and its rationale as
history.

Discovery captures `fetch_default_deny`, `fetch_allow_scheme`, and
`fetch_allow_host` from each project-chain occurrence before generic merging.
It removes those fields and `trust_project_fetch_policy` from each project
occurrence, while retaining `fetch_block_host` so blocks remain cumulative. A
file reached through both an operator root and the project root retains two
occurrences with their respective authority.

Project requests are combined dependency-first: scheme and host grants append
in that order, and the last present `fetch_default_deny` value wins, with the
primary file last. Only operator-controlled configuration can enable project
grants; no project-chain occurrence can self-authorize. Without operator trust,
project grants are ignored, `true` can tighten default-deny, and `false` cannot
weaken an existing restriction.

### Amendment (2026-11-12): Reject blocklist reset values before merging

Issue #995 closed a residual gap in the boundary above. A project-chain
`fetch_block_host` value that was not an array could reach the generic
configuration merger. The `ortho_config` 0.10.0 pipeline converts a non-finite
TOML float to JSON `null`, because `serde_json` cannot represent `NaN` or
infinity, and its append merge treats a `null` collection value as a reset. A
project layer supplying `nan`, `inf`, `-inf`, `null`, or a scalar could
therefore clear operator block entries. That contradicts the promise that
project blocklists only add restrictions.

Discovery now validates `fetch_block_host` as an array of host patterns for
each occurrence with project scope, and validates `env_block_var` as an array
of strings for each environment-chain occurrence, before generic merging. A
malformed value records an `OrthoError::Validation` naming the field. Any
discovery error keeps every discovered file layer out of the merge, so the
boundary fails closed instead of dropping only the offending layer. Validation
neither rewrites nor removes the value; valid arrays, including `[]`, remain
cumulative restrictions.

Validation is independent of operator trust and of the occurrence's position in
the chain: it applies to a selected project primary and to every automatically
discovered occurrence, while operator-authority occurrences keep their existing
semantics. The reset behaviour was confirmed against the published
`ortho_config` 0.10.0, `figment` 0.10.19, and `serde_json` 1.0.154 sources, but
the validation depends on none of those internals: it rejects the malformed
input shape before it can be interpreted as a reset. End-to-end coverage runs
only on Unix, because the configuration-discovery integration harness injects
XDG environment variables.

### Amendment (2026-12-07): Fix authority at root selection

Issue #985 identified that authority could be reconstructed from a mutable
filesystem alias after a configuration chain had loaded. The project
`.netsuke.toml` path can be replaced by a lower-trust writer between the
project-key observation and the post-load comparison. When that happened, an
occurrence loaded through the project path no longer matched the key, and the
unmatched branch assigned it operator scope, letting its fetch grants bypass
this boundary.

Discovery now records a root's authority before its chain loads and carries it
with every loaded occurrence. A candidate whose absolute lexical spelling is
the project configuration path keeps project scope even when it resolves
elsewhere. Resolution may withhold authority from a candidate but never grant
it after the fact. A root whose identity cannot be established is kept in
project scope as well, so its fetch request is quarantined rather than
promoted. An explicit selector that spells the project path is project-scoped
for the same reason. An unrelated explicit chain keeps the operator scope the
original decision gives it. The selection-time rule is described in the design
document and enforced by `ProjectIdentity::classify_root`.
