# Architectural decision record (ADR) 0088: Name an executable phony hidden output from its recipe

## Status

Proposed on 2026-11-30. Change to Accepted once the implementing change is
reviewed and merged.

## Date

2026-11-30.

## Context and problem statement

[ADR-0084](adr-0084-declare-phony-and-always-work-permanently-dirty.md) lowers
an executable `phony` edge to a hidden content-addressed output under
`.netsuke/phony` plus a native `phony` alias carrying the declared names. The
recipe therefore runs against the hidden path, and Ninja compares every output
fact about that edge against that path.

A Makefile-style depfile — a `depfile` binding without `deps` — is read at scan
time. Ninja 1.11.1's `ImplicitDepLoader::LoadDepFile` accepts it only when its
primary target equals `edge->outputs_[0]`. That is now the hidden path, and no
recipe can name it:

- `{{ outs }}` is lowered from the declared names during IR construction, before
  the phony lowering derives the hidden path.
- `$out` is not available either. The Ninja writer doubles every dollar in
  recipe text so a recipe dollar stays literal, so the shell sees an unset
  variable named `out`, not Ninja's output path.

Measured against Ninja 1.11.1, a recipe-written Makefile-style depfile whose
target is the public name is therefore refused while the statement still names
only the hidden output.
[ADR-0084](adr-0084-declare-phony-and-always-work-permanently-dirty.md) now
answers the scheduling half of this on its own: a `depfile` binding without
`deps` is translated into a statement-level `deps = gcc`, so Ninja records the
depfile's inputs against the hidden output and orders later builds by them.
What that translation cannot do is make the depfile's *target* true, and a tool
that derives the target from the output path it was given will still write a
name that describes nothing.

The reach is small today: the manifest loader always sets `Action.depfile` and
`Action.deps_format` to `None`, so only programmatic IR construction can
populate them. It is still a correctness gap on a public IR surface.

## Decision drivers

- A recipe must be able to name the file Ninja actually compares against,
  without the generator knowing the path in advance.
- The value exists only at emission time, after the phony lowering, and differs
  per edge.
- User recipe text must stay untouched: no new marker syntax that could collide
  with user text, and no weakening of the one escaping boundary that keeps
  recipe dollars literal.
- The mechanism must survive every transport the backend uses: POSIX and Bash
  command text, the `printf %b` script wrapper, command-list wrappers with
  isolated subshells, PowerShell's UTF-16LE/Base64 encoding, and the PowerShell
  response-file fallback.
- One rule per action must remain, because actions are deduplicated by identity
  and shared between edges.
- Generation stays a pure translation of the graph and stays byte-identical for
  one graph, environment, platform, shell selection, and Netsuke version.

## Options considered

### Option A: `$out` through the Ninja escaping boundary

Emit a trusted Ninja `$out` reference in the rule command. This works for a
plain POSIX command, but it cannot work inside the encoded PowerShell payload,
where Ninja expansion happens before Base64 decoding, and it cannot work inside
the `printf %b` script wrapper without weakening the boundary that guarantees a
recipe dollar stays literal. It also shares one rule text across edges whose
hidden paths differ.

### Option B: a recipe marker lowered like `{{ outs }}`

Add `{{ phony_out }}` to the marker set. The marker would be lowered during IR
construction, but the hidden path does not exist until emission, so the marker
would have to survive lowering and be expanded by the emitter. That makes user
text that happens to contain the marker ambiguous, adds a manifest surface that
is out of scope, and duplicates the marker machinery.

### Option C: a typed opt-in on `Action` with a reserved environment variable

`Action` gains `names_hidden_output: bool`, default `false` and skipped when
serializing the default. When an eligible edge's action opts in, the emitter
renders the recipe with a generated prelude that assigns the hidden path to
`NETSUKE_PHONY_OUT` and exports it, then attaches the result to the hidden
statement as an edge-level `command` override. The recipe reads an ordinary
shell variable: `"$NETSUKE_PHONY_OUT"` on POSIX and Bash,
`$env:NETSUKE_PHONY_OUT` on PowerShell.

### Option D: one specialized rule per (action, hidden digest)

This preserves shell semantics but defeats action deduplication: the rule name
is the action identity, and the hidden digest is edge-local.

| Topic                   | A: `$out`  | B: marker  | C: opt-in field | D: per-edge rule |
| ----------------------- | ---------- | ---------- | --------------- | ---------------- |
| POSIX command           | works      | works      | works           | works            |
| PowerShell payload      | impossible | impossible | works           | works            |
| Marker collision risk   | none       | present    | none            | none             |
| Manifest surface        | none       | new        | none            | none             |
| One rule per action     | yes        | yes        | yes             | no               |
| Existing action digests | unchanged  | unchanged  | unchanged       | unchanged        |

*Table 1: The four approaches against the constraints that decide them.*

## Decision outcome

Option C. The hidden path is delivered as a shell literal inside the payload,
never as Ninja syntax, so the existing escaping boundary is untouched and every
transport carries the value the same way.

Eligibility. An opted-in action may only be attached to an executable `phony`
edge with at least one explicit output. Every other shape is refused by one
graph preflight before either writer emits any text, with a typed
`NinjaGenError` naming the action identifier and the edge's outputs. The
refusal is fail-closed because `Action` is shared while `phony` and the output
shape are edge-local, and because the variable must have exactly one meaning.

Emission. For an eligible edge the generator:

1. Renders the action's recipe to `ShellText` exactly as the rule does, so
   command lists, scripts, and isolation keep their existing wrappers and
   failure-attribution indices.
2. Prepends a dialect-specific prelude. POSIX and Bash receive
   `NETSUKE_PHONY_OUT='<path>'; export NETSUKE_PHONY_OUT;` with the path
   single-quoted. PowerShell receives `$env:NETSUKE_PHONY_OUT = '<path>'` on
   its own line, with apostrophes doubled by the shared PowerShell literal
   encoder.
3. Passes the decorated text through the same transport renderer the rule uses,
   so the `printf %b` layers, the Windows Bash `-e -c` quoting, the UTF-16LE
   and Base64 encoding, the recipe size bound, and the response-file fallback
   all apply unchanged.
4. Writes the result as an edge-level `command` binding on the hidden statement
   only. The rule keeps its ordinary command, so it stays shared and every
   non-opted-in edge is unaffected.

Edge bindings in Ninja are evaluated eagerly against the file scope: inside an
edge-level `command`, `$in`, `$out`, `$rspfile`, and a variable declared on the
same edge all expand to the empty string. The override therefore contains
literal text only. When the transport needs a response file, the generator
writes `rspfile` and `rspfile_content` on the same statement with the literal
`<hidden>.netsuke-<action-id>.ps1` path baked into both the command and the
binding; when it does not, it clears both bindings with empty values so a
rule-level response file cannot survive. The binding order is fixed: `command`,
`rspfile`, `rspfile_content`, then the existing `restat`, `description`, and
`pool` bindings.

The depfile path itself stays literal. `Action.depfile` is escaped like every
other metadata field, so `$out.d` means a file named `$out.d`; a typed
hidden-output-relative depfile binding is recorded as follow-up work rather
than smuggled into this change. Each edge that writes a depfile must therefore
name a path that is unique to it, exactly as a shared rule required before.

`deps = gcc` remains the alternative for a recipe that can write a
Makefile-style depfile but cannot name the hidden output, which is the position
before this change: Ninja still requires the depfile and still parses its
targets, but it records the inputs in its dependency log against the hidden
output, so they order later builds. It is not a substitute for the reference.
It needs a depfile the recipe can write, and the build that records the inputs
cannot use them.

## Rationale

A reserved environment variable is the only carrier that is identical for every
shell and every transport. It is late-bound: the recipe text is fixed at IR
construction, and the value is supplied by the statement that is emitted. It
needs one optional field, leaves user text untouched, and is consistent with
the project's contract that recipe dollars are literal shell syntax.

The edge-level command override is what keeps action deduplication intact. The
alternative — building the prelude into the rule — cannot work, because one
rule serves edges with different hidden paths, and because the PowerShell
payload is encoded before Ninja could expand anything.

Determinism is preserved because the prelude is a pure function of the shell
selection and the hidden path, and the hidden path is a pure function of the
edge's output groups under the `netsuke-phony-v1` schema. Nothing about the
emission depends on iteration order, environment, clock, or host.

## Consequences

- A programmatic IR caller can name the hidden output from the recipe, so the
  depfile it writes records the path Ninja actually compares against. Ordering
  no longer depends on this: ADR-0084's translation records any depfile a
  hidden statement declares, and the second invocation orders the producer
  either way. The reference's remaining value is a truthful depfile target,
  which tools that derive that target from their output argument need.
  Real-Ninja tests pin both outcomes.
- An action that opts in hashes differently from one that does not, which is
  required: deduplication must not merge two actions that emit different text.
  An action that leaves the field at its default hashes exactly as before.
- The public `Action` struct gains a field, so an external struct literal keeps
  compiling only after it names the field. This is a source-compatibility break
  for embedders, accepted because the crate is pre-1.0 and the field has a
  documented default. The users' guide records the migration.
- Generated text changes only for graphs that opt in. Graphs that do not opt in
  keep byte-identical output.
- The hidden output stays unmaterialized. The prelude names the path; nothing
  creates it.

## Known risks and limitations

- The reserved variable shadows any user environment variable of the same name
  for the duration of that recipe. The name is documented as reserved.
- PowerShell execution is not covered on the Linux gate host. The encoding
  boundary is asserted by decoding the payload, which proves the prelude is
  present and correctly quoted, but not that Windows PowerShell resolves
  `$env:NETSUKE_PHONY_OUT` as expected. This gap is recorded rather than hidden.
- A recipe that opts in but is attached only to ineligible edges produces no
  output at all, because generation fails closed.
- Isolation is preserved by export rather than by re-exporting per entry: a
  POSIX subshell inherits the exported variable, and the isolated PowerShell
  parent sets it before launching any child. A recipe that explicitly clears
  its environment is outside the guarantee.
- The depfile path remains literal, so two edges sharing one action and one
  depfile path collide. A typed hidden-output-relative binding is follow-up
  work.
- The `deps` alternative still cannot order the build that records the
  discovered inputs.

## Follow-up work

- A typed depfile binding that resolves relative to the hidden output, so a
  shared action needs no per-edge literal path.
- Manifest-level access to the reference, if the manifest gains a depfile
  surface. That is a separate design and is explicitly out of scope here.
- A Windows CI lane that executes the PowerShell path end to end.

## Architectural rationale

The backend stays a mechanical translation of the IR: the opt-in is a fact
about an action, and the hidden path is derived from an edge, so the only new
information the emitter needs is which edges may receive the prelude. The
decision keeps that classification with `edge_metadata`, which already owns
which edges are lowered, and keeps the shell syntax with `recipe_shell`, which
already owns every transport. Nothing above the Ninja backend learns about
`.netsuke/phony`.
