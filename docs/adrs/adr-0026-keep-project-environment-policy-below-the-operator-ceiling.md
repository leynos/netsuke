# Architectural decision record (ADR) 0026: Keep project environment policy below the operator ceiling

## Status

Accepted 2026-09-17: keep project environment-grant policy below the operator
ceiling, so a project manifest cannot self-authorize reading operator-held
variables. Amended by ADR-0026 (2026-12-07) — an inline amendment recorded in
[Amendments](#amendments).

## Date

2026-09-17

## Context and problem statement

The Jinja `env()` helper lets a manifest read process environment variables
while Netsuke renders it. That is useful — a manifest can select a profile or a
registry from its environment — but it is an unrestricted ingress path for
whatever the process holds, including credentials and CI tokens. A manifest
authored by whoever owns the checkout decides which names to request, and the
process holds values the operator owns.

The fetch boundary solved the same shape of problem in
[ADR-0021](adr-0021-keep-project-fetch-policy-below-the-operator-ceiling.md):
netsuke combines configuration from built-in defaults, system and user files,
the primary project `.netsuke.toml`, environment variables, and CLI options,
and that ordinary precedence is suitable for presentation and build preferences
but is not a safe merge rule for *grants*. A project checkout is less trusted
than the operator who launches Netsuke. Applying generic file precedence and
vector append semantics to an environment allowlist would let a project grant
itself access to any inherited variable, which is precisely the authority the
boundary needs to withhold.

Environment access needs the same trust-aware treatment as fetch policy, with
one deliberate difference. There is no operator opt-in here equivalent to
`trust_project_fetch_policy`: unlike a narrower network grant, widening
environment access has no operator-side legitimate use, so the decision is
unconditional.

## Decision

Add `manifest::EnvAccessPolicy`, an exact-name allow and block policy for the
manifest `env()` port. Adopt it as the sole manifest environment grant surface,
and treat only the primary project `.netsuke.toml` as a project policy request
before generic configuration merging.

The policy itself:

- An empty allowlist is permissive, preserving existing default-allow
  behaviour for every manifest that configures nothing.
- Once at least one effective `env_allow_var` entry exists, the allowlist is
  active and any name outside it is denied.
- `env_block_var` entries deny only their exact names while no allowlist is
  active, and always override a matching allow entry. A block is therefore
  monotonic: adding one can only restrict.
- Matching is exact. There is no glob or pattern support, so the policy can be
  reviewed by inspection and cannot drift with pattern semantics.
- Names are compared using the host environment's lookup semantics —
  case-sensitive on other platforms and case-insensitive on Windows — because
  the policy must not be looser than the lookup it guards. A case-insensitive
  lookup with case-sensitive policy matching would expose exactly the value an
  operator blocked.

Trust handling for the *grants*, following ADR-0021's reconciliation shape:

- Discovery preserves primary-file provenance and removes that layer's
  `env_allow_var` field from the generic layer, so project allow entries cannot
  widen the operator's effective allowlist or activate default-deny.
- Project `env_block_var` entries stay in the ordinary merge and remain
  cumulative, so a lower-trust project can add a restriction but cannot remove
  one.
- Files loaded through `extends` remain ordinary file layers by design. Only
  the exact primary project path is quarantined.

### Addendum: preserve project-chain provenance (2026-10-11)

Issue #844 corrected an escape in the original implementation. Discovery had
marked only the primary `.netsuke.toml` as project-scoped, so an inherited
checkout-controlled file was treated as an operator layer and its appended
`env_allow_var` entries survived quarantine.

The environment grant rule now follows each occurrence reached through an
automatically discovered project root. The chain-wide `project_chain` marker
causes allow entries from the primary file and each ancestor to be validated
and removed before generic merging. The marker does not classify a physical
file globally: if an operator root and a project root both reach the same file,
the operator occurrence retains its grants and the project occurrence loses
them. An explicitly selected chain keeps operator authority for its ancestors.
This addendum changes only environment grants. Its description of fetch-policy
quarantine records the policy on 2026-10-11; the 2026-10-16 addendum below
supersedes that fetch boundary without changing the environment-grant rule.

### Addendum: align fetch-policy quarantine with ADR-0021 (2026-10-16)

Issue #845 extends fetch-policy provenance from the primary project file to
each occurrence reached through the automatically discovered project root's
`extends` chain. A file reached from both an operator root and the project root
retains separate occurrences with their respective authority. An explicitly
selected chain remains operator-scoped unless its selected primary resolves to
the project's `.netsuke.toml`; in that case, occurrences through that file are
project-scoped and later occurrences retain operator authority.

The project-chain occurrences cannot contribute fetch grants or enable
`trust_project_fetch_policy` through generic configuration merging. Their
`fetch_block_host` entries remain cumulative. Only operator-controlled
configuration can authorize project grants, as described in the current
fetch-policy boundary in
[ADR-0021](adr-0021-keep-project-fetch-policy-below-the-operator-ceiling.md).
This addendum changes fetch-policy provenance only; environment allow and block
rules continue to follow the environment-specific decision above.

Enforcement belongs at the registered `env()` call boundary, not at the reader.
The registered closure delegates to `env_var_with`, which evaluates the
requested name before invoking `manifest::EnvReader`, so a denied lookup cannot
obtain a process value at all. A denial returns one fixed, localized diagnostic
and emits only a bounded `failure_kind="blocked"` trace field; neither the
requested name nor its value appears in the diagnostic or the trace.

### Addendum: reject blocklist reset values before merging (2026-11-12)

Issue #995 found the same reset hazard in the environment boundary that
[ADR-0021](adr-0021-keep-project-fetch-policy-below-the-operator-ceiling.md)'s
2026-11-12 addendum records for fetch policy. A project-chain `env_block_var`
value that was not an array could reach the generic configuration merger. The
`ortho_config` 0.10.0 pipeline converts a non-finite TOML float to JSON `null`,
and its append merge treats a `null` collection value as a reset, so a project
layer supplying `nan`, `inf`, or `-inf` could clear an operator block entry and
let `env()` read a denied variable.

Discovery now validates `env_block_var` as an array of strings for every
occurrence that is project-scoped or belongs to an automatically discovered
project chain, before generic merging. A malformed value records an
`OrthoError::Validation` naming the field. Any discovery error keeps every
discovered file layer out of the merge, so the boundary fails closed, and the
value is neither rewritten nor removed. Valid arrays, including `[]`, remain
cumulative restrictions. Operator-authority occurrences keep their existing
semantics.

The chain marker rather than the physical path decides where validation
applies, matching the environment-grant rule above: a file reached through both
an operator root and a project root is validated only for its project
occurrence. The reset behaviour was confirmed against the published
`ortho_config` 0.10.0, `figment` 0.10.19, and `serde_json` 1.0.154 sources, but
the validation depends on none of those internals. End-to-end coverage runs
only on Unix, because the discovery harness injects XDG environment variables.

The violation is a domain-shaped error. `EnvPolicyViolation::Blocked` carries
no localization payload, so `EnvAccessPolicy` stays evaluable without the
localization framework; the manifest adapter renders the operator-facing text
at the boundary where environment diagnostics are already localized.

## Rationale

Evaluating the policy before the reader runs is what makes the boundary
meaningful. A check performed on the returned value would already have read the
secret into the process, and would leave the value reachable from a diagnostic,
a trace, or a panic. Checking the name first keeps the denied value out of
Netsuke entirely, which is why the deny-path tests assert reader non-invocation
rather than only a message.

Keeping diagnostics name-free and value-free avoids turning the refusal into a
disclosure of its own. An error that echoed the requested name would confirm
which credentials exist in the environment, which is the same class of leak as
returning the value.

Exact matching and the empty-allowlist default keep the change compatible.
Netsuke ships with no allowlist configured, so existing manifests behave
exactly as before, and a policy that has been configured can be read off the
file that configured it.

Mirroring ADR-0021's quarantine rather than inventing a second trust model
keeps one reconciliation concept in the codebase, and keeps the reasoning that
"a lower-trust layer may restrict but not widen" uniform across policy surfaces.

## Consequences

- Manifest environment access is no longer governed by the manifest alone; the
  operator can bound it, and a primary project cannot widen its own bound.
- Operators gain an exact, inspectable allow and block surface through the
  ordinary configuration layers, `NETSUKE_` environment variables, and CLI
  flags.
- Every manifest that configures no list keeps default-allow behaviour, so the
  change is opt-in for tightening and adds no migration burden.
- Permitted values still reach the rendered manifest. The policy reduces secret
  ingress; it does not make rendered manifest content safe to log, and existing
  output and logging discipline still applies.
- A future pattern or prefix matching feature would weaken the inspectability
  property the exact-match rule provides, and would need its own decision.

## Alternatives considered

- **Filter the value after the reader returns.** Rejected because the process
  has already read the secret, and the value remains reachable from any
  diagnostic or trace that formats the read path.
- **Add an operator opt-in analogous to `trust_project_fetch_policy`.**
  Rejected because there is no operator use case for letting an untrusted
  checkout widen access to inherited environment variables. The fetch opt-in
  exists because project network grants are legitimately useful; environment
  grants of that kind are not.
- **Apply glob or prefix matching.** Rejected for this change because it makes
  the effective policy depend on pattern semantics a reviewer must simulate,
  and because exact names are sufficient for the credential-ingress cases the
  policy targets.
- **Let the manifest carry its own environment grants.** Rejected because the
  manifest is the untrusted requester; a grant that travels with the request is
  not a control.
- **Match case-sensitively on every platform.** Rejected because Windows
  resolves environment names case-insensitively, so a case-sensitive policy
  would leave a bypass on exactly the platform where the mismatch is invisible
  in testing.
- **Quarantine project block entries alongside allows.** Rejected because
  blocks only restrict. Removing them would discard a restriction the project
  can legitimately contribute.

## Implementation references

- Policy domain type:
  [`src/manifest/access_policy/mod.rs`](../../src/manifest/access_policy/mod.rs)
- Enforcement at the `env()` registration boundary and the localized
  diagnostic: [`src/manifest/env/reader.rs`](../../src/manifest/env/reader.rs)
- Project-request capture and quarantine:
  [`src/cli/discovery/project_policy.rs`](../../src/cli/discovery/project_policy.rs)
- Configuration composition into the policy:
  [`src/cli/policy/mod.rs`](../../src/cli/policy/mod.rs)
- Loader plumbing:
  [`src/manifest/path_loaders.rs`](../../src/manifest/path_loaders.rs) and
  [`src/manifest/query.rs`](../../src/manifest/query.rs)
- Deny-path and diagnostic coverage:
  [`tests/manifest_env_tests.rs`](../../tests/manifest_env_tests.rs)
- User-facing policy guidance:
  [`users-guide.md`](../users-guide.md#control-manifest-environment-access)

## Related decisions

- [ADR-0048: Explicit config selection outside OrthoConfig][ADR-0048]
- [ADR-0008: Environment seam taxonomy][adr-0008]
- [ADR-0021: Keep project fetch policy below the operator ceiling][adr-0021]

[ADR-0048]: adr-0048-explicit-config-selection-outside-orthoconfig.md
[adr-0008]: adr-0008-environment-seam-taxonomy.md
[adr-0021]: adr-0021-keep-project-fetch-policy-below-the-operator-ceiling.md

## Amendments

### Amendment (2026-12-07): Fix authority at root selection

Issue #985 identified a residual environment-grant bypass in the boundary
above. Discovery classified a chain's authority after the chain had loaded and
reconstructed each occurrence's identity from a fresh filesystem observation.
The project `.netsuke.toml` path is a mutable alias, so a lower-trust writer
could change its target between observations. The loaded occurrence then no
longer matched the project key and was assigned operator scope, which left its
`env_allow_var` grants unquarantined even while `shells` remained untrusted.

Authority is now fixed when the root is selected. `ProjectIdentity` resolves a
candidate once, before its chain loads, and a candidate whose absolute lexical
spelling is the project configuration path is project scope regardless of where
that path currently resolves. An unresolved root is project scope as well:
`env_allow_var` is removed, the fetch request is quarantined, and executable
authority stays withheld. `FileScope::Operator` with `RootAuthority::Untrusted`
remains reserved for an explicit chain that is provably unrelated to the
project file. A later path comparison may withhold authority, but it may not
restore operator grants to an occurrence whose root was not trusted when it was
selected. The project fetch boundary in [ADR-0021][adr-0021] carries the
matching amendment.
