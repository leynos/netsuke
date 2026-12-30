# Architectural decision record (ADR) 0009: Bounded, redacted telemetry for manifest evaluation

## Status

Accepted.

## Date

2026-08-06.

## Context and problem statement

Manifest evaluation renders Jinja templates and invokes manifest-defined
macros. Both are queries: they compute a value and were expected to stay free
of ambient concerns such as timing and metric emission. Once observability was
needed for these paths, two risks had to be weighed against each other:

- Manifest content — template text, macro names, macro arguments, and context
  values — is caller-controlled and unbounded. Recording it directly in a
  metric label produces unbounded cardinality in the metric series, and
  recording it in a trace risks leaking secrets because environment variable
  names routinely identify credentials (`src/manifest/env/reader.rs` already
  applies this rule to `env()` lookup failures).
- Interleaving spans and metric emission with the evaluation logic in
  `render_template` and the macro-invocation callback would make those
  functions read as instrumentation rather than plain evaluation, and would
  scatter the redaction contract across every call site instead of collecting
  it in one place a reviewer can audit.

`AGENTS.md` also constrains the shape of the answer: libraries may emit
`metrics` and `tracing` instrumentation but must not install global recorders
or subscribers; only the application initializes those once, at startup.

## Decision

Collect manifest telemetry in `src/manifest/jinja_macros/telemetry.rs`, kept
separate from evaluation, with two distinct instrumentation boundaries:

- **Template render** — `manifest::jinja_macros::render_template` composes
  `telemetry::instrument_template_render`, which wraps the render in the
  `manifest.template.render` span, increments the
  `netsuke_manifest_template_renders_total` counter, and records the
  `netsuke_manifest_template_render_duration_seconds` histogram.
- **Macro invocation** — the compiled-expression fallback built by
  `make_macro_fn` (`src/manifest/jinja_macros/invocation/mod.rs`) composes
  `telemetry::instrument_macro_invocation`, which wraps the invocation in the
  `manifest.macro.invoke` span, increments the
  `netsuke_manifest_macro_invocations_total` counter, and records the
  `netsuke_manifest_macro_invocation_duration_seconds` histogram.

Macros reached through a template import are metered only at the render
boundary; the macro-invocation counter covers only the compiled-expression
fallback because imports evaluate inside the render call and never reach
`make_macro_fn`. `macro_invocation_telemetry.rs`'s
`imported_macro_render_does_not_emit_invocation_metrics` test pins this split.

The label and field vocabulary is bounded by construction:

- `outcome` is always `"success"` or `"error"`.
- The render boundary adds `has_macro_imports`, `"true"` or `"false"`.
- On failure, both boundaries add `error_category`, the `Debug` form of
  `minijinja::ErrorKind`, never the error's `Display` text, which can embed
  manifest content.

Template text, macro names, macro arguments, context values, and environment
variable names never reach a span field or a metric label.

## Rationale

- **Queries stay pure.** Keeping instrumentation in one module lets
  `render_template` and the macro-invocation callback compose an
  instrumentation boundary explicitly rather than interleave timing and metric
  code with evaluation.
- **One place to audit the privacy contract.** Every field emitted by
  `telemetry.rs` is enumerated in that module, so confirming that manifest
  content cannot reach a subscriber is a single, small review rather than an
  audit of every call site.
- **Two boundaries, not one.** Template rendering and macro invocation are
  different operations with different failure shapes and different call
  patterns (one render can invoke many macros); merging them into a single
  counter would hide the render/invocation split that
  `imported_macro_render_does_not_emit_invocation_metrics` depends on.
- **Bounded labels prevent cardinality blowups.** `outcome`,
  `has_macro_imports`, and `error_category` are drawn from small, fixed
  vocabularies, so the metric series stays bounded regardless of how many
  distinct manifests, macros, or templates are evaluated.
- **`error_category` uses `Debug`, not `Display`.** `minijinja::ErrorKind`'s
  `Debug` form is a fixed enum variant name; the `Display` text of a
  `minijinja::Error` can embed manifest content such as variable names.
- **Matches the existing environment-name redaction rule.** `env_var_with` in
  `src/manifest/env/reader.rs` already omits the variable name from both
  tracing and the returned Jinja error, for the same reason: manifest-supplied
  names routinely identify credentials.

## Consequences

- New telemetry fields for these two boundaries must be added to
  `telemetry.rs` and reviewed against the redaction contract before merging;
  they must not be added ad hoc at the render or invocation call sites.
- `src/manifest/tests/macros/telemetry.rs` and
  `src/manifest/tests/macro_invocation_telemetry.rs` pin the counter and
  histogram names, the bounded label vocabulary, and the render/invocation
  boundary split using a local `metrics_util::debugging::DebuggingRecorder` and
  the workspace's tracing capture helper, so neither the global recorder nor
  the global subscriber is touched by the test suite.
  `macro_invocation_telemetry.rs` also runs a proptest,
  `macro_telemetry_stays_bounded_for_arbitrary_macros`, asserting the redaction
  contract for arbitrary generated macro names, arguments, and
  undefined-variable names, not only the fixed sentinel cases.
- The counter and histogram names
  (`netsuke_manifest_template_renders_total`,
  `netsuke_manifest_template_render_duration_seconds`,
  `netsuke_manifest_macro_invocations_total`,
  `netsuke_manifest_macro_invocation_duration_seconds`) are a published
  contract for anything scraping these metrics; renaming them is a breaking
  change.
- Because the module only calls `metrics` and `tracing` macros and never
  installs a recorder or subscriber, the application remains free to choose or
  omit an exporter at startup without any change to manifest evaluation.

## Alternatives considered

- **Instrument inline in the evaluation path.** Rejected. Interleaving spans
  and metric emission directly inside `render_template` and the macro-callback
  closure would make the redaction contract implicit at each call site instead
  of reviewable in one module, and would make `render_template` read as
  instrumentation-plus-evaluation rather than plain evaluation composed with an
  explicit instrumentation boundary.
- **Inject a telemetry-sink trait.** Rejected. The `metrics` crate already
  provides that abstraction: `counter!`/`histogram!`/`describe_*!` route
  through whatever recorder the application installs, and `tracing` provides
  the equivalent for spans and events through the subscriber. A bespoke sink
  trait would duplicate that abstraction while still needing the same redaction
  discipline, and `AGENTS.md` already forbids this module from installing a
  recorder or subscriber itself.
- **One shared counter and histogram for both boundaries.** Rejected. Merging
  render and invocation telemetry would erase the render/invocation split that
  distinguishes the import path from the compiled-expression fallback, making
  it impossible to answer "did this render's macro imports run, or fall back to
  compiled-expression invocation?" from the metrics alone.

## Implementation references

- Telemetry module:
  [`src/manifest/jinja_macros/telemetry.rs`](../../src/manifest/jinja_macros/telemetry.rs)
- Render boundary composition:
  [`src/manifest/jinja_macros/mod.rs`](../../src/manifest/jinja_macros/mod.rs)
- Macro-invocation boundary composition:
  [`src/manifest/jinja_macros/invocation/mod.rs`](../../src/manifest/jinja_macros/invocation/mod.rs)
- Matching environment-name redaction rule:
  [`src/manifest/env/reader.rs`](../../src/manifest/env/reader.rs)
- Tests:
  [`src/manifest/tests/macros/telemetry.rs`](../../src/manifest/tests/macros/telemetry.rs),
  [`src/manifest/tests/macro_invocation_telemetry.rs`](../../src/manifest/tests/macro_invocation_telemetry.rs)
- Developer guide:
  [`docs/developers-guide.md`](../developers-guide.md#manifest-telemetry-template-render-and-macro-invocation)

## Addendum — 2026-09-15: Runner manifest-structure boundary

The runner now records a bounded structural summary after
`load_manifest_with_stage_reporting` loads the manifest in
`src/runner/graph/generation/mod.rs::generate_ninja_with_shell`, before graph
construction. The call is owned by the runner composition boundary and is kept
separate from the pure graph-generation query.

`src/runner/manifest_structure_telemetry.rs::record_manifest_structure` emits
the `runner.manifest.structure` `TRACE` span and event, then increments the
unlabelled `netsuke_runner_manifest_structures_total` counter. The
`describe_counter!` registration is guarded by `std::sync::Once`, so the metric
description is installed once per process while the counter records each loaded
manifest.

The span and event carry only the six fixed integer collection counts:
`variable_count`, `macro_count`, `rule_count`, `action_count`, `target_count`,
and `default_count`. They do not carry manifest text, paths, recipe contents,
variable values, macro bodies, or descriptions. This boundary preserves
structural observability while preventing rendered values, including secrets
interpolated through `env()`, from crossing into tracing or metrics.

## Addendum — 2026-09-18: Manifest environment-lookup boundary

The manifest `env()` port now counts every lookup at the registered call
boundary in `src/manifest/env/reader.rs::env_var_with`, so a refusal by the
access policy recorded in
[ADR-0026](adr-0026-keep-project-environment-policy-below-the-operator-ceiling.md)
is measurable as well as observable.

`src/manifest/env/telemetry.rs::record_env_lookup` returns the lookup result
unchanged and increments `netsuke_manifest_env_lookups_total`, labelled by the
closed `outcome` vocabulary `success`, `blocked`, `not_present`, and
`not_unicode`. The `describe_counter!` registration is guarded by
`std::sync::Once`, and the application recorder admits exactly that one-label
series, so no other label name, label count, or out-of-vocabulary value is
retained.

The counter carries only the bounded outcome. The requested variable name and
the value it resolved to are absent by construction, because environment
variable names routinely identify credentials and a permitted value can carry
secret material. The accompanying `tracing` event records the same bounded
`failure_kind` field, so neither surface can disclose either.

## Addendum — 2026-11-05: Manifest schema-admission boundary

The manifest schema-version gate now counts every full-load admission decision
at the gate itself. `parse_admitted_document` in `src/manifest/mod.rs` records
the decision returned by `schema_version::admit_document` before mapping a
rejection into `ManifestError::Parse`, so the counter observes the rejections
that abort the load rather than only the loads that survive. Recording is gated
on `StdlibRegistration::records_schema_admission`, which is true for
`AmbientFull` and `Full` only: discovery queries and `netsuke test` runs share
this loader and reach the same gate, but they are not admissions of a user's
manifest, so the counter measures full-load admissions rather than load
attempts. A direct library call such as `netsuke::manifest::from_str` is an
`AmbientFull` load, so it is counted.

`src/manifest/schema_version/telemetry.rs::record_admission` returns the
decision unchanged and increments `netsuke_manifest_schema_admissions_total`,
labelled by the closed `outcome` vocabulary `admitted`, `missing`, `not_string`,
`invalid`, `unsupported`, and `not_canonical`. The `describe_counter!`
registration is guarded by `std::sync::Once`, and the application recorder
admits exactly that one-label series, so no other label name, label count, or
out-of-vocabulary value is retained.

The counter carries only the bounded category. `outcome_label` consumes the
rejection by value and returns a `&'static str`, so the declared version text,
the manifest path, and the manifest body cannot reach a label. The accompanying
`manifest.schema.admission` span and decision event name the operation and the
category only. The failure boundary classifies these rejections separately as
`error_kind = "manifest_schema_version"`, reading the diagnostic's stable code
rather than its localized message.

## Amendments

One amendment is recorded below. It corrects how manifest macros are bound and
how that binding affects invocation telemetry; it changes neither the telemetry
policy nor runtime behaviour. No separate ADR amends this record, so the Status
section carries no `Amended by ADR-nnnn` banner; this dated entry is the
record. This follows the amendment precedent in
[ADR-0012](adr-0012-bound-dyndep-sidecar-retention.md).

### Amendment 1: macro binding routes and invocation telemetry (2026-12-09)

The decision states, at lines 51–55, that macros reached through a template
import "never reach `make_macro_fn`". That statement is inaccurate: it
describes the direct import path only. The original text remains a historical
record of the decision as accepted, and this entry supersedes the claim.

Manifest macros are bound in two ways, and one render can use both.
`register_macro_with_budget` installs each macro as an import declaration and
as a same-named global function
([`mod.rs`](../../src/manifest/jinja_macros/mod.rs)):

- **Imported binding.** `register_macro_import` appends a
  `{% from ... import ... %}` statement to the `MACRO_IMPORTS_GLOBAL` prelude.
  `render_template_at` prepends the accumulated prelude to the outer template
  source only. A call written in that outer template resolves to the imported
  binding, which evaluates inside the render call and supports Jinja call
  blocks. An import registered before the caller is built is captured in the
  caller's render state, so the caller body resolves it without the global
  callback.
- **Global binding.** The same registration installs a callback built by
  `make_macro_fn`
  ([`invocation/mod.rs`](../../src/manifest/jinja_macros/invocation/mod.rs))
  under the macro's name with `Environment::add_function`. Compiled expressions
  resolve to it directly. A macro body is compiled in its own template, which
  imports no sibling manifest macro, so a call from that body to a manifest
  macro imported later in the prelude also resolves to this global callback.
  The characterization suite pins that route as
  `binding_order::a_later_import_is_reached_through_the_global` in
  [`binding_order.rs`](../../src/manifest/tests/macros/binding_order.rs), and
  [ADR-0092](adr-0092-manifest-macro-call-blocks-depend-on-definition-order.md)
  records the definition-order limitation. ADR-0092 notes that the `ADR-0090`
  identifier named by the 7.1.3 work remains on its unmerged branch and is
  absent from this revision. The plan and the issue named the route
  `argument_shapes::a_later_import_is_reached_through_the_global`; that module
  path is also absent, and the implemented test is the `binding_order` one.
  [Roadmap item 7.1.3](../roadmap.md#71-seams-and-loader-options) is the spike
  that raised the limitation, and roadmap 7.1.5 defers order-independent
  binding.

At this revision the split is reproducible. Registering the called macro before
the calling macro leaves the calling body on the imported binding: a plain call
and a call block both render correctly, and that direct call emits no
invocation metric. Registering the called macro after the calling macro sends
the body through the global callback: a plain call succeeds and increments
`netsuke_manifest_macro_invocations_total`, while a call block fails with
`InvalidOperation`. `make_macro_fn` annotates that failure with the localized
definition-order hint and keeps the engine's "cannot call this macro. template
state went away." detail as the error source.

The failure follows from MiniJinja's state identity check. In the pinned
MiniJinja 2.24.0, `Macro::call` rejects a macro whose recorded `state_id`
differs from the active state's `id`
([source](https://docs.rs/minijinja/2.24.0/src/minijinja/vm/macro_object.rs.html)).
`make_macro_fn` renders the called macro's defining template into a fresh
captured state, so a `caller` value created by the outer render belongs to a
different state and fails that check when the invoked macro evaluates
`caller()`. A plain call is unaffected when it passes no state-bound macro
value. Passing one, such as a `caller` macro value, is safe only if the callee
does not invoke it; invoking it from the fresh state fails the same check.

The rejected alternative at lines 136–140 assumes the metrics can answer
whether a render's macro imports ran or fell back to compiled-expression
invocation. They cannot, at that granularity. `has_macro_imports` records only
whether the prelude exists, not which binding an individual call used. The
invocation counter increments once for every execution of a `make_macro_fn`
callback, whatever called it, so a macro-to-macro call made during a render can
increment it. The aggregate counters therefore cannot classify the route of an
individual render. The imported-macro test
`imported_macro_render_does_not_emit_invocation_metrics` in
[`macro_invocation_telemetry.rs`](../../src/manifest/tests/macro_invocation_telemetry.rs)
pins the direct outer-template import call only; it does not exercise the
macro-to-macro global route.

The bounded, redacted telemetry decision is unchanged. The metric names,
labels, redaction contract, and instrumentation boundaries this record accepted
still hold. This amendment changes neither telemetry policy nor runtime
behaviour, and it fixes no engine behaviour.
