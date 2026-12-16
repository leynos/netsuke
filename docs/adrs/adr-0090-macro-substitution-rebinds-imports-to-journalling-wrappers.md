# Architectural decision record (ADR) 0090: Macro substitution rebinds imports to journalling wrappers

## Status

Accepted on 2026-12-01. A manifest macro is substituted or spied by rebinding
its macro-import prelude record, in place, to a generated journalling wrapper;
a spy captures the record's template rather than the displaced global value.

## Date

2026-12-01

## Context and problem statement

Roadmap 7.1.3 asks for evidence that a test can replace a manifest macro with a
stand-in, or observe it without replacing it, while the rest of the manifest
compiles through the ordinary pipeline. The technical design (§5.4) originally
said the prelude entry is "re-added bound to the stand-in's compiled template",
and §7 (with ADR-0070) said a spy resolves to the handle captured from
`Environment::globals` as `OverlayCall::shadowed`.

Four engine facts, pinned by the spike's characterization suite, make both
statements insufficient:

- A prelude import binds a template-local name, and locals resolve before
  environment globals. Replacing only the global is shadowed at render time;
  importing the bare stand-in renders the stand-in but journals nothing.
- A macro value records the identity of the render state that built it and
  refuses a call from another state. A call block created in one render cannot
  be invoked from the fresh state a global-hop invocation creates, so a
  value-handle spy cannot pass call blocks through.
- A macro body captures its free names when it is built, not when it is called.
  A caller defined before a duplicated name's later record reaches the earlier
  record's imported macro, so rebinding must preserve every record's position.
- The last import of a duplicated name wins for a direct template call, and a
  macro named like the public name self-binds; the design must keep both.

## Decision drivers

- Every dispatched call is journalled exactly once on the template path, the
  expression path, and from inside other macros.
- Substitute mode answers with the stand-in and never invokes the original;
  spy mode passes through, including call blocks, with baseline fidelity.
- Duplicate macro names keep their existing binding order.
- Ordinary builds, the prelude global's type and text, telemetry, and resource
  budgets are unchanged.
- No new public API or dependency; the spike's installer is test-only until
  roadmap 7.3.3.

## Decision outcome

- **Rebind per record, in place.** For every prelude record whose name is
  selected, replace that record's template with a wrapper template generated
  for that record; leave every other record in position. A selected name with
  no record gets one appended record in substitute mode only. The public global
  is set to the wrapper of the name's last record.
- **Generate a journalling wrapper.** In substitute mode the wrapper takes the
  stand-in's signature; in spy mode it takes the original's. It is generated
  from the target's `arguments` and `caller` attributes, never by parsing a
  signature, so defaults, keyword validation, and call blocks keep the target's
  semantics. The wrapper observes before delegating, forwards a referenced call
  block, forwards a declared `caller` in declaration order, and omits it for a
  target that accepts none.
- **Capture a spy's template, not its value.** The wrapper imports the target
  template through a private per-name alias and calls it, so call blocks work
  and a per-record target preserves duplicate-name semantics. Functions keep the
  `shadowed` handle; this decision refines ADR-0070's spy statement for macros
  only.
- **Journal the spike's shape.** The observation records the public name, the
  wrapper's bound parameters in declaration order (omitted arguments as
  undefined), and whether a call block was supplied. A declared `caller` is
  recorded as `<caller>` when defined and undefined when omitted. Mapping this
  onto the UX `calls[n].args` shape belongs to 7.3.1 and 7.3.3.
- **Reject unsafe doubles at installation.** Duplicate doubles, a spy without a
  record, observer or generated-prefix name collisions, and a stand-in that
  calls the public name from a differently named macro are typed rejections.
  Installation works on a clone and assigns it only on success; budget charges
  are not refunded.
- **Prove the mechanism, then decide the fallback.** Characterization tests pin
  the engine facts; acceptance tests cover the kernel against an exhaustive
  oracle, call shapes, installation atomicity, budgets, telemetry, and the full
  expansion and rendering pipeline. With those passing, filtered registration
  was not needed. Two defective designs (global replacement only, and the bare
  stand-in import) are kept as permanent negative controls, and a third bounds
  a global-hop recursion.

## Consequences

- ADR-0070 carries an amendment (2026-12-14) for the macro spy statement; its
  function overlay mechanism is unchanged. Promoting the installer through
  `TemplateOverlays`, including any user-facing macro overlay syntax, remains
  roadmap item 7.3.3.
- The UX journal-namespace question (UX §8.4 `mocks.<name>` versus §8.5
  `substitutes.<name>`) stays open for 7.3.1.
- The test-only installer and its acceptance suites are promoted through
  `TemplateOverlays` by 7.3.3 or deleted; they add no public surface now.
- A spy adds exactly one macro call before delegating, so MiniJinja's
  500-unit recursion budget admits one recursion level fewer than the unwrapped
  macro (measured at 82 versus 81 levels for the boundary test's macro). The
  shift is pinned by a boundary test and recorded as plan decision D23; it is
  the only known spy-fidelity difference.
- The stand-in source scan reads identifiers only inside Jinja tags and skips
  strings and comments, so literal prose (including apostrophes) neither hides
  a recursive call nor makes a benign stand-in fail.
- The existing order-dependence of call blocks between manifest macros is
  user-visible and now characterized; it is raised as a separate issue rather
  than changed here.
- ADR-0009's claim that imports "never reach `make_macro_fn`" is inaccurate for
  the build-time capture path and is corrected separately.

## Rejected alternatives

- **Import the bare stand-in.** Journals nothing on the template path; this is
  negative control NC2.
- **Replace the global and drop the import.** Loses call blocks because the
  fresh state cannot accept the caller macro; this is negative control NC1.
- **Spy through the captured value handle.** Cannot carry a call block across
  render states.
- **A typed import table instead of the prelude string.** Changes what
  templates see under the global, adds an object downcast to every render, and
  touches telemetry's `has_imports` signal. Deferred until production rebinding
  needs it.
- **Parse the prelude string back into records.** Fragile and unnecessary; the
  record list is rebuilt from the manifest's macro definitions and checked
  against the live text.
- **Declare call blocks unsupported for spied macros.** Breaks spy fidelity for
  the ordinary wrapper-macro use case.
- **Filtered registration as the first design.** Kept as a fallback only; it
  changes registration order and the loader signature, and the evidence showed
  it was unnecessary.
