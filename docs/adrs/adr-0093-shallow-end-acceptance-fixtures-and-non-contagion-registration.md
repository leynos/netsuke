# Architectural decision record (ADR) 0093: Shallow-end acceptance fixtures and non-contagion registration

## Status

Accepted on 2026-12-19. Amends
[ADR-0076](adr-0076-progressive-enhancement-contract-boundaries.md)'s "Shallow
end and persisted formats" section.

The shallow end — the minimal manifest a newcomer needs — becomes a frozen,
observed acceptance corpus with a per-feature non-contagion catalogue, and
every schema feature the registry admits must register a catalogue case.

## Date

2026-12-19

## Context and problem statement

RFC 0025's hypothesis is that optional semantic declarations can add guarantees
without increasing the prerequisites or vocabulary of a first build. ADR-0076
accepted that hypothesis as a contract, stated that "the unchanged hello-world
fixture remains the acceptance baseline" and that "its fixtures belong to
roadmap item 20.1.2", and placed state records in a namespace separate from
dyndep sidecars.

Before roadmap item 20.1.2 that promise was asserted rather than demonstrated.
The first-build manifest appeared in three documents, and the tests exercising
it checked only the exit status and the content of `hello.txt`. No test
observed what Netsuke actually started, what it wrote outside the declared
output, whether it touched the network, or whether opting one node into a
feature left its neighbours untouched. A later feature could therefore have
made advanced syntax "contagious" — requiring declarations on unrelated nodes —
without any test turning red.

The problem this ADR settles: what the shallow end's acceptance fixtures are,
how they stay honest as the documentation and the schema evolve, and how the
"progressive enhancement, never contagion" goal is enforced as new features
land.

## Decision drivers

- **The baseline must not drift silently.** Deriving fixtures from the
  documentation at test time would let a documentation rewrite become the new
  baseline unnoticed. A frozen file plus an equality check forces any drift to
  fail loudly and become an explicit compatibility decision.
- **Observed behaviour, not apparent similarity.** RFC 0025 section 9 requires
  comparing "observed child arguments and filesystem effects", and asserting
  that an unrelated invocation "starts no probes and creates no state records".
  An exit status and one output file cannot carry that evidence.
- **The rule must bind future features.** Phases 21 to 25 add `inputs`,
  `contention`, `states`, `artefacts`, and a maturity matrix. A registration
  rule enforced by a test is the only way each admission is held to the same
  non-contagion obligation.
- **Policy stays out of the harness.** The observation adapters report; the test
  crates hold the permitted sets. Mixing them would make the harness's
  "permitted paths" a moving target as features land.

## Decision outcome / proposed direction

### Frozen corpus

The shallow-end corpus is committed under `tests/data/shallow_end/`, one
directory per fixture:

- `quickstart-hello` — quickstart Step 2, the RFC 0025 section 2 block. It stays
  byte-identical to four sources: the RFC block, the `docs/quickstart.md` Step
  2 fence, the README first-build fence, and the users' guide first-build fence.
- `quickstart-vars` — quickstart Step 4, which uses ordinary variables.
- `three-command` — a small project with `vars`, list-of-mappings `targets` and
  `actions`, an aggregate action, and `defaults`.
- `mixed-aggregate` — `three-command` with one per-node opt-in (`console: true`)
  on one target.

A provenance test compares the quickstart fixtures byte for byte with every
publishing source. Never edit a frozen fixture to make a test pass; a drift is
a compatibility decision, not a test fix.

### Two observation tiers

The acceptance suite observes a real `netsuke` and a real Ninja in two tiers,
run separately:

- **Portable tier** (every Unix host): a recording Ninja shim, installed as
  `NETSUKE_NINJA`, records Netsuke's Ninja argv, the working directory, the
  witness environment variable, a copy of the generated build file, and the
  commands the real Ninja plans. It then `exec`s the real Ninja with the
  original argv, so the build still runs for real.
- **Trace tier** (Linux): the real Ninja is used directly and `strace` wraps the
  `netsuke` binary, recording every `execve`, every path call, and every
  network call of the whole process tree. This tier is what shows a program
  started by absolute path, a write to a path later deleted, or a connection
  attempt.

Whole-tree snapshots before and after each run, plus a proxy tripwire, complete
the observation: the run's filesystem effect is the delta of every observed
tree, and its network effect is "no request reached the tripwire and no
Internet-family address was traced".

ADR-0084 lowers an executable `actions` entry to a hidden output under
`.netsuke/phony`, so Ninja creates the `.netsuke` and `.netsuke/phony` parent
directories for a fixture that declares an executable action. Those two empty
directories are permitted scaffolding, not generated runtime state. The
acceptance assertion permits them only for cases with an executable action and
still rejects any file beneath `.netsuke`, including `.netsuke/phony/force` and
any hidden output.

The trace closure also permits a write-intent `mkdir` that creates an ancestor
of the coverage profile directory Cargo supplied through `LLVM_PROFILE_FILE`,
because the coverage runtime creates missing parents before writing its
profile. Every other write outside the permitted roots remains a failure.

### Process closure

The process set is defined by parent: Netsuke's direct children are exactly one
Ninja; Ninja's direct children are the recipe shells it runs, with byte-equal
command strings; descendants of a recipe shell are recipe work, recorded but
not counted as probes. A per-fixture utility allowlist exposes only the host
programs a recipe legitimately calls.

### Non-contagion catalogue and registration rule

A non-contagion test crate enumerates every per-node opt-in on every node of
two bases — the `three-command` corpus manifest and an in-process `shared-rule`
base where targets share a lowered action — and asserts four things for each
case: the annotated manifest loads; every node not opted in keeps its
whole-edge projection with its action resolved; every opted-in node changes;
and the generated Ninja text is equal outside the opted-in node's edge and
rule, apart from the case's declared global effects (Ninja header lines and
generated runtime state paths). An executable `actions` entry lowers under
ADR-0084 to a hidden output statement plus a `phony` alias; both belong to the
opted-in node and are excluded together. A `proptest` covers multi-feature
subsets the enumeration does not reach, and a seeded fault proves the
comparator rejects a neighbour whose shared action changed.

Every schema-registry feature whose status becomes `admitted` or `released`
must have a catalogue case, or an explicit exemption with a reason, **and** an
end-to-end unrelated-invocation case: build an unrelated target from a mixed
project and show the observation equals the same invocation on the plain
project. A registration test parses the registry and enforces this, so an
admitted feature without a case fails the suite.

Removing or weakening a case needs an explicit compatibility decision. This
binds phases 21 to 25: each admission task (21.1.2, 22.1.1, 23.1.1, 24.1.1,
25.3.1) registers its own catalogue case.

### Per-node incompatibility is not contagion

`console: true` and a future contention class both place an edge in a Ninja
pool. A single node declaring both is a per-node incompatibility, resolved on
that node, not a requirement imposed on unrelated nodes. ADR-0080's owner
settles the combination; this ADR records that the combination is not contagion.

## Goals and non-goals

Goals:

- Demonstrate the shallow end's claim — Netsuke and Ninja, no other
  prerequisite, no undeclared write, no network access — as observed evidence.
- Freeze the baseline so documentation and schema drift fails loudly.
- Enforce non-contagion for every admitted feature through the catalogue.

Non-goals:

- Changing production behaviour, public command-line grammar, configuration, or
  the JSON envelope. The work adds observation, not logic.
- Implementing or reserving any RFC 0021 to 0025 syntax. The schema registry is
  read, never edited.
- Snapshotting host-dependent recipe text. Execution tests are `#[cfg(unix)]`,
  and the in-process projection never snapshots.

## Migration plan

1. Freeze the corpus and enforce provenance.
2. Split the ambient filesystem boundary and promote the syscall-trace reader so
   both the Kani boundary test and the new suite share one reader.
3. Add the observation harness under `test_support::shallow_end`.
4. Add the acceptance suite, its BDD feature, and the CI tracer wiring.
5. Add the non-contagion enumeration, mixed aggregate, and registration test.
6. Record this ADR, amend ADR-0076, and tick roadmap item 20.1.2.

## Known risks and limitations

- Coverage instrumentation in CI writes `*.profraw` files from the child
  process. The harness forwards `LLVM_PROFILE_FILE` with its directory outside
  every observed tree, and the trace tier declares that directory as an
  allowance, rather than filtering `*.profraw` by name, which would also hide a
  real stray write that happened to match.
- Ninja's `[1/1] …` status line on standard output varies with the Ninja
  release. The snapshot normalizes only Ninja's line; Netsuke's own lines stay
  exact.
- The trace tier depends on `strace` attaching on the runner. CI installs it and
  sets `NETSUKE_REQUIRE_STRACE`, so an absent or non-attaching tracer fails the
  lane rather than skipping.
- The non-contagion property is checked by construction — every assignment of
  one opt-in per node, over two bases — plus a property test, not a proof. A
  future feature that introduces a pure locality kernel may add a proof; the
  catalogue case remains required alongside any proof.

## Architectural rationale

The decision keeps the harness an adapter and the policy a test-crate concern,
matching the hexagonal boundary the rest of the repository uses. It extends
ADR-0076 rather than replacing it, because the shallow-end contract and the
persisted-format separation are unchanged; this ADR supplies the fixtures and
the enforcement that ADR-0076 deferred to roadmap item 20.1.2.

Frozen fixtures plus equality checks, and a catalogue plus a registry-parsing
registration test, together make the "no widening of the first build" promise a
property the repository enforces rather than a claim it repeats.
