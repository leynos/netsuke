# Architectural decision record (ADR) 0089: Select one executable rule and reject delegation during lowering

## Status

Accepted. 2026-11-30. Approved with ExecPlan
`docs/execplans/26-1-2-recipe-and-declaration-characterization-fixtures.md`,
whose `EP-M1` policy text is reproduced verbatim in `Decision`. An entry that
selects a rule through `rule:` selects exactly one rule; a selected rule whose
own recipe is `rule:` is a lowering error rather than a silently unresolved
reference; and duplicate declarations settle as last-wins, whole declaration.
The decision binds phases 26 and 27 of the
[hexagonal hardening roadmap](../roadmap-hexagonal-hardening.md) and is
implemented by roadmap task 26.2.2. It changes no released behaviour that ever
produced a build: delegation has never emitted, as `Motivating evidence`
records.

## Date

2026-11-30.

## Context and problem statement

RFC 0026 requires the representation refactor of phase 26 to *settle* rule
selection and declaration precedence before it changes the internal recipe
representation, and forbids changing either precedence or selection semantics
incidentally during that refactor. ADR-0035 makes the same settlement the entry
condition for its migration. Neither record states what the settled answer is.

Two behaviours need one. First, **delegation**: a rule whose own recipe is
`rule:` naming another rule. Lowering passes such a recipe through unresolved,
so the resulting action carries `Recipe::Rule`. The Ninja backend cannot
express it — a Ninja rule cannot invoke another rule — and rejects it while
emitting: `NamedAction::reject_rule_recipe` panics with
`rules do not reference other rules` when debug assertions are enabled, and
otherwise returns `NinjaGenError::UnsafeNinjaValue`. Second, **duplicate rule
names**: several rules declared under one name. `process_rules` inserts every
declaration into a map keyed by name, so the last declaration wins, but nothing
states that this is the contract, and three linter rules disagree about which
declaration they follow.

Both questions have to be answered *now*, before 26.2.1 changes the recipe
representation and 26.2.2 rewrites lowering, because a representation that can
hold an unresolved `Rule` recipe is a representation in which the backend is
allowed to panic. The task is a two-sided one: characterize what lowering does
today, and state separately what it must do.

## Decision drivers

- A successful lowering must contain no state that emission is guaranteed to
  reject. ADR-0035 requires that malformed input yields a typed failure rather
  than a backend panic.
- The typed failure must be reachable from the manifest, consistent in debug
  and release, and identical in both so that continuous integration cannot pass
  on one profile and fail on another.
- The settlement must not break a build that works today. Manifests that
  currently build must keep building, whatever their textual oddities.
- The diagnostic must be bounded: a selector naming thousands of names must not
  produce an unbounded error.
- The rule must be expressible as one variant of one public error enum, which
  is what makes it testable and what makes the change reviewable.
- Precedence must be stated so that linter rules, graph rendering, and lowering
  can be held to the same answer rather than three.
- Behaviour outside this decision — placeholder semantics, empty commands,
  `defaults` resolution, output-path aliasing — must not change as a side
  effect. Those belong to their own owners, named under `Non-goals`.

## Requirements

RFC 0026 and ADR-0035 impose:

- `REQ-POLICY`: unsupported delegation has a reviewed typed-error policy, and
  declaration precedence is settled.
- `REQ-DEFER`: disputed placeholder semantics defer to their existing owner
  rather than changing incidentally.
- `REQ-DISTINGUISH`: observed behaviour and intended behaviour are recorded
  separately, so that a later reader can tell a preserved behaviour from a
  deliberate correction.

The compatibility obligations the project already records are the inventory's
`CO-1` (a passing `check` must not silently start failing), `CO-4` (graph
output formats), `CO-5` (structured failure output), and `CO-13` (a public
exhaustive error enum). `Compatibility consequences` accepts each by name.

## Decision

The policies below are binding. Each is a level-three heading whose first token
is its stable identifier, so that the characterization ledger can cite it by
name and a contract test can compare the two sets.

### POL-SELECTION

An entry that uses `rule:` selects exactly one rule. No name is `EmptyRule`.
Two or more names, repeated or not, is `MultipleRules` with the names sorted.
One undeclared name is `RuleNotFound`. Names compare exactly: an empty or blank
name is an ordinary name, selectors are rendered, and rule names are not. The
selected rule's description, if any, is the action's description; an entry's
own description is never used for it.

### POL-DELEGATION

Selecting a rule whose recipe is `rule:` is
`IrGenError::RuleDelegationUnsupported { target_name, rule_name, message }`.
`target_name` is the entry's first output, as for its sibling variants.
`rule_name` is the selected rule. Delegate names are neither inspected nor
reported, which keeps the diagnostic bounded. The error is raised for an entry
after its duplicate-output check and after `EmptyRule`, `MultipleRules`, and
`RuleNotFound`; before its interpolation, hashing, and insertion; and before
any later entry or cycle detection. It is identical in debug and release builds.

### POL-UNSELECTED

A rule that no lowered entry selects is not lowered and cannot cause a lowering
error. It must still have a recipe and still render. An entry that loading
removes, or that `help targets` discards as conditional, is not lowered;
`check` lowers entries whose `when` query loading cannot evaluate.

### POL-RULE-PRECEDENCE

Of several rules with one name, the last declared is the rule, wholly: recipe
and description come from that declaration. Every declaration must load.
Consumers that resolve rule names should agree with lowering;
`undeclared-target-input` does not today, and 26.2.2 makes that path
unreachable from a lowered manifest.

### POL-OUTPUTS

An output belongs to one entry. Outputs compare by path components, across
actions and targets and within an entry. `DuplicateOutput` names the colliding
outputs, sorted, as spelled by the entry visited later.

### POL-ERROR-ORDER

Lowering visits actions, then targets, each in declaration order, and reports
the first failure. Within an entry the order is duplicate output, selection,
delegation, interpolation. Cycles are reported only if every entry lowered.

### POL-CYCLES

A cycle through `sources`, `deps`, or `order_only_deps` is
`CircularDependency`, reported as a closed path that starts at its smallest
member. Dependency-only entries participate.

### POL-NON-RULE-REFERENCES

A dependency that no entry produces is an external file. Lowering does not
resolve `defaults`.

### POL-DEPENDENCY-ONLY

An entry with no recipe is dependency-only if and only if its rendered `deps`
are non-blank; otherwise loading fails. It has no executable command and no
progress label. A rule is never dependency-only. Its present encoding as an
empty command is an implementation detail that 26.2.1 replaces without changing
behaviour.

### POL-RECIPE-FORMS

At most one of `command`, `script`, and `rule`. A null value is an absent one.
A scalar command and a one-element command list are distinct recipes.
`command_isolation` requires a command list when `isolated` and a command when
present.

## Rationale

`POL-DELEGATION` rejects on selection during lowering (option A of the
ExecPlan's `D-1`) rather than resolving the delegate list with cycle detection
(option B), rejecting every delegating rule at load (option C), or keeping the
backend rejection with a better message (option D).

Option A wins on four grounds. **It never looks inside the delegate list**, so
missing, self-referential, cyclic, plural, empty, and blank delegates share one
answer and no traversal exists that could fail to terminate. **Delegation has
never built**: the first Ninja generator already contained the rejection, so
rejecting it during lowering breaks no `build`, `generate`, or `clean` that
ever succeeded. **No demand is recorded**: neither the users' guide's
quickstart nor any example manifest uses delegation to build something. **It is
monotonic**: A can be relaxed to B later without breaking anything, whereas C
is a breaking change, and D leaves an unresolved state in successful lowering,
contrary to ADR-0035.

Option B's case is real and recorded: the users' guide lists "`rule`: the name
of another rule to use" under its rules-and-recipes contract, the `Rule` type's
documentation says a rule may delegate, and three linter modules follow
delegation. But it needs decisions nobody has made — which description is
authoritative in a chain, what a plural delegate list means, how an isolating
delegate combines with the caller's isolation — and it creates termination and
acyclicity obligations on the resolver. None of that evidence justifies taking
on those obligations for a feature that has never worked. The contrary
documentation is treated as a defect and corrected in the same change.

`POL-RULE-PRECEDENCE` settles last-wins rather than leaving it unstated. RFC
0026 forbids changing precedence during the refactor, so the refactor needs an
answer, and last-wins is what every lowering consumer already does. The
contrary evidence is recorded rather than hidden: `Rule::name` is documented as
a "Unique identifier", Ninja rejects a duplicate rule, and `just` rejects
duplicate recipes by default. An uncomposed manifest may still accept them —
that is the separate question issue #1231 owns — but a manifest that does
accept them must behave predictably, and "the last declaration is the rule" is
the smallest statement that is true of today's code.

The shape of `POL-DELEGATION` follows from a set of lemmas stated with the
characterization suite and evidenced there:

- `L-REFINE`: an operational fold that visits entries once and stops at the
  first failure or selected delegation equals the closed-form specification.
  This is the correspondence between the policy and the shape 26.2.2 will
  implement.
- `L-ERASE`: replacing every selected delegating body with a fresh command
  preserves success or failure, the error payload, and the edge shape of
  today's lowering. It shows that today's lowering never looks past the
  selected rule, which is why option A's answer is total.
- `L-NO-DEREFERENCE`: the intended outcome depends on a selected delegating
  rule only through its being a delegation, not on which names it lists. This
  is why the diagnostic omits delegate names.
- `L-NEVER-BUILT`: whenever the intended outcome differs from the observed
  one, no Ninja text is produced from that manifest today. It is what makes the
  compatibility exception bounded.

Taken together they say: the change reclassifies an error that already existed
into a typed one, and moves it earlier, without altering which manifests
produce a build file.

## Non-goals

- Placeholders and shell text are governed by
  [ADR-0027](adr-0027-command-placeholder-contract.md) as amended by
  [ADR-0034](adr-0034-preserve-script-in-and-out-as-shell-variables.md). RFC
  0036 covers shell-text admission and is not their owner. No corpus manifest
  in the characterization suite contains placeholder or shell-dialect text, and
  a contract test enforces that.
- Output path normalization: leading `./` and interior `..` aliases are issue
  #1232.
- Empty and blank scalar commands are issue #1233.
- `defaults` resolution is issue #1234.
- Whether an uncomposed manifest should *reject* duplicate rule names is issue
  #1231. This record settles what happens when it does not.

## Consequences

Positive:

- A successful lowering contains no `Recipe::Rule` action reachable from a
  manifest, so the backend rejection becomes unreachable from manifest input
  and 26.2.1 may remove the representation that carries it.
- The failure is typed, public, inspectable, and identical across profiles.
- Selection, precedence, and error order are one statement each, which linter
  rules, graph output, and lowering can be held to.

Negative and accepted:

- `graph`, `help targets`, and `check` stop accepting a manifest that selects a
  delegating rule. A `check` that passes today in continuous integration can
  start failing. This is a deliberate, bounded exception to `CO-1`, named in
  `Compatibility consequences`.
- `IrGenError` gains a variant. It is a public exhaustive enum, so this is a
  **Breaking** changelog entry under `CO-13`.
- Delegation becomes a diagnosed mistake rather than an unresolved state, so a
  user who believed the users' guide's delegation sentence now gets an error
  instead of a backend panic. The guide is corrected in the same change.

## Compatibility consequences

Accepted by name, matching the inventory:

- `CO-1`: `graph`, `help targets` (with and without `--edges`), and `check` stop
  accepting a manifest that selects a delegating rule, so a passing `check` in
  continuous integration can start failing. `check` also rejects one whose
  selecting entry has a `when` that query loading cannot evaluate, as it
  already does for a missing rule.
- `CO-4`: DOT, HTML, and graph JSON for such manifests become errors. Rules with
  a `rule:` recipe still appear in graph JSON when unselected.
- `CO-5`: `generate`, `build`, and `clean` change from status 101 with a panic
  and no JSON document (debug) or status 1 with an unrelated message (release)
  to status 1 with the "Failed to build graph from the manifest." context, a
  null code, and a JSON error document on standard error. A manifest that fails
  today for a later reason reports delegation instead.
- `CO-13`: `IrGenError` is exhaustive and public, so a new variant is a
  **Breaking** changelog entry.

## Dependencies and handoff to 26.2.2

Roadmap task 26.2.2 implements the policy. It owns, in the commit that
implements the variant:

- the variant and its Fluent key `ir.rule_delegation_unsupported` in every
  catalogue;
- classification in `error_category` in
  `src/runner/graph/generation/telemetry.rs`, whose wildcard will not force it;
- Kani harnesses `selected_rule_is_the_mapped_rule` and
  `selected_delegation_is_rejected` in `src/ir/from_manifest/verification.rs`,
  under the existing `CO-10` convention;
- rewriting the linter tests `undeclared_target_input_follows_delegated_rules`,
  `undeclared_target_input_survives_a_delegation_cycle`, and
  `unused_rule_terminates_on_a_delegation_cycle`, while keeping
  `unused_rule_reports_a_rule_only_another_dead_rule_references`;
- the `Rule` documentation in `src/ast/mod.rs`;
- the error listing in `docs/netsuke-design.md`;
- amending RFC 0005's release test set, which names the backend panic as a
  supported rejection path, when that path becomes unreachable from a manifest;
- changelog and migration notes;
- retiring every `Replace` row of the characterization ledger, extending the
  `IrGenError` conversion, pointing `lowering_agrees_with_the_selection_model`
  at the intended outcome, retiring the observed-outcome model and `L-ERASE`,
  restricting the replacement contract to unretired rows, and replacing the
  delegation scenario in `tests/features/recipe_characterization.feature`,
  `delegation_is_rejected_only_by_emitting_commands`,
  `conditional_delegation_passes_every_command`, and the delegation case in
  `lint_consumers.rs`.

Hand-built graphs still reach the backend rejection until 26.2.1 restricts the
representation.

## Implementation references

- ExecPlan:
  `docs/execplans/26-1-2-recipe-and-declaration-characterization-fixtures.md`.
- Corpus and ledger: `tests/data/recipe_characterization/` and
  `tests/recipe_characterization_tests/`.
- Selection: `resolve_rule` and `resolve_recipe` in
  `src/ir/from_manifest/support/mod.rs`.
- Precedence: `process_rules` in `src/ir/from_manifest/mod.rs`.
- Rejection: `NamedAction::reject_rule_recipe` in `src/ninja_gen/`.
- Error enum: `IrGenError` in `src/ir/graph/error.rs`.

## References

- [RFC 0026: Harden the compiler and execution boundaries](../rfcs/rfc-0026-harden-the-compiler-and-execution-boundaries.md).
- [ADR-0035: Own semantic compiler and execution boundaries](adr-0035-own-semantic-compiler-and-execution-boundaries.md).
- [RFC 0005: Harden release integrity and admission](../rfcs/rfc-0005-harden-release-integrity-and-admission.md).
- [RFC 0002: Repository-relative manifest includes](../rfcs/rfc-0002-repository-relative-manifest-includes.md),
  §12.
- [Hexagonal hardening inventory](../hexagonal-hardening-inventory.md), `OBS-1`,
  `OBS-2`, `CO-1`, `CO-4`, `CO-5`, `CO-13`.
- [Hexagonal hardening roadmap](../roadmap-hexagonal-hardening.md), tasks
  26.1.2, 26.2.1, 26.2.2.
- Ninja `ManifestParser::ParseRule`, which rejects a second rule with one name
  and a rule without a command:
  <https://github.com/ninja-build/ninja/blob/v1.12.1/src/manifest_parser.cc>
- `just`, which rejects duplicate recipes unless `allow-duplicate-recipes` is
  set: <https://just.systems/man/en/settings.html>
