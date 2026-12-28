# Netsuke manifest linter design

## Front matter

- **Status:** living. The v0.2.0 linter is a prototype: it is implemented and
  shipped behind `netsuke check`, but its rule set, default severities, and
  most of the contracts below are expected to change once the rules have been
  used against manifests their authors did not write. Roadmap phase 31 owns
  that feedback loop and the freeze that ends it. Rule identifiers are the
  exception: they are permanent from v0.2.0. Update this document as the phase
  progresses rather than treating it as a record of what was once decided. The
  linter compiles only under the off-by-default `lint` Cargo feature until
  v0.2.0, when the gate is planned to be removed; see the "Release gating"
  section of [ADR-056](adrs/adr-0056-manifest-linting-under-netsuke-check.md).
- **Scope:** the manifest linter — its rule model, compiler-stage hooks, rule
  identifiers, suppression contract, policy configuration, and output schemas.
- **Primary audience:** Netsuke contributors adding or changing lint rules, and
  operators wiring `netsuke check` into `make`, continuous integration (CI),
  editors, and agents.
- **Documents that take precedence:**
  - [ADR-056](adrs/adr-0056-manifest-linting-under-netsuke-check.md) owns the
    command
    placement, the findings-as-data output contract, and the sequencing that
    keeps rule prose in the registry for the prototype period.
  - [ADR-003](adrs/adr-0046-agent-consistent-human-first-cli.md) owns the
    command-line
    interface (CLI) doctrine this design conforms to.
  - [ADR-014](adrs/adr-0014-use-a-typed-ninja-text-escaping-seam.md) owns the
    Ninja escaping
    boundary that the migration rules police.
  - [users' guide](users-guide.md) is the source of truth for manifest syntax;
    this document never restates it normatively.
  - [linter rule reference](netsuke-linter-rules.md) is the source of truth for
    each shipped rule's identifier, category, default severity, and remediation.

## 1. Problem and product thesis

A `Netsukefile` is executable build configuration. Most of what makes one bad
is not a syntax error: it parses, it lowers to a valid graph, and it produces a
`build.ninja` that Ninja accepts. It then rebuilds the world on every
invocation, breaks on a machine whose `/bin/sh` is not `bash`, silently mangles
a shell variable the author meant to keep, or races because a target consumes
another target's output without declaring the edge.

Netsuke already rejects the manifests it can prove wrong. `IrGenError` covers
unknown rules, duplicate outputs, and cycles; `NinjaGenError` covers reserved
paths, unsupported characters, and unanalysable command lists. Everything
between "parses" and "provably wrong" is currently unpoliced, and that band is
where the expensive mistakes live.

The thesis is that a build-system compiler is the right place to host this
analysis, because it already has the artefacts a build-file linter would
otherwise have to reconstruct: an expanded manifest, a resolved recipe per
target, and a static dependency graph. A standalone YAML style checker cannot
tell an order-only directory dependency from a content dependency, cannot see
that a literal path in a recipe is another target's output, and cannot know that
`$$PATH` used to be the correct workaround and no longer is.

The linter is therefore a semantic analysis over Netsuke's own compiler stages,
not a text pass over YAML.

### 1.1 Prior art surveyed

Table: build-file linters surveyed, and what each contributed to this design

| Tool            | Shape                                                                   | What it contributed                                                                                                                                                                                                                                                                                                                |
| --------------- | ----------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `mbake`         | Makefile formatter plus a `validate` step that shells out to GNU `make` | Confirms the split this design makes explicit: `mbake`'s own rules are formatting rules (spacing, `.PHONY` placement, line continuations) and its only semantic check is delegating to the real parser. Its per-rule Boolean configuration file and its GNU error format influenced the policy table and the compact human output. |
| `checkmake`     | Makefile linter with named rules                                        | `minphony`, `phonydeclared`, and `timestampexpanded` are semantic rules over a parsed Makefile. Named rules over an already-parsed model is the model adopted here.                                                                                                                                                                |
| `hadolint`      | Dockerfile linter                                                       | Stable identifiers, per-rule severity, `--failure-threshold`, and inline `# hadolint ignore=<code>` suppression that names the rule. The failure-threshold concept is adopted as `--fail-on`.                                                                                                                                      |
| `buildifier`    | Bazel linter                                                            | `# buildifier: disable=<rule-name>` suppression scoped to the following statement, and self-describing kebab-case rule names rather than opaque codes. Both are adopted.                                                                                                                                                           |
| ShellCheck      | Shell linter                                                            | Directive comments carrying a rule identifier, and a per-rule documentation page reachable from every diagnostic. The `url` field on each finding serves the same purpose.                                                                                                                                                         |
| Clippy and Ruff | Rust and Python linters                                                 | Category metadata separate from the identifier, opt-in rule groups, and machine output that is a first-class product rather than a scraped rendering.                                                                                                                                                                              |

Two conclusions from the survey shaped the rule set. First, the highest-value
rules in every one of these tools are the ones that require a parsed model:
`checkmake`'s `phonydeclared` and `hadolint`'s `DL3020` are useful precisely
because they know what a phony target and a `COPY` directive are. Second, none
of these tools localizes its rule text; rule identifiers and remediation prose
are treated as versioned technical documentation. Netsuke follows both.

### 1.2 Evidence from real manifests

The first rule set was selected from defects present in Netsuke's own shipped
example manifests and from behaviour changes the project has already documented
as breaking. Every rule below cites the evidence that justified it.

Table: defects found in the repository's own example manifests

| Evidence                                                                                                                              | Manifest                                       | Rule it justifies                   |
| ------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------- | ----------------------------------- |
| `deps: ["{{ build_dir }}"]` on a chapter target, where `build_dir` is produced by a `mkdir` target                                    | `examples/writing.yml`                         | `directory-dep-not-order-only`      |
| `command: "cat input.txt \| tr 'a-z' 'A-Z' > output.txt"` on a target whose `name` is `output.txt` and whose `sources` is `input.txt` | `examples/hello-world/Netsukefile`             | `literal-recipe-path`               |
| `actions: - name: clean / command: "rm -f *.o app"`                                                                                   | `examples/basic_c.yml`                         | `builtin-clean-action`              |
| `script: \| feh {{ out_dir }} &`                                                                                                      | `examples/photo_edit.yml`                      | `background-job`                    |
| `combine` rule chaining two commands with `&&` in one scalar                                                                          | `examples/writing.yml`                         | `command-chain-not-list`            |
| `link`, `page`, and `index` rules with no `description`                                                                               | `examples/basic_c.yml`, `examples/website.yml` | `rule-without-description` (opt-in) |
| `run` and `clean` actions with no `description`, so `netsuke help targets` cannot describe them                                       | `examples/basic_c.yml`                         | `action-without-description`        |

Table: documented behaviour changes that leave a detectable stale workaround

| Evidence                                                                                                                                                                                                                     | Source                                                                                                      | Rule it justifies                              |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- | ---------------------------------------------- |
| "Existing manifests that wrote the former workaround `$$PATH` must change to `$PATH`; otherwise the shell receives `$$PATH`, whose first two dollars are its process identifier."                                            | [ADR-014](adrs/adr-0014-use-a-typed-ninja-text-escaping-seam.md)                                            | `manual-ninja-escape`                          |
| Beta3 lowered `$in` and `$out` in `script:` recipes to the edge's paths; beta4 made them shell variables in both recipe kinds, so a script written for the old expansion now reads unset shell variables instead of failing. | `src/ir/cmd_interpolate/mod.rs`, [ADR-0034](adrs/adr-0034-preserve-script-in-and-out-as-shell-variables.md) | `legacy-placeholder`                           |
| "The v0.1.0-beta2 `script` implementation invokes `/bin/sh -e`; it is not currently a portable PowerShell abstraction."                                                                                                      | [users' guide](users-guide.md#rules-and-recipes)                                                            | `bashism`                                      |
| "Serial lists containing two or more dependencies require Ninja 1.10 or newer", so a serial list shorter than that is inert.                                                                                                 | [users' guide](users-guide.md#run-direct-dependencies-serially)                                             | `serial-order-without-deps`                    |
| "`phony` targets are always considered out of date, while `always` targets are regenerated even if their inputs are unchanged."                                                                                              | `src/ast/target.rs`                                                                                         | `redundant-always`, `phony-dep-of-file-target` |

## 2. Constraints

These are assumed by every later section rather than re-justified.

1. **No new top-level noun.** `check` is already in the canonical command
   vocabulary and is listed as unbuilt work in roadmap task 3.15.1. The linter
   is that command. See
   [ADR-056](adrs/adr-0056-manifest-linting-under-netsuke-check.md).
2. **Non-interactive and deterministic.** No prompts, no network, no clock, and
   no dependence on terminal capabilities for the analysis itself. Two runs
   over the same manifest and configuration produce byte-identical findings in
   a fixed order.
3. **No reparsing.** Rules consume the compiler's own artefacts. The single
   exception is the span index in section 4, which reads the source once to
   recover positions the typed manifest does not retain.
4. **Findings never mutate anything.** `netsuke check` has no `--fix`. Automated
   rewriting of an executable manifest is out of scope for v0.2.0.
5. **The linter must not duplicate a hard error.** Anything `IrGenError`,
   `NinjaGenError`, or the manifest parser already rejects is out of scope; a
   lint rule that fires only on a manifest that cannot compile is dead code.
6. **Bounded output.** Every list the command emits is bounded and reports its
   own truncation.

## 3. Architecture

### 3.1 Stage hooks

The linter binds to four points. The following description precedes the diagram
for screen-reader users: the manifest source text flows into a span index and,
in parallel, through the existing compiler stages; each of the first three lint
stages consumes the artefact produced immediately above it, a fourth stage
inspects the suppression directives themselves, and all four feed one finding
sink.

Figure: the linter's four stage hooks over the compiler pipeline

```mermaid
flowchart TD
    SRC["Netsukefile source text"]
    IDX["Span index (saphyr events)"]
    DOC["Authored document (spanned tree)"]
    AST["NetsukeManifest (expanded, rendered)"]
    IR["BuildGraph"]
    S1["Stage 1: document rules"]
    S2["Stage 2: manifest rules"]
    S3["Stage 3: graph rules"]
    S4["Stage 4: directive rules"]
    SINK["Finding sink"]
    SRC --> IDX --> DOC --> S1 --> SINK
    SRC --> AST --> S2 --> SINK
    AST --> IR --> S3 --> SINK
    DOC --> S4 --> SINK
    DOC -. span resolution .-> S2
    DOC -. span resolution .-> S3
```

Stage 1, **document rules**, sees the manifest exactly as the author wrote it:
templates unexpanded, `foreach` unrolled to nothing, every scalar carrying its
source span. This is the correct stage for anything about authored text — a
stale `$$`, a bashism, a literal path that should have been `{{ outs }}` — and
for anything that must not see rendered output, such as unused-variable
analysis, which needs the template references that rendering consumes.

Stage 2, **manifest rules**, sees `NetsukeManifest` after `foreach` and `when`
expansion and after Jinja rendering. This is the correct stage for anything
about resolved identity: which rules are referenced, which recipes are
duplicates, which dependency appears twice under two different keys.

Stage 3, **graph rules**, sees `BuildGraph`. This is the correct stage for
anything about the lowered edge set: reachability from the defaults, and
whether a recipe consumes an output it has not declared a dependency on.

Stage 4, **directive rules**, sees the suppression directives together with how
many findings each one silenced. It runs after the other three, because a rule
that reports on a directive that suppressed nothing cannot know that until the
rules it names have run. Section 6 describes the three rules that bind here.

A rule binds to exactly one stage. Where a property is observable at more than
one stage, the rule binds to the earliest stage that can decide it, because
earlier stages have better provenance.

### 3.2 Module layout

```plaintext
src/lint/
├── mod.rs          entry points: analyse (public), analyse_checked (crate-private)
├── collection/     command-wide allowance for raw findings and their text
├── engine/         stage execution, ordering, suppression application
├── rule/           the rule interface
│   ├── mod.rs      RuleMeta, Category, Stage, and the four stage traits
│   ├── report.rs   plain rule reports handed to telemetry
│   └── sink.rs     FindingSink, which charges the collection allowance
├── registry/       the static rule table and lookup by identifier or category
├── finding/        framework-neutral Finding and presentation data
├── severity/       Severity, FailOn, and their parsing
├── policy/         resolved per-rule severity from selectors
├── document/       the spanned authored document
│   └── build/      saphyr event stream to spanned tree
├── scalar_span/    narrowing scanner-reported scalar spans
├── resolve/        best-effort span resolution for stages 2 and 3
├── suppress/       directive scanning and block scoping
├── report/         bounding, counting, and threshold summaries
├── telemetry/      tracing and metrics adapter for rule reports
└── rules/          one module per category, rules colocated with their tests
    ├── graph/      graph-stage rules
    │   └── recipes/  recipe-scan cache, scan budget, and delegation index
    ├── recipes/    shared walk over authored recipes and match reporting
    └── shellscan/  quote-aware shell matching
        └── needles.rs  one-pass matcher over indexed candidate needles
```

Each directory module keeps its tests in a `tests.rs` beside its `mod.rs`.

Rules live in per-category modules rather than one file per rule so that a
category's shared helpers — shell tokenization, path-word matching — stay
adjacent to the rules that use them, following the repository's
group-by-feature convention.

`src/lint/finding/mod.rs` is framework-neutral: it owns the linter's finding,
location, and presentation data without depending on a diagnostic or
publication framework.

`src/lint/telemetry/` is the one exception to that neutrality: it is the
adapter that translates a rule's plain `RuleReport` into a structured `tracing`
warning and a bounded `metrics` counter. The decision is deliberate: rules
never emit telemetry, the engine hands each report to the adapter, and the rest
of the lint core — findings, policy, the engine's control flow, and the
suppression model — continues to name no reporting framework. Keeping the
adapter in the lint domain, rather than in the runner, lets every rule's
telemetry share one closed vocabulary and one set of bounded labels.
`src/runner/check/diagnostics/mod.rs` is the runner-owned `miette` adapter that
combines those findings with the manifest source for human diagnostics.
`src/runner/check/documentation/mod.rs` alone owns the published rule-reference
URL and derives section links from the stable rule names retained by the lint
domain. Runner output adapters may use this helper; the lint domain exposes no
public URL API or publication details.

## 4. Source provenance

`NetsukeManifest` retains no source positions. YAML is parsed straight into a
`serde_json::Value`, `foreach` expansion rewrites that tree, and typed
deserialization discards everything but the values. Positions survive only
inside `serde_saphyr`'s parse error, and only for the first stage.

The linter therefore reads the source a second time, but not to reinterpret it.
`src/lint/document/build/mod.rs` streams the source through
`granit_parser::Parser`, the parser `serde_saphyr` itself uses and resolved to
the same version, which yields `(Event, Span)` pairs, and assembles a spanned
tree: every scalar, sequence, and mapping node carries the byte range it
occupies. This is a position index over the same bytes `serde_saphyr` consumed,
read by the same grammar, not a second opinion about their meaning. By the time
the index is built the compiler has already accepted the manifest and lowered
it to a graph, so a failure here is a disagreement between the two readers, not
a failed manifest parse: `lint::analyse` returns `ParseFailure` without running
any rule, and `netsuke check` reports it as a source-indexing failure naming
the line where the readers diverged.

Span availability by stage:

- **Stage 1** always has an exact span, because every value a rule inspects is a
  node in the spanned tree.
- **Stages 2 and 3** resolve spans through `resolve/mod.rs`, which maps a
  manifest item back to its authored node in two steps. Positional
  correspondence is used only when a section declares no `foreach` and its
  expanded length equals its authored length; equal lengths alone are not
  enough, because a `foreach` over one element keeps the count while changing
  which item is which. Otherwise the resolver matches on the authored `name`
  scalar when that scalar is literal. When neither succeeds, the finding is
  emitted without a span and names the target, rule, or action instead.

This is deliberately conservative. A wrong span is worse than no span: it sends
a reader to the wrong line and, because suppression is span-scoped, it would
let a directive on one target silence a finding about another. `resolve/mod.rs`
returns `None` rather than guessing.

## 5. Rule model

### 5.1 Identity

A rule is identified by a stable, self-describing, kebab-case name that is
unique across every stage and category, for example
`directory-dep-not-order-only`.

The name is the identifier used in policy configuration, in suppression
directives, in `--explain`, in the rule reference documentation, and in the
`rule` field of the JSON output. It never changes. A rule that is retired keeps
its name reserved; a rule whose meaning changes materially gets a new name.

Category is metadata, not part of the identifier, so that recategorizing a rule
does not invalidate a configuration file or a suppression comment. This is the
one place this design departs from Ruff, whose codes embed the category.

The runner's diagnostic adapter projects each finding to a miette diagnostic
code of the form `netsuke::lint::<name_in_snake_case>`, matching the existing
convention for Netsuke diagnostic codes, and a `url` pointing at the rule's
section in the rule reference.

### 5.2 Metadata

```rust,no_run
pub struct RuleMeta {
    pub name: &'static str,
    pub category: Category,
    pub default_severity: DefaultSeverity,
    pub summary: &'static str,
    pub rationale: &'static str,
    pub remediation: &'static str,
}
```

`summary` is the one-line diagnostic message template. `rationale` explains why
the construct is a problem and `remediation` states the canonical alternative;
both are printed by `--explain` and both appear verbatim in the rule reference
documentation, which a contract test checks against the same registry in both
directions. Keeping all three in the registry is what makes the documentation
provably complete rather than aspirationally complete.

`DefaultSeverity` is either `On(Severity)` for a rule that runs unless
disabled, or `Off` for a rule that runs only when a policy selector enables it.
The `Off` bucket is reserved for rules that encode a project convention rather
than a defect: `unreachable-target` is `Off` because building a target by name
without declaring it a default is a legitimate workflow, and
`rule-without-description` is `Off` because descriptions are a house style, not
a correctness property.

### 5.3 Stage traits

```rust,no_run
pub trait DocumentRule: Sync {
    fn meta(&self) -> &'static RuleMeta;
    fn check(&self, doc: &Document, sink: &mut FindingSink<'_>);
}

pub trait ManifestRule: Sync {
    fn meta(&self) -> &'static RuleMeta;
    fn check(&self, ctx: &ManifestContext<'_>, sink: &mut FindingSink<'_>);
}

pub trait GraphRule: Sync {
    fn meta(&self) -> &'static RuleMeta;
    fn check(&self, ctx: &GraphContext<'_>, sink: &mut FindingSink<'_>);
    fn check_reporting(
        &self,
        ctx: &GraphContext<'_>,
        sink: &mut FindingSink<'_>,
    ) -> Option<RuleReport> {
        self.check(ctx, sink);
        None
    }
}

pub trait DirectiveRule: Sync {
    fn meta(&self) -> &'static RuleMeta;
    fn check(&self, ctx: &DirectiveContext<'_>, sink: &mut FindingSink<'_>);
}
```

`FindingSink` is bound to one rule for the duration of that rule's `check`, so
a rule cannot attribute a finding to a different rule, and the engine — not the
rule — stamps the severity resolved from policy. `GraphRule::check_reporting`
is the defaulted reporting hook: a rule returns findings through the sink and
may additionally return a `RuleReport` carrying a `ScanOutcome` (limit,
admitted bytes, targets visited, incomplete). The engine passes the report to
the telemetry adapter; rules never call `tracing` or `metrics` themselves. A
rule states what it found and where; it does not decide how loudly to say it.

`ManifestContext` and `GraphContext` carry the artefact plus the span resolver
and the authored document, so a stage-2 or stage-3 rule can offer source
context without reparsing. `DirectiveContext` carries the directives and, per
directive, how many findings it silenced, counted before suppression is applied
so a directive that did its job is recorded as used even though its finding
never reaches the output.

### 5.4 Findings and ordering

A finding carries the rule name, the resolved severity, a message, and a
location: a span with a label and optional secondary spans, a symbolic
identifier when no span can be resolved, or a *global* anchor for a
manifest-wide notice. A global finding's span is a reporting anchor, not an
affiliation: a node-scoped directive never suppresses it (section 6), and a
bounded report cannot drop it ahead of ordinary findings.

Findings are sorted by rank (global first, then spanned, then symbolic), then
by span start, then by symbolic identifier, then by rule name, then by message,
so output is stable across runs and across the hash-map iteration orders inside
`BuildGraph`. Ranking global findings ahead of the others keeps a manifest-wide
notice ahead of an ordinary finding that shares its byte-zero anchor; within a
rank, position orders a report top to bottom, and symbolic findings sort after
every positioned one.

### 5.5 Rule delegation analysis

A stage-2 rule sees the expanded manifest, where a target's recipe may select a
named rule, and a selected rule may itself delegate to further rules. Until the
resolved-operation migration (roadmap task 26.2.2) settles delegation, a rule
that interprets delegated command text — `directory-dep-not-order-only` — must
classify the named rules itself.

Classification is a reachability question over the rule delegation graph: a
rule resolves to a directory when some delegation path from it reaches a recipe
whose every command is `mkdir`. `src/lint/rules/caching/classify.rs` answers it
for every rule in one iterative pass. It scans each delegation entry once,
seeds the rules whose own recipe creates a directory, and propagates the
positive answer backwards over reverse edges. A shared subgraph is therefore
classified once regardless of how many delegation paths enter it, and a
negative answer is final only when propagation drains: while any branch
remains, the answer could still flip. Cycles need no special case because the
result set is also the visited set, and the reverse search uses an explicit
work stack rather than recursion, so delegation depth does not consume the call
stack.

The pass spends a work budget derived from the rule section: two units per
declaration and two per delegation entry. A correct pass therefore always
completes; only a traversal that repeats work can exhaust the budget. The
classifier reports exhaustion as an explicit result, and its caller decides the
fallback: `directory-dep-not-order-only` keeps the positive rules proved so
far, which can suppress findings but cannot invent them. The budget is a
defence against a future traversal regression, not a limit on supported
manifests.

Exhaustion returns the stopping stage, budget, rule count, and classified count
in a `ClassificationIncomplete` rule report. The rule keeps the partial result
conservatively and hands the report to the engine, which passes it to the
telemetry adapter; that adapter emits one structured `tracing::warn!` event
with those fields and the operation name. The event carries no rule names,
manifest text, or command strings. A maintainer who sees it should treat the
classifier as having regressed into repeated traversal and inspect the pass.
The derived budget means a correct pass cannot emit it, so no supported
manifest triggers the warning; tests drive the rule's reporting path and the
adapter through the same registry, level filter, and formatting layer the
binary installs, and exercise the binary's startup collection path.

## 6. Suppression

Suppression is narrow by construction: a directive names one or more rules and
must state a reason. There is no blanket disable comment and no `all` selector.

```yaml
targets:
  # netsuke-lint: allow background-job -- the previewer is intentionally detached
  - name: preview
    script: |
      feh processed &
```

Grammar:

- `# netsuke-lint: allow <rule>[, <rule>…] -- <reason>` suppresses the named
  rules within one node.
- `# netsuke-lint-file: allow <rule>[, <rule>…] -- <reason>` suppresses the
  named rules for the whole file. It exists because findings that cannot be
  resolved to a span cannot be suppressed by a scoped directive.

Scoping follows YAML indentation rather than the node tree, because that is how
a reader sees the file:

- A directive with manifest content before it on the same line governs that
  line's declaration, together with every following line indented further.
- A directive alone on its line governs the declaration starting at the next
  line that is neither blank nor another comment, on the same terms. A run of
  directives above one declaration therefore all govern that declaration.
- A finding is suppressed when its span begins inside the governed block. The
  test turns on where the finding starts rather than on whether its whole span
  fits, because a collection node's reported span can run past its own
  declaration, and an over-wide end should not let a finding escape a directive
  that plainly governs it.
- A node-scoped directive never suppresses a `Location::Global` finding. Its
  span is only a reporting anchor, so treating it as an affiliation would let a
  directive at the anchor hide a manifest-wide notice. Only a file-scoped
  `netsuke-lint-file` directive that names the rule can suppress one; the
  incomplete-analysis notice of `undeclared-target-input` is the first finding
  to rely on this rule.

A `#` inside a quoted or block scalar is not a directive. The scanner knows
this because it consults the span index from section 4: a `#` inside any
scalar's span is content. This is why the suppression scanner is span-aware
rather than line-based, and it is the reason `script: |` blocks containing
shell comments do not accidentally disable rules.

Three rules police the directives themselves, so that suppression cannot rot
silently:

- `unknown-suppression` fires when a directive names a rule that does not exist,
  which catches typos and rules removed by an upgrade.
- `suppression-without-reason` fires when a directive omits the `--` reason.
- `unused-suppression` fires when a directive suppressed nothing, which catches
  a suppression left behind after the underlying problem was fixed.

`unused-suppression` is itself suppressible by a file-level directive, because
a manifest shared across platforms can legitimately carry a directive that is
inert on the current host.

## 7. Policy configuration

Policy is expressed by one repeatable selector rather than a family of
enable/disable/severity flags:

```text
--rule <NAME>=<SEVERITY>
```

`NAME` is a rule name or a category name; `SEVERITY` is `off`, `advice`,
`warning`, or `error`. Selectors apply in order, so a category selector
followed by a rule selector narrows it:

```sh
netsuke check --rule clarity=off --rule literal-recipe-path=error
```

Setting a severity on an `Off`-by-default rule enables it. Setting `off` on any
rule disables it. An unknown name is an error, not a warning, so a typo in CI
configuration fails loudly instead of silently widening or narrowing the run.

`--fail-on <SEVERITY>` sets the threshold at which findings become a command
failure. It accepts `error` (the default), `warning`, `advice`, or `never`.

Both flags layer through the existing OrthoConfig precedence, so a project can
fix its policy in `netsuke.toml`:

```toml
[cmds.check]
rule = ["clarity=off", "unreachable-target=warning"]
fail_on = "warning"
```

Nothing about policy resolution consults the environment beyond that precedence
chain, reads the terminal, or varies with time.

## 8. Command surface

`netsuke check` analyses the manifest selected by the existing root `--file` and
`--directory` flags. It adds four flags and no new top-level noun:

Table: flags added by `netsuke check`

| Flag                     | Purpose                                                                                                                                                                                            |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--rule <NAME=SEVERITY>` | Repeatable policy selector, described in section 7.                                                                                                                                                |
| `--fail-on <SEVERITY>`   | Threshold at which findings fail the command.                                                                                                                                                      |
| `--limit <N>`            | Maximum findings reported, keeping the first in source order. `0` disables the limit and reports every finding. The verdict is decided before bounding, so truncation never changes the exit code. |
| `--explain [NAME]`       | Print the rule reference for one rule, or the whole catalogue when no name is given, instead of analysing a manifest.                                                                              |

`--explain` is a mode of `check` rather than a top-level `explain` command
because the roadmap defers that noun until it has a clear user-facing workflow,
and because rule documentation is only meaningful in the context of the command
that produces the findings.

## 9. Output contracts

### 9.1 Human output

Findings render through the existing miette reporter, so they inherit source
snippets, the project's colour, emoji, and accessibility policies, and the same
visual grammar as every other Netsuke diagnostic. A summary line follows,
stating the count at each severity and any truncation.

Machine consumers — editors, CI, and agents — use `--json`. This design does
not add a second human format for them to scrape, in keeping with ADR-003's
rule that `--json` is the only structured result mode.

### 9.2 JSON output

`netsuke --json check` emits exactly one document, using the shared envelope.
The per-finding object is the existing diagnostic entry shape, so a consumer
parses one finding representation regardless of which branch it arrives in.

When no finding reaches the failure threshold the command succeeds and writes a
result document to stdout:

```json
{
  "schema_version": 1,
  "generator": { "name": "netsuke", "version": "0.1.0-beta2" },
  "result": {
    "command": "check",
    "status": "pass",
    "fail_on": "error",
    "summary": {
      "error": 0, "warning": 1, "advice": 0,
      "reported": 1, "suppressed": 1, "omitted": 0
    },
    "truncated": false,
    "findings": [
      {
        "message": "depends on the directory `build` through `deps`",
        "code": "netsuke::lint::directory_dep_not_order_only",
        "severity": "warning",
        "help": "Move the directory to `order_only_deps`, which guarantees it exists first without tracking its timestamp.",
        "url": "https://github.com/leynos/netsuke/blob/main/docs/netsuke-linter-rules.md#directory-dep-not-order-only",
        "causes": [],
        "source": { "name": "Netsukefile" },
        "primary_span": {
          "label": "directory-dep-not-order-only",
          "offset": 412, "length": 14,
          "line": 24, "column": 7, "end_line": 24, "end_column": 21,
          "snippet": "      - \"{{ build_dir }}\""
        },
        "labels": [],
        "related": []
      }
    ]
  }
}
```

When a finding reaches the threshold the command fails and writes a diagnostic
document to stderr with stdout empty, preserving the existing envelope
invariant. The document holds one top-level diagnostic — the threshold summary
— whose `related` array carries the same finding objects in the same order:

```json
{
  "schema_version": 1,
  "generator": { "name": "netsuke", "version": "0.1.0-beta2" },
  "diagnostics": [
    {
      "message": "Lint findings reached the error threshold: 1 of 3 reported.",
      "code": "netsuke::lint::threshold_exceeded",
      "severity": "error",
      "help": "Fix the reported findings, adjust --rule, or relax --fail-on.",
      "related": ["…one entry per finding, same shape as result.findings…"]
    }
  ]
}
```

A consumer reads `result.findings` when present and `diagnostics[0].related`
otherwise. Both arrays are bounded by `--limit`. A passing document states
truncation in `result.truncated`; a failing one states it through the threshold
message, whose two counts both span the whole run, so a `related` array shorter
than the reported count is a truncated one.

`netsuke --json check --explain` emits a result document whose `result.command`
is `check-explain` and whose `result.rules` array carries the registry: name,
category, stage, default severity, diagnostic code, summary, rationale,
remediation, and documentation URL for every rule. This is the catalogue an
editor or agent reads to build a rule picker without scraping prose.

### 9.3 Exit codes

`netsuke check` exits `0` when no finding reaches the failure threshold and `1`
when one does, matching Netsuke's current binary exit model. A failure to
analyse — missing manifest, parse error, unknown rule name — is an ordinary
command error and also exits `1` with a diagnostic document. The forthcoming
exit-code taxonomy in roadmap task 3.15.5 will separate these classes; this
design does not pre-empt it.

## 10. The first rule set

The rule reference in [netsuke-linter-rules.md](netsuke-linter-rules.md) is the
normative list. A contract test checks it against the registry in both
directions, so it can neither omit a shipped rule nor document one that does
not exist. The summary below groups the first set by the concern it addresses.

Table: the v0.2.0 rule set

| Rule                           | Stage     | Category    | Default | Concern                                                                              |
| ------------------------------ | --------- | ----------- | ------- | ------------------------------------------------------------------------------------ |
| `manual-ninja-escape`          | document  | migration   | warning | Stale pre-v0.1.0 `$$` workaround now reaching the shell as a literal `$$`.           |
| `legacy-placeholder`           | document  | migration   | warning | `script:` still relying on the `$in`/`$out` path substitution beta3 performed.       |
| `literal-recipe-path`          | document  | clarity     | warning | Recipe repeats a declared output or source path instead of `{{ outs }}`/`{{ ins }}`. |
| `command-chain-not-list`       | document  | clarity     | advice  | Scalar `command` chaining with `&&` where an ordered list is the canonical form.     |
| `bashism`                      | document  | portability | warning | Construct that `/bin/sh -e` does not portably support.                               |
| `background-job`               | document  | determinism | warning | Recipe detaches a process, so completion no longer means the work finished.          |
| `recursive-build-invocation`   | document  | determinism | warning | Recipe invokes `netsuke`, `make`, or `ninja`, defeating the single static graph.     |
| `builtin-clean-action`         | document  | redundancy  | advice  | Handwritten `clean` action duplicating `netsuke clean`.                              |
| `serial-order-without-deps`    | document  | redundancy  | advice  | `dependency_order: serial` with fewer than two `deps`, which is inert.               |
| `redundant-always`             | document  | redundancy  | advice  | `always` on a target that is already phony.                                          |
| `action-without-description`   | document  | clarity     | advice  | Action invisible to `netsuke help targets` discovery.                                |
| `rule-without-description`     | document  | clarity     | off     | House style: every rule carries Ninja progress text.                                 |
| `unused-var`                   | document  | hygiene     | warning | Global `vars` entry no template references.                                          |
| `unused-macro`                 | document  | hygiene     | warning | Declared macro never called.                                                         |
| `unused-rule`                  | manifest  | hygiene     | warning | Declared rule no target or action references.                                        |
| `duplicate-rule-recipe`        | manifest  | redundancy  | warning | Two rules with identical recipes that should be one rule.                            |
| `redundant-dependency`         | manifest  | redundancy  | advice  | Same path declared under more than one dependency key.                               |
| `phony-dep-of-file-target`     | manifest  | caching     | warning | File target depends on an always-dirty phony target.                                 |
| `directory-dep-not-order-only` | manifest  | caching     | warning | Directory-producing target used as a content dependency.                             |
| `undeclared-target-input`      | graph     | correctness | warning | Recipe consumes another target's output without declaring the edge.                  |
| `unreachable-target`           | graph     | clarity     | off     | Target reachable from no default and no other target.                                |
| `unknown-suppression`          | directive | suppression | warning | Directive names a rule that does not exist.                                          |
| `suppression-without-reason`   | directive | suppression | warning | Directive omits its `--` reason.                                                     |
| `unused-suppression`           | directive | suppression | advice  | Directive suppressed nothing.                                                        |

## 11. Testing strategy

Every rule ships three tests at minimum: a positive case that must fire, a
negative case that must not, and a suppression case proving the directive
silences it and that removing the reason produces `suppression-without-reason`.
These live beside the rule module.

Beyond the per-rule floor:

- A registry contract test asserts that every rule name is unique, that every
  rule appears in the rule reference document, and that the document contains
  no section for a rule that does not exist.
- Property tests over generated manifests assert the engine invariants that are
  not rule-specific: findings are ordered deterministically, a suppression
  directive never suppresses a finding outside its node, `--limit` never
  changes which findings would have been reported before truncation, and the
  resolved severity of a finding equals the policy for its rule.
- Snapshot tests pin the human rendering and both JSON branches.
- Behavioural tests exercise `netsuke check` end to end through the binary,
  including the exit code and the stdout/stderr split in JSON mode.
- The repository's own example manifests are linted by a test, which both
  documents the rules against real input and prevents the examples from
  regressing once they are fixed.

## 12. Risks and trade-offs

**False positives are the main risk.** A linter that cries wolf gets disabled
wholesale, which is worse than not shipping it. Three mitigations: rules that
depend on a project convention default to `Off`; rules that need a heuristic —
`literal-recipe-path`, `undeclared-target-input` — match on word boundaries
against paths the manifest itself declares, never on free text; and any rule
that cannot resolve a span reports the symbolic location rather than guessing.

**Span resolution is best-effort for stages 2 and 3.** A `foreach` manifest may
produce findings without source context. The alternative — threading provenance
through `foreach` expansion — is a change to the compiler's hot path for the
benefit of a diagnostic, and is deferred until evidence says the missing spans
actually hurt.

**Rule text is not localized yet.** Rule prose will move to the Fluent
catalogues under roadmap step 31.2, keyed by the rule's stable name; rule
identifiers never move, because they are values a user types and a machine
matches. The command's framing text — help, summary, threshold message, and
errors — is already localized.
[ADR-056](adrs/adr-0056-manifest-linting-under-netsuke-check.md) records why
the prose migration waits for the rule set to settle.

**The rule set will grow faster than the engine.** The registry is a static
table and adding a rule touches the table, one category module, the rule
reference, and three tests. Nothing about adding a rule requires touching the
CLI, the output schema, or the localization catalogues, which is the property
that keeps the growth cheap.

**Recipe scanning is bounded.** `undeclared-target-input` indexes the graph's
file outputs once, tokenizes each distinct recipe text once, and replays that
answer for every action and target that resolves to the same text. A cumulative
budget bounds the bytes one check may scan, the bytes of matched paths it may
replay into findings, and the labels and message text it stores; a refusal
stops further target visits. When the budget is exhausted, the rule anchors an
incomplete-analysis notice at the document start, so a bounded report cannot
drop it, rather than continuing. The notice is a global finding and sorts ahead
of every other finding, so neither a node-scoped suppression directive nor a
bounded report can hide it; only the file-scoped `netsuke-lint-file` directive
can. The budget covers that rule's matching and replay only: manifest
expansion, graph lowering, dependency traversal, and every other rule have
their own costs.

Delegated rule names are resolved through an index built once per check rather
than a linear scan per visit, and each visit's name bytes are charged before
the lookup. A duplicated rule name keeps its first declaration, preserving the
behaviour the characterization suite pins; `POL-RULE-PRECEDENCE` records that
disagreement with lowering and defers its removal.

## 13. Rejected alternatives

1. **Standalone YAML checker.** A checker that only reads YAML cannot
   distinguish semantic cases such as order-only directory dependencies or a
   recipe path that names another target's output. It would duplicate the
   compiler's interpretation and lose the provenance available at its stages.
2. **A new top-level command.** A `netsuke lint` noun was rejected because
   `check` is already the canonical roadmap vocabulary for validation without
   side effects; adding a synonym would violate the command vocabulary policy.
   Putting linting behind `generate --lint` was also rejected because it would
   couple validation to Ninja generation and its artefact output.
3. **Threading provenance through the compiler.** Carrying source spans through
   `foreach` expansion and typed deserialization would change the compiler's
   hot path for the benefit of diagnostics. The linter instead builds a
   best-effort source index from the same bytes and abstains when a later-stage
   span cannot be resolved, because a wrong span is worse than no span.

## 14. Future extension points

- **Structured command syntax (v0.2.0).** When recipes can be expressed as
  structured commands rather than shell text, `bashism`,
  `command-chain-not-list`, and `background-job` gain a stronger remediation
  target, and a new rule can prefer the structured form outright.
- **Git-aware change detection (v0.3.0).** Once Netsuke knows which inputs are
  tracked, `undeclared-target-input` can be extended to untracked inputs, and a
  new caching rule can flag recipes that read files outside the declared graph.
- **Dependency and provider configuration (v0.3.0).** The issue's
  "ambiguous or weakly reproducible provider configuration" family has no rules
  in v0.2.0 because the manifest cannot yet express providers. The stage-2 hook
  is where those rules will bind.
- **Editor integration.** The JSON catalogue from `--explain --json` and the
  per-finding span data are together sufficient for a language server; nothing
  further is needed from this design.
- **Autofix.** Several rules have a mechanical remediation. A `--fix` mode would
  need a span-preserving YAML rewriter, which is a separate project.

## Command finding collection

The command uses `analyse_checked` and shares one `collection::Budget` across
document, manifest, graph and both directive passes. The sink admits up to
65,536 raw findings and 16 MiB of logical UTF-8 message and symbol bytes. Use
`bytebudget` for the text charge and a separate count for findings. Record the
first refusal and discard the incomplete result before publishing. Suppression
and the report limit cannot restore either allowance. Public `analyse` and
`engine::run` retain their existing unbounded collection contract for callers
that control the input.

Bound recipe names before formatting each match. Keep a UTF-8 prefix and the
ellipsis within 64 bytes. This leaves source spans intact. Repeated shell
matches stop as soon as the sink refuses.

`Item::label` cuts the name with `str::floor_char_boundary` rather than calling
`terminal_text::bound_scalars`. That helper bounds Unicode scalar values and
expects already-sanitized text, whereas this contract is 64 bytes of the
authored name. `bound_target_name`, private to `runner::process`, does bound
bytes, but it escapes and quotes the name for terminal output. A lint message
keeps the authored text, so the rule does not depend on the runner for it.

The text allowance covers only retained messages and detached location symbols.
It does not charge allocator overhead, transient rule data or the source index.
Two further costs fall outside it:

- Scanner temporaries. The shell scanners build quote masks, segment lists,
  match vectors and offsets for a whole fragment before the sink sees the first
  match, so these grow with the fragment rather than with the allowance.
- JSON source locations. Both output branches share the runner's
  [indexed source](../src/runner/check/diagnostics/indexed_source/mod.rs)
  across the findings of one check. A zero-context read builds the index on
  first use. Each complete KiB adds one checkpoint containing the line number
  and the byte offset of its start. A lookup scans fewer than 1024 bytes per
  endpoint even on one long line. The command's finding ceiling still applies
  with `--limit 0`.

The index belongs to the runner's miette adapter. Miette counts byte columns
and recognizes lone carriage returns as well as LF and CRLF. The lint
document's LF-based line table has different semantics. Use `memchr` to find
terminators and count a CRLF only at its LF, even across a checkpoint. Pass
requests for surrounding lines through to miette.

The JSON renderer takes a label's source name, coordinates and snippet from one
read. An unknown suppression can produce one finding per rule over the same
directive. Graph analysis can report several undeclared inputs over one target.
Findings sort by offset, so the
[document projection](../src/diagnostic_json/projection.rs) keeps the previous
window. It reuses the first line and end position only for the same borrowed
bytes, range, line and column. Each label still determines its own name,
primary status and snippet charge. The allowance is 1024 UTF-8 bytes per
snippet and 256 KiB per document, counting both copies of a primary snippet.
Exhausting it leaves the source offsets and lengths intact.

After one source scan, the work comprises two bounded lookups per label plus
the bytes in windows that miss this cache. Distinct overlapping ranges and
non-consecutive repetitions can still charge the same bytes more than once. A
loose upper bound on window bytes is the source allowance times 65,536
findings, or 256 GiB with the default 4 MiB source allowance. This bounds
cumulative input to the calculations, not memory retained. The reported
`manual-ninja-escape` spans cover two bytes each. Custom providers control
their own read costs and window sizes.

The `bashism`, `background-job` and migration rules report through
`recipes::report_matches`, which formats one message per fragment (and per
construct) and copies it into each retained finding. A rule belongs on this
helper only when every match in a fragment shares one message.
`recursive-build-invocation` names the invoked tool per match and therefore
does not use it.

`check` lowers recipes for the host's default shell, PowerShell on Windows and
POSIX elsewhere. The document rules scan the authored text with the POSIX-style
scanner on every host, so binary tests of these rules use recipes that both
lowerings accept.
