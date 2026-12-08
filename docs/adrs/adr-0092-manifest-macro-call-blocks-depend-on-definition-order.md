# Architectural decision record (ADR) 0092: Manifest macro call blocks depend on definition order

## Status

Accepted on 2026-12-07. A `{% call %}` block between two manifest macros keeps
its existing definition-order binding; the limitation is documented, and the
global fallback gains a localized definition-order hint. Order-independent
binding is deferred to roadmap 7.1.5, after the 7.1.3 prelude rewrite.

## Date

2026-12-07.

## Context and problem statement

Netsuke registers each manifest macro by compiling a standalone
`{% macro signature %}body{% endmacro %}` template, appending a
`{% from '<template>' import <name> %}` statement to the `MACRO_IMPORTS_GLOBAL`
prelude in manifest order, and adding a global function built by
`make_macro_fn`. Template renders prepend the prelude, so the imports run in
the order the manifest declares the macros.

`MiniJinja` builds a macro when its containing template is rendered and
captures the macro's free names from the render state at that moment, as its
[`{% macro %}` syntax](https://docs.rs/minijinja/2.24.0/minijinja/syntax/index.html#-macro-)
documents: undefined names are captured at declaration time through a closure.
Its `{% call %}` tag passes a hidden `caller` keyword argument, and imports are
not cached and see the full template context. A later-defined macro name is not
yet in the state, so it resolves to the environment global instead. The two
paths are not equivalent for a `{% call %}` block:

- An earlier callee is captured as an imported macro value in the caller's own
  render state. The call block stays in that state and works.
- A later callee is captured as the global function. The global function
  creates a fresh captured state for the callee, and the call block's `caller`
  macro belongs to the original state. Calling it from the fresh state fails
  with `invalid operation: cannot call this macro. template state went away.`

A macro whose free reference matches its own name binds itself while it is
built, so self-recursion stays in-state and terminates at its base case.
Expression-form `when` clauses evaluate without the import prelude, so a macro
invoked from an expression always takes the global path. A call block that
crosses into another macro's fallback fails in either definition order, while a
call block a macro makes to itself stays inside the fallback's captured state
and still renders.

The characterization suite confirms every statement in this record. The earlier
callee renders the block with no macro-invocation metric, the later callee
records one successful plain-call invocation and one failed call-block
invocation, self-recursion records none, and the `{% call %}` block passes
`caller` as a keyword argument. A non-terminating recursion is stopped by a
manifest limit rather than by an unbounded stack.

The behaviour was previously untested. Moving a macro definition could
therefore change whether a manifest renders, with a diagnostic that named the
engine failure but not the remedy. The 7.1.3 characterization work raised the
quirk as a separate issue (roadmap 7.1.3, issue 1236) because its own decision
record (ADR-0090, still on the unmerged 7.1.3 branch) deliberately deferred the
user-visible limitation. ADR-0090 reserves serial 0090 and ADR-0091 is on
`main`; this record therefore takes the next free serial, 0092.

## Decision drivers

- Manifests that render today must keep rendering, including manifests that
  rely on a later macro definition overriding an earlier one.
- A diagnostic must name the remedy; the engine's state-hop message does not.
- The diagnostic must not change the error kind, detach the engine's
  explanation, or alter budget-exhaustion mapping.
- Telemetry must stay bounded: no macro name, argument, or template text may
  enter a span field or metric label.
- The remedy must not require `unsafe`, a new dependency, or a public API.
- The 7.1.3 prelude rewrite will change how imports are installed. A remedy
  designed before that lands would need to be rebuilt on a moving foundation.

## Options considered

### Option A: Keep the limitation and document it with a targeted hint

Leave binding as it is. Add a users' guide subsection that shows the working
order and the remedy, and add a localized hint when a call block reaches the
global fallback. Existing manifests are unaffected, and the hint fires only for
the failing combination.

The limitation remains: defining a called macro after its caller still fails.
The remedy is a source reorder, which is mechanical and visible in review.

### Option B: Dependency-ordered prelude

Topologically sort the prelude imports so every callee is imported before its
callers. This would make call blocks work in both definition orders for the
template-render path.

The prelude is currently ordered by manifest position, and duplicate names
depend on that position for last-wins precedence. A dependency sort must keep
duplicate-name precedence unchanged, define behaviour for mutual recursion, and
remain compatible with the 7.1.3 rewrite that replaces the prelude mechanism.
It also cannot help the expression path, which has no prelude. The evidence to
design it safely does not exist until 7.1.3 lands.

### Option C: State-preserving global fallback

Make `make_macro_fn` invoke the callee in the caller's state instead of a fresh
one, so a call block keeps its `caller` macro. This would fix both the template
and expression paths.

`MiniJinja` macro values record the identity of the state that built them and
refuse a call from another state. Preserving the state across the callback
would require an owned or extended-lifetime handle that the engine does not
offer, or `unsafe` pointer plumbing. The existing fallback deliberately creates
a short-lived state to avoid that. The risk is unsound lifetime extension for a
user-visible convenience; the project rejects it.

### Option D: Filtered or dependency-ordered registration

Register only the macros a manifest actually uses, or register them in
dependency order, so a caller's free name is always bound to an import.

Registration currently decides duplicate-name precedence and the global
function names. Changing it changes which macro wins for a duplicated name and
touches the loader signature. The 7.1.3 spike kept filtered registration as a
fallback only; it was not needed for substitution, and it is not justified here.

### Option E: Route every macro-to-macro call through the global

Remove the import capture for macro-to-macro calls so both orders behave the
same. Plain calls would keep working, but every call block between macros would
fail. This trades a surprising success for a surprising failure and would break
manifests that work today.

## Decision outcome

Option A is chosen for this release.

- **Keep the binding order.** No production behaviour changes which manifests
  render. The earlier callee still captures its import; the later callee still
  reaches the global; self-recursion still binds itself.
- **Add a narrow hint.** `make_macro_fn` wraps an invocation failure with
  `manifest.macro.call_block_order_hint` only when the keyword arguments include
  `caller` and the engine reports `InvalidOperation` with its
  `template state went away` detail. The hint states that the call block
  reached the global fallback, how to reorder a later-defined callee, and that
  reordering cannot fix a block reached from an expression-form `when`. The
  original engine error stays attached as the source, so the error kind, the
  cause chain, and the state-hop explanation are preserved.
- **Leave everything else alone.** Budget exhaustion, invocation telemetry,
  span fields, existing snapshots, duplicate-name precedence, and the manual
  and generated macro-registration paths are unchanged.
- **Document the contract.** The users' guide gains a macro-to-macro
  subsection with a tested example in the working order, the exact failure, and
  the reorder remedy. The design and technical-design documents qualify their
  unconditional `caller` claims and link this record.
- **Defer order independence.** Roadmap 7.1.5 evaluates a dependency-ordered
  prelude or equivalent after 7.1.3. It must make both definition orders pass
  the characterization matrix, preserve duplicate-name precedence, specify
  mutual-recursion behaviour, and keep the fuel, output, and telemetry tests
  passing.

## Goals and non-goals

- Goals:
  - Make the existing order-dependent contract explicit and testable.
  - Give a failing manifest a diagnostic that names the reorder remedy.
  - Preserve every currently rendering manifest and every bounded-telemetry
    guarantee.
- Non-goals:
  - Making macro-to-macro call blocks order-independent in this change.
  - Changing how macro names shadow built-ins or each other.
  - Adding a public API, configuration knob, or dependency for macro binding.

## Known risks and limitations

- The hint keys off the engine's `template state went away` detail, which is
  upstream text. If a future MiniJinja release rewords it, the hint stops
  firing while the engine diagnostic still appears; the tests pin the phrase.
  Checking the detail is also what keeps query-refusal errors recognizable to
  `is_manifest_query_disabled_error` and leaves unrelated `InvalidOperation`
  failures, such as an invalid range step, unannotated.
- An expression-form `when` cannot carry a call block that crosses into
  another macro's fallback, in either definition order. A self-recursive call
  block stays in one fallback state and still renders. The users' guide states
  both cases rather than implying that reordering fixes every context.
- Reordering the callee above the caller fixes the template path but not an
  expression path. A manifest that needs both must avoid the call block or move
  the logic into a rendered field.

## Outstanding decisions

- Which mechanism the deferred remedy should use: a dependency-ordered prelude,
  a lazy per-call import in the caller's state, or an upstream engine facility
  for state-preserving macro calls.
- How mutual recursion between macros should behave once the remedy exists,
  including whether cycles are rejected at registration or bounded at call time.
- Whether duplicate macro names should remain last-wins when the prelude is
  dependency ordered, and how that interacts with a caller that captures an
  earlier duplicate.
- Whether expression-form `when` should gain an import prelude or remain a
  global-only path.

## Architectural rationale

The manifest renderer is an adapter over `MiniJinja`; its job is to preserve
the engine's visible semantics while bounding resources and diagnostics. This
decision keeps that adapter faithful to the engine's documented build-time
capture rather than adding unsafe state plumbing or a second binding mechanism.
The users' guide and the ADR make the limitation part of the contract, and the
deferred roadmap task attaches the remedy to the prelude rewrite that will
decide its shape. The diagnostic is composed at the existing instrumentation
boundary, so observation stays redacted and the evaluation path remains a query.

## References

- Issue 1236,
  `Manifest macros: call blocks between macros depend on definition order`.
- `src/manifest/tests/macros/binding_order.rs`, the unit characterization
  matrix.
- `tests/manifest_macro_binding_tests.rs`, the public-loader and `when` probes.
- `tests/features/manifest.feature`, the behaviour-driven scenarios.
- ADR-0009, bounded redacted telemetry for manifest evaluation.
- MiniJinja 2.24.0 syntax, [`{% macro %}` and
  `{% call %}`](https://docs.rs/minijinja/2.24.0/minijinja/syntax/index.html#-macro-):
  declaration-time closure capture and the hidden `caller` keyword argument.
- Technical design §5.4, macro substitution.
- Design §4.3, user-defined macros.
- Roadmap 7.1.3 and 7.1.5.
