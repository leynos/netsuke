# Architectural decision record (ADR) 0050: Bound manifest template evaluation

## Status

Accepted.

## Date

2026-09-03

## Context and problem statement

Netsukefiles evaluate MiniJinja expressions while they are parsed, expanded,
rendered, and queried. A compact untrusted manifest could otherwise request
unbounded output, iteration, cloned entries, or instruction work before Ninja
starts.

## Decision

Create one `ManifestBudget` for each manifest load. MiniJinja fuel bounds one
evaluation and consumed fuel across the manifest; each successful expression,
macro call, or render refunds its unused reservation. `CappedWriter` checks
bytes before accepting them into the buffer it controls, enforcing the
applicable per-value and aggregate rendered-byte allowances at that boundary.
Successful rendering therefore materializes a bounded result, but this does not
promise zero allocation, an exact allocated capacity, or a bound on total
process memory. Netsuke accounts for template source, `foreach` cardinality,
and aggregate expanded targets and actions.

MiniJinja internally materializes macro results and captures before an outer
writer can reject them. The compiled-expression fallback's post-hoc
`charge_macro_output` check detects an oversized completed result but does not
prevent its initial allocation. The same limitation applies to native macro
calls and nested internal captures. This remaining gap is tracked in
[#720](https://github.com/leynos/netsuke/issues/720).

The defaults are 1,000,000 instructions per evaluation, 100,000,000
instructions per manifest, 1 MiB per rendered value, 16 MiB rendered output, 4
MiB source, 10,000 `foreach` values, and 50,000 expanded entries. Exhaustion
uses a localized, redacted diagnostic and closed-vocabulary telemetry labels.
The budget types contain only accounting data; the Jinja adapter owns
localization and MiniJinja error conversion, and the normal full-load boundary
owns exhaustion telemetry. Manifest-query loading selects the `ManifestQuery`
stdlib registration, which suppresses this budget-exhaustion metric at the
loading boundary; its omitted expansion-report observer controls the separate
expansion metrics. Other instrumentation remains owned by the boundaries that
invoke it. Budget values from the project file and every file in its `extends`
chain may only narrow ceilings established by defaults, trusted configuration,
the environment, or CLI flags. Malformed, non-positive, and unrepresentable
budget values are rejected during configuration merge rather than treated as
absent.

After a successful full manifest load, the runner continues to call
`record_manifest_structure` for the bounded fixed-vocabulary structural counts
defined by
[ADR-0009](adr-0009-bounded-redacted-telemetry-for-manifest-evaluation.md). A
budget failure aborts before that structural telemetry is emitted.
Manifest-query loading suppresses the budget-exhaustion metric and does not
invoke the full-load structural emission path.

## Rationale

One budget makes build and manifest-query loading subject to the same resource
contract. Incremental checking at the controlled destination rejects bytes
before that destination accepts them, while allowing successful output to be
materialized within the configured allowance. This does not constrain
allocations made while evaluating expressions, producing filter or function
results, invoking nested macros, or capturing output inside MiniJinja. Lazy
iterator consumption still stops expansion before it clones every requested
entry, and shared manifest accounting prevents many small operations from
bypassing aggregate limits.

## Consequences

Configured checks bound engine-observable fuel, accepted output, accounted
source, and expansion work at their implemented enforcement points, with budget
diagnostics when those checks fire. Fuel is engine instruction accounting, not
a complete wall-clock or CPU-time limit; it does not meter every allocation or
all work performed inside a native filter or host callback. These budgets
reduce resource-exhaustion exposure but are not a general in-process sandbox or
a whole-interpreter memory limit. Internal macro and capture buffering remains
tracked by [#720](https://github.com/leynos/netsuke/issues/720).

Operators can lower every ceiling through trusted configuration. Project
configuration, including its `extends` chain, is not permitted to widen an
operator-established ceiling.

## Alternatives considered

- **Rely solely on cgroups or CI timeouts.** A dedicated Linux worker cgroup
  can provide workload-scoped resource containment, so cgroups are not
  inherently host-wide or merely late. This is not the sole decision because it
  adds platform and deployment requirements, provides coarser failure
  attribution, and does not provide the same manifest-local diagnostic when the
  operating system terminates a worker. Process isolation remains possible
  complementary defence in depth, but is not implemented here. Memory
  containment also does not by itself contain CPU use.
- **Use independent local caps.** Rejected because many small fields could evade
  them without shared aggregate accounting.
- **Couple the budget domain to MiniJinja or metrics.** Rejected because the
  accounting model must remain reusable by expansion and rendering, while
  localization and observability belong at their respective adapters.

## Implementation references

- [`src/manifest/budget/`](../../src/manifest/budget/)
- [`src/manifest/expand/`](../../src/manifest/expand/)
- [`src/manifest/render/mod.rs`](../../src/manifest/render/mod.rs)
- [`src/manifest/jinja_macros/`](../../src/manifest/jinja_macros/)
- [`src/manifest/budget/adapter.rs`](../../src/manifest/budget/adapter.rs)
- [`src/manifest/loading.rs`](../../src/manifest/loading.rs)
- [`src/cli/discovery/layers/mod.rs`](../../src/cli/discovery/layers/mod.rs)
- [`src/cli/policy/manifest_budget.rs`](../../src/cli/policy/manifest_budget.rs)

## Addendum A: Corrected guarantee and residual risk (2026-09-16)

This addendum corrects the Decision, Rationale, Consequences, and cgroup
alternative above. The original wording overstated how far streaming output
checks reach, suggested protection against all host memory and CPU exhaustion,
and inaccurately described cgroups as inherently host-wide. Those claims did
not match the supported MiniJinja API or the enforcement points implemented by
[#670](https://github.com/leynos/netsuke/pull/670).

The corrected guarantee is narrower: `CappedWriter` checks each write before
the controlled destination accepts bytes beyond its per-value or aggregate
allowance. Accounted source, lazy `foreach` consumption, expansion counts, and
MiniJinja fuel are likewise enforced at their respective boundaries. These
checks produce a bounded diagnostic when they fire, but do not promise
allocation-free evaluation, an exact capacity bound, or whole-process memory
containment. The internal macro and capture gap is deferred, not resolved, in
[#720](https://github.com/leynos/netsuke/issues/720).

Terra's finding is a limitation of the supported MiniJinja API and the original
two-file scope, not an inherently insoluble problem. The outer
`render_captured_to` API controls the destination for outer template output;
native macro calls and internal captures can instead use separate, engine-owned
buffers. This includes the compiled-expression fallback and ordinary imported
macros, along with nested macro calls and caller or block captures. The
fallback's post-hoc check can detect an oversized completed result, but it
cannot prevent that result from being allocated first.

The budgets therefore reduce, rather than eliminate, resource-exhaustion
exposure. [#720](https://github.com/leynos/netsuke/issues/720) records the
deferred remedy and the required early-termination coverage; it does not
establish that the current implementation provides that coverage.

## Addendum B: Dependency baseline and deferred engine work (2026-09-16)

[#719](https://github.com/leynos/netsuke/issues/719) is the separate immediate
upgrade to MiniJinja 2.24.0. Its changelog describes an upstream
string-repetition guard with a 100 MB threshold. That guard limits one
operation; it is not Netsuke's configurable per-value quota and does not repair
aggregate output or internal macro and capture buffering. The compatible
version requirement in `Cargo.toml` is not evidence of the currently resolved
version, and #719 is not recorded here as already implemented.

The engine patch and 3.x migration in
[#720](https://github.com/leynos/netsuke/issues/720) remain deferred until the
Rust crate's MiniJinja 3.0.0 final release. No alpha, beta, release candidate,
or moving branch satisfies that gate. The final release triggers reinspection
of the upstream API and buffering implementation. Prefer a released upstream
solution if it meets the requirements; do not assume that a fork will still be
necessary.

The proposed upstreamable remedy is a generic budget-aware internal
output/capture buffer, or an equivalent streaming mechanism that propagates
enforcement through nested macros and captures. The required property is that
an append is rejected before a protected buffer accepts bytes beyond its
allowance. Bounded materialization is allowed. Mutable `State` and render-local
extensions may carry accounting state, but they do not enforce a quota unless
every relevant buffer-growth path consults that state.

The design must distinguish intermediate generated bytes from final rendered
bytes. It must avoid both accidental double charging and fresh aggregate
allowances for nested calls. It must preserve native positional and keyword
arguments, defaults, caller blocks, escaping and safe strings, fuel reservation
and refund, and `OutOfFuel` mapping. Typed output-budget exhaustion must reach
Netsuke's adapter as `ErrorKind::WriteFailure`.

Any temporary patch needs an immutable baseline, upstream references,
validation across supported distribution paths, and an explicit retirement
condition. The future regression suite must prove early termination with small
fixtures, not merely observe a final budget error: cover literal output, nested
macros, and captures whose eventual final output is small. The detailed plan is
tracked in [#720](https://github.com/leynos/netsuke/issues/720).

Broader allocator accounting and process isolation are separate concerns from
this output-buffer work. Neither is delivered by this ADR correction.

## Addendum C: Verified MiniJinja 2.24.0 API constraints (2026-09-17)

The finding behind Addendum A is correct about the mechanism: `invoke_macro`
calls `Value::call`, and MiniJinja materializes the complete macro result before
`charge_macro_output` measures it. Capping that result before materialization
is not achievable against the pinned MiniJinja 2.24.0 using only its public API.

- `Value::call` accepts only `&State` and `&[Value]`; it takes no writer, and
  no `call_to` or `call_with_output` variant exists in the crate.
- Every `Output` constructor is crate-private: `new`, `null`,
  `begin_capture`, `end_capture`, and `retarget`. The only public constructor,
  `machinery::make_string_output`, is behind `unstable_machinery`, which
  netsuke does not enable. `Cargo.toml` declares
  `features = ["fuel", "loader"]`, and `--all-features` cannot enable a
  dependency's feature.
- Enabling that feature would not close the route either: `Vm::eval_macro`
  needs a `macro_id`, a `closure`, and a matching `&State`, none of which are
  publicly obtainable.
- `Template::render_captured_to` installs its writer on the top-level
  `Output` of the outer template. A macro invoked as an expression compiles to
  `Instruction::CallObject`, which dispatches to `args[0].call(...)` and so
  never receives that `out`.

The macro body writes into an engine-local `String` and returns it as a
`Value`; netsuke's `let rendered: String = rendered_value.into()` then formats
that result again through `impl From<Value> for String`, so the output is
materialized twice and the reviewer's phrasing understates that cost. Fuel
cannot bound the growth either, because capture and macro instructions are
charged zero fuel.

Addendum B's deferral to [#720](https://github.com/leynos/netsuke/issues/720)
therefore stands unchanged. This addendum reinforces Addenda A and B rather
than contradicting them, and does not claim the guarantee is satisfied. It also
cannot confirm from local evidence that MiniJinja 3.0.0-alpha.1 repairs the
gap: the local registry cache holds only 2.19.0, 2.21.0, and 2.24.0 sources.

## Addendum D: Implemented MiniJinja 2.24.0 baseline (2026-09-21)

[#719](https://github.com/leynos/netsuke/issues/719) now declares
`minijinja = { version = "2.24.0", features = ["fuel", "loader"] }`. The
validated `Cargo.lock` resolves MiniJinja 2.24.0. The `fuel` and `loader`
features remain enabled for manifest evaluation.

MiniJinja's 100 MB repeated-string guard rejects that one operation before
Netsuke's rendered-value or aggregate rendered-output limits receive a
completed value. It narrows an allocation hazard but does not bound aggregate
macro output or internal macro and capture buffering. Addendum B's deferred
remediation and its MiniJinja 3.0.0-final release condition therefore remain
unchanged.

## Addendum E: Telemetry scope for derived loads (2026-11-01)

Expansion and budget telemetry describes normal manifest loading: how often
`foreach`/`when` evaluated, what the resource budget observed, and how a build
manifest's evaluation behaved. Two derived load modes measure something else
and must not contribute to those counters.

`ManifestQuery` loads inspect discovery metadata and evaluate a manifest only
far enough to answer a query. `Test` loads evaluate a manifest under a
deny-by-default stdlib surface. Counting either as a build-shaped load would
distort usage evidence and blend a query or test outcome into statistics about
builds.

The load's registration therefore decides:
`StdlibRegistration::records_expansion_and_budget_telemetry` is true for
`AmbientFull` and `Full` and false for `ManifestQuery` and `Test`. The loader
passes that decision to the budget adapter and skips the expansion telemetry,
so a query or test load still enforces the resource ceilings but records
nothing under the build's telemetry names. This narrows the counters' scope; it
does not change the budget itself or the guarantee this record's Addenda A–D
describe.

## Addendum F: `shell_join` helper-local ceiling (2026-10-30)

`shell_join` now enforces a fixed 1 MiB ceiling on the encoded command line it
builds, recorded in
[ADR-0041](adr-0041-canonical-recipe-shell-quoting-surface.md). It is a
helper-local intermediate-buffer bound, not the per-value quota or the
budget-aware internal buffer deferred in
[#720](https://github.com/leynos/netsuke/issues/720); it neither discharges nor
narrows that deferred work.

## Addendum G: Aggregate expansion-byte allowance (2026-11-23)

[#975](https://github.com/leynos/netsuke/issues/975) reported that `foreach`
expansion deep-cloned each source entry after charging only an entry count. A
manifest below the source-byte ceiling could therefore multiply a large recipe
thousands of times and allocate several GiB before rendered-byte limits saw any
output.

The decision adds an eighth manifest resource ceiling, `expanded_bytes`
(default 268,435,456 bytes). `ManifestBudget` shares it with the other counters
for one manifest load, and `expand_foreach_item` charges a structural estimate
before each clone. The estimate charges one `serde_json::Value` slot per node,
each string's byte length, and one key header, index slot, control byte, and
key byte per mapping entry. A `MiniJinja` iterator item is modelled with the
same node cost: bytes become one numeric node per byte, non-string keys add a
key estimate plus a string node, undefined and null share one node, and an
unknown plain object charges one node. Both estimators use checked arithmetic
and an explicit work stack, and stop as soon as the total would exceed the
ceiling. The budget domain stays engine-free: a `MiniJinja` value reaches the
estimator through the `RetainedNode` trait, implemented by
`manifest::expand::retained_value`. Estimation is fallible in two
distinguishable ways: `Exceeded` reports a ceiling or overflow, and
`Unreadable` carries the adapter error for a value that could not be
enumerated. The expansion boundary maps `Exceeded` to the expanded-byte
exhaustion diagnostic and `Unreadable` to a localized item-serialization
diagnostic that keeps the source, so an unreadable value is never reported as
budget exhaustion.

`when` is now evaluated against the borrowed source, so a filtered item is
never cloned and never charged. The item estimate still runs first, so an item
larger than the remaining allowance is refused even when `when` would filter
it; a filtered item after retained ones therefore still needs its own estimate
to fit the remaining allowance. A source estimate that exceeds the ceiling is
refused only once an item exists, so an empty `foreach` retains nothing and
succeeds. Retained items charge the source estimate, the item estimate, and the
overhead of the `item`, `index`, `vars`, and `conditional` keys; after
serialization, any modelled growth of `vars.item` is charged as a difference.
One `ItemCharger` performs all three charges: the entry count and retained
bytes are charged before the clone, and the growth charge follows
serialization. The allowance is an operator setting that project configuration,
including its `extends` chain, may narrow but not widen, and both build and
manifest-query loads enforce it.

Residual constraints are recorded here rather than claimed away:

- The estimate models retained structure. It is not an allocator heap
  measurement, does not see an order-preserving map's growth capacity, and does
  not bound memory held inside a custom `MiniJinja` object.
- The pre-serialization item estimate bounds the modelled structure of the
  item; it is not a hard bound on every temporary allocation. An unknown plain
  object is charged one node, yet MiniJinja serializes it with `to_string()`,
  which can allocate a larger string before the post-serialization re-estimate
  charges the growth. The temporary `when` context also clones the source
  `vars`, which is not separately charged, and serializes the item before the
  retained-entry charge. A small item can therefore still copy a large source
  `vars` once per iteration before the retained-entry charge fires.
- `serde_json::to_value` remains recursive; the re-estimate after
  serialization detects growth but cannot prevent the allocation that produced
  it.
- A lazy item iterator is consumed while it is estimated. A custom one-shot
  iterator may behave differently when `when` or `vars` injection serializes it
  again; supported JSON-shaped iterables yield a fresh iterator.
- MiniJinja 2.24.0 and serde_json 1.0.151 serializer internals were not
  verified against pinned sources for a tighter charge.
- Adding a public field to `ManifestBudgetLimits` breaks downstream code
  that constructs it with a complete struct literal.

## Addendum H: Native collection consumption account (2026-11-24)

[#974](https://github.com/leynos/netsuke/issues/974) reports that `compact`
exhausted its input iterable and collected every retained member with no work
or allocation limit. `MiniJinja` repetition is lazy: `repeat_iterable` in
2.24.0 returns `Value::make_object_iterable` over `len * n` promises without
materializing them, so `[none] * n` names an arbitrarily large logical input in
a few source bytes. Fuel does not bound that work, because the pulls happen
inside a native callback, and the aggregate rendered-byte budgets only see a
completed value.

`compact` now charges a `CollectionAllowance` for every member it examines: a
fixed 100,000 per call and 1,000,000 per manifest. The per-call check is
index-based and state-free, and the aggregate charge debits the shared
`ManifestBudget`. Two orderings carry the guarantee: the charge precedes the
blank check, which bounds an all-blank repetition, and it precedes the append,
which bounds the retained vector. The result is built without a second
serialization pass and without `size_hint` preallocation, because a lazy
repetition's unchecked `len * n` hint would reintroduce the hazard.

The bounds are deliberately not fields on `ManifestBudgetLimits`. They are a
fixed contract on one filter's consumption, not an operator resource ceiling,
and the public configuration surface is unchanged. Standalone registration —
the public `register` and `register_with_config` — has no manifest to charge,
so it enforces the per-call ceiling alone; manifest loading passes the shared
allowance through every registration path, so build, query, and test loads
enforce both.

Remaining constraints, recorded so they are not read as covered:

- Only `compact` charges this allowance. `uniq` and `group_by` still collect
  without a member bound; `flatten` has its own visit, leaf, and depth
  allowance, recorded in
  [ADR-0087](adr-0087-shared-resource-bounds-for-stdlib-helpers.md).
- A charged call examines at most `limit + 1` members: the pull that discovers
  exhaustion is itself examined, and only then refused. The retained vector is
  bounded by `limit` because the charge precedes the append.
- The allowance bounds members the subject yields, not work MiniJinja performs
  inside its own iterator methods before a member is available. Four engine
  paths are outside it and are tracked in
  [#1228](https://github.com/leynos/netsuke/issues/1228): repetition of an
  empty sequence walks the whole repetition count inside one `next()` while
  yielding nothing to charge; a positive slice with a large start repeats that
  scan inside `Iterator::skip`; a reverse slice materializes its source inside
  the iterator factory that `try_iter()` invokes; and the repetition size hint
  is computed with unchecked `len * n`, so it can wrap. The hint therefore
  cannot identify an empty repetition — a wrapped zero would hide a non-empty
  source and any shortcut that trusted it would return the wrong result — and
  the filter does not use it for that decision. None of these paths can be
  observed or interrupted through the public `Value` API; bounding them needs
  an engine-level change.
- An eager upstream operation that materializes a sequence before the filter
  is reached is outside the bound; the allowance starts when the filter pulls.
- MiniJinja 2.24.0 reports a repetition's length through
  `enumerator_len()`, and the `len * n` product is unchecked. A callback cannot
  debit engine fuel, which is why the separate domain allowance exists.
- `Value::from_serialize` is removed in MiniJinja 3.0.0, where
  `Value::from(Serde(&value))` replaces it. Revisit this boundary at the final
  3.0.0 release alongside [#720](https://github.com/leynos/netsuke/issues/720).

This addendum narrows the exposure for one filter. It does not discharge the
internal macro and capture buffering gap that Addenda A–D record, and it does
not change the guarantee those addenda state.

## Addendum I: Delayed path-placeholder expansion account (2026-12-02)

[#978](https://github.com/leynos/netsuke/issues/978) reported that delayed
`{{ ins }}` and `{{ outs }}` expansion multiplied rendered template bytes
without a bound: rendering leaves a short internal marker where a recipe writes
the placeholder, and lowering later replaces each accepted marker with its
complete encoded path list.

The decision adds an IR-owned `RecipeExpansionBudget`, seeded from
`rendered_manifest_bytes` and shared by every command, target, and action in
one lowering pass. Lowering charges every binding append before it writes the
binding, so a refused append does not allocate; only appended binding bytes are
charged because literal template text was already bounded by rendering.
Charging happens before action deduplication, so equivalent actions pay
separately. The per-value and expanded-entry ceilings continue to bound the
per-target template copies that carry the markers, while this counter bounds
the multiplication that happens when markers become path lists.

`BuildGraph::from_manifest_for_shell_with_limits` accepts the limits, and the
build, generate, check, and help-targets graph-validation paths pass the
effective ceiling. The existing constructors retain the default ceiling.
Exhaustion is promoted at the runner boundary to the redacted
`Manifest resource budget exhausted` diagnostic with stage `graph_construction`
and the numeric limit. For a build or generate load, the same boundary records
one `netsuke_manifest_budget_exhausted_total` count labelled
`stage="graph_construction"` and `budget="recipe_expansion_bytes"`, emits one
bounded warning with those fields and the limit, and the build path labels the
failure `error_category="recipe_expansion_budget_exceeded"`. Manifest-query
loads keep the redacted diagnostic but suppress the counter and warning, as
Addendum E requires.

Manifest-query rendering preserves recipe bodies verbatim instead of replacing
`{{ ins }}` and `{{ outs }}` with the internal marker, so query graph
validation does not charge those template spellings. The effective limits still
govern the query paths, and the query command tests exercise that wiring with
the rendered marker spelling.

Residual constraints:

- The budget bounds delayed binding bytes, not the resolved recipe text or the
  action hash's memory use.
- A refusal stops lowering at the first charge that does not fit; it does not
  report the full expansion that would have been produced.
- The counter and warning are emitted after lowering fails, so a refused query
  or build does not expose how many targets were processed before the charge.

## Addendum J: Structural key validation for `uniq` and `group_by` (2026-12-07)

[#983](https://github.com/leynos/netsuke/issues/983) reported that `uniq` and
`group_by` insert manifest-authored values into native hash tables without
bounding the structural walking `MiniJinja`'s `Value` hash performs. Cloning a
value shares its host object, so a compact graph can describe an exponential
number of occurrences: a depth-20 two-child chain is a few kilobytes of host
objects and over two million hash visits.

Both filters now validate every candidate key with a bounded walk under
`src/stdlib/collections/key/` before insertion or entry lookup. The walk uses
the same object pair enumeration as `MiniJinja` hashing, charges the root and
every descendant occurrence (map keys, map values, and synthetic sequence
indices), charges string and byte payload lengths, and refuses beyond 100,000
occurrences, depth 128, or 8 MiB of content in one call. A value the engine
marks invalid is refused before hashing, because its error detail is not
exposed through the public `Value` API for a byte charge. The limits are fixed
and separate from `compact`'s member allowance and `flatten`'s traversal
allowance. Addendum H's statement that `uniq` and `group_by` collect without a
member bound records that neither filter charges `compact`'s member allowance
or its manifest-wide allowance. The key allowance still caps members
indirectly: every candidate charges at least one occurrence, so a successful
call admits at most 100,000 subject members; keys with descendants can reduce
that number. A refused call can fetch the candidate that breaches the ceiling
before the occurrence charge fails, and `group_by` also resolves that
candidate's key before charging it. The allowance does not bound work performed
before a member is yielded or while a grouping key is resolved. A `group_by`
result validates a lookup key under the same limits in the fallible
`try_lookup` query; its `Object::get_value` adapter returns no match when the
key is refused, because `MiniJinja` item access cannot report an error.

Admitted keys keep `MiniJinja` equality and hashing, so order, typed keys, and
composite keys are unchanged. The walk assumes the host enumerates stably
between validation and hashing and cannot interrupt work inside an iterator
factory or a single `next()` call, nor does it bound arbitrary work inside a
custom host object's methods. The allowance bounds structural hashing, not
equality comparisons between distinct keys that collide in the native table;
`MiniJinja` hashes empty sequences and empty maps identically, so equal-length
chains of either share one hash. The per-call allowance is not a manifest-wide
CPU budget. These residuals and the traversal contract must be rechecked on a
`MiniJinja` upgrade.

## Addendum K: Macro registration (2026-12-24)

[#1005](https://github.com/leynos/netsuke/issues/1005) reported that macro
registration ran a generated template without fuel, and that the supplied
`signature` and `body` could add statements outside the intended declaration.

Registration now reserves `macro`-stage fuel from the shared `ManifestBudget`,
and streams initialization output through `CappedWriter`, so the per-value and
aggregate rendered-byte ceilings apply to it. Fuel and per-value exhaustion
report the `macro` stage; the aggregate rendered-byte ceiling reports
`byte_aggregate`, as it does for every other evaluation.

Before the generated template is compiled, `body` must compile as a standalone
template and `signature` must compile inside a list in a `set` tag. A `body`
whose blocks, comments, and raw sections are balanced cannot close the enclosing
`macro` block. Inside the list, a `%}` cannot end the tag, so a `signature`
cannot carry the one that would end the opening tag early; the compile of the
whole declaration then requires that tag to end right after the parameter list.
Both checks use MiniJinja's public compile API and execute nothing.
`compile_expression` was rejected for `signature`: MiniJinja 2.24.0 panics
there on a `}}` outside brackets. Counting exported names was rejected because
an escape can redeclare the same name. A delimiter search was rejected because
it refuses valid strings, comments, and raw blocks. Parsing the syntax tree was
rejected because it needs `unstable_machinery`.

The writer rejects a completed value; it does not stop MiniJinja allocating
that value first. The gap that Addenda A–D record therefore remains.

## References

- [#983](https://github.com/leynos/netsuke/issues/983): structural hashing of
  shared values in `uniq` and `group_by` (Addendum J).
- [#651](https://github.com/leynos/netsuke/issues/651) and
  [#670](https://github.com/leynos/netsuke/pull/670): original budget work and
  investigation.
- [#719](https://github.com/leynos/netsuke/issues/719): independent immediate
  upgrade to MiniJinja 2.24.0, whose repetition guard does not solve this gap.
- [#720](https://github.com/leynos/netsuke/issues/720): deferred internal
  macro and capture output-budget remediation.
- [MiniJinja 2.24.0 changelog](https://github.com/mitsuhiko/minijinja/blob/2.24.0/CHANGELOG.md).
- [MiniJinja 2.24.0 `Value::call`](https://github.com/mitsuhiko/minijinja/blob/2.24.0/minijinja/src/value/mod.rs).
- [MiniJinja 2.24.0 output/capture buffers](https://github.com/mitsuhiko/minijinja/blob/2.24.0/minijinja/src/output.rs).
- [MiniJinja 2.24.0 macro buffering](https://github.com/mitsuhiko/minijinja/blob/2.24.0/minijinja/src/vm/macro_object.rs).
- [MiniJinja 2.24.0 macro evaluation](https://github.com/mitsuhiko/minijinja/blob/2.24.0/minijinja/src/vm/mod.rs).
- [MiniJinja 3.0.0-alpha.1 macro buffering](https://github.com/mitsuhiko/minijinja/blob/3.0.0-alpha.1/minijinja/src/vm/macro_object.rs).
- [MiniJinja 3.0.0-alpha.1 output/capture buffers](https://github.com/mitsuhiko/minijinja/blob/3.0.0-alpha.1/minijinja/src/output.rs).
- [MiniJinja 3.0.0-alpha.1 changelog](https://github.com/mitsuhiko/minijinja/blob/3.0.0-alpha.1/CHANGELOG.md).
- [Linux cgroup v2 documentation](https://docs.kernel.org/admin-guide/cgroup-v2.html).
