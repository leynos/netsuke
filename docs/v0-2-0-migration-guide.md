# Migration guide: v0.1.x to v0.2.0

## Who should read this

Read this guide when upgrading from v0.1.x to v0.2.0. For command-line users
two changes are observable: `netsuke check` becomes standard, and macro fields
must stay inside their declaration. A manifest that works under v0.1.0 needs no
edit to build unless a macro's `signature` or `body` closes that declaration. A
very large one can be
[refused by `netsuke check`](#2-handle-the-netsuke-check-collection-limit).
Rust callers should also read
[Handle the HTML renderer's size limits](#4-handle-the-html-renderers-size-limits)
if they render graphs directly, and
[Handle typed manifest failures](#5-handle-typed-manifest-failures) if they
inspect manifest load errors.

Readers upgrading straight from a v0.1.0 beta should also note the three
changes below that arrived after beta4 and shipped in v0.1.0. They are repeated
here because a direct upgrade skips the v0.1.0 release; follow the
[v0.1.0 migration guide](v0-1-0-migration-guide.md) for the complete list.

## Impact at a glance

| Priority | Area                                | What to do                                                  |
| -------- | ----------------------------------- | ----------------------------------------------------------- |
| Optional | `netsuke check`                     | Start using the linter now that every build includes it.    |
| Required | Oversized `netsuke check` runs      | Reduce raw findings below the collection limits.            |
| Required | Macro `body` and `signature` fields | Give each macro its own entry instead of closing one early. |
| Required | Rust code inspecting load errors    | Downcast to `ManifestConversionError`, not Serde's error.   |
| Optional | Rust callers of `HtmlRenderer`      | Handle a refusal of a very large `GraphView`.               |
| Required | Pre-v0.1.0 POSIX and Bash recipes   | Rewrite a marker that directly follows a single backslash.  |
| Required | Pre-v0.1.0 Rust matches             | Bind `reason` instead of the removed `snippet` field.       |
| Optional | Pre-v0.1.0 scripts parsing stderr   | Tolerate the additional cause lines in human output.        |

_Table 1: Obligations when moving to v0.2.0. Rows marked "Pre-v0.1.0" apply
only when upgrading from a v0.1.0 beta._

## 1. Adopt `netsuke check`

In v0.1.x, `netsuke check` exists only in builds compiled with the `lint` Cargo
feature; release binaries built with the default feature set do not include it.
Version 0.2.0 removes that feature gate, so no feature flag is needed after
upgrading. Existing manifests need no changes: checking is read-only, and the
command analyses the same compiler artefacts as a build without running recipes
or creating build output.

Run the command against the selected manifest:

```sh
netsuke check
```

The linter reports likely defects, portability problems, and caching issues.
Each rule has a severity, and `--fail-on` selects the severity that makes the
command fail. Use `--rule` to change a rule or category, or to turn one off.
Suppression comments name the rules they silence and must include a reason;
there is no blanket disable. The complete rule list, policy options, and JSON
output contract are in the
[users' guide](users-guide.md#lint-a-manifest-with-netsuke-check).

## 2. Handle the `netsuke check` collection limit

Before suppression, `netsuke check` refuses a run that produces more than
65,536 raw findings or more than 16 MiB of combined message and detached
location text. The command stops with `netsuke::lint::collection_limit` and
prints no partial report. Suppression comments and `--limit` do not reduce what
is counted. A rule turned off with `--rule` collects nothing, so turn off the
noisiest rule or category, or remove the constructs it reports.

Recipe labels in messages also show at most 64 UTF-8 bytes of a name, including
the ellipsis added when a name is shortened. The source location still
identifies the original match. See
[Lint a manifest](users-guide.md#lint-a-manifest-with-netsuke-check).

## 3. Keep macro fields inside their declaration

v0.1.x joins each macro's `signature` and `body` into one template, so a field
could close the declaration with `{% endmacro %}`, add top-level statements,
and open a second macro to absorb the closing tag. Version 0.2.0 requires each
`body` to be a complete template and each `signature` to give a macro name
followed by a complete parameter list.

- **Symptom:** a manifest whose `body` or `signature` closes its own macro, to
  add top-level statements or to declare a second macro, no longer loads.
  Loading fails with a template syntax error.
- **Remedy:** give each macro its own entry under `macros`, and move any other
  statement into the macro or manifest field that uses its result. Delimiters
  inside a string, comment, or `{% raw %}` section need no change.

Version 0.2.0 also charges macro registration to the manifest fuel budget,
including for macros that are never called. The rules are in
[Keep each field inside its declaration](users-guide.md#keep-each-field-inside-its-declaration)
and [Resource budgets](users-guide.md#resource-budgets).

## 4. Handle the HTML renderer's size limits

This section concerns Rust code only. The `graph` command already refuses
graphs above its own limits.

`HtmlRenderer` now refuses a `GraphView` with more than 100,000 edges, or more
than 200,000 node and default-target references. `GraphRenderer::render` returns
`GraphRenderError::Io`, whose source has the kind
`io::ErrorKind::InvalidInput`, before anything is written. In v0.1.x the
renderer tried to lay out a view of any size, and a long chain of dependencies
could overflow the stack.

Smaller views produce the same page as before. Split a larger graph, or render
it with `DotRenderer`, which has no such limit.

## 5. Handle typed manifest failures

This applies only to Rust code that calls `netsuke::manifest` and searches a
load error's cause chain for `serde_json::Error`. When an expanded field has
the wrong type or an unknown name, the chain now holds
`netsuke::manifest::ManifestConversionError` instead. Downcast to that type and
call `original()` to reach the unchanged Serde error.

The new type displays a reason that is escaped and limited to 128 characters.
The message from `original()` is neither, because it can quote a manifest key,
so do not show it to a user.

Rust code that parses `netsuke::ast` types directly with `serde_saphyr` will
also find that a custom YAML tag on `name`, `command`, `script`, `rule`,
`sources`, `deps` or `order_only_deps` is now ignored rather than rejected. The
`netsuke::manifest` loaders and the CLI already ignored it. The same applies to
`command_isolation: !isolated`, which direct parsing used to read as
`isolated`; write `command_isolation: isolated`.

## 6. Note changes carried over from v0.1.0

Three changes recorded in the v0.1.0 migration guide arrived in v0.1.0 itself,
after v0.1.0-beta4, so they are part of the v0.1.x baseline this guide starts
from. They are repeated here for readers upgrading from a beta; a v0.1.x to
v0.2.0 upgrade needs no action for them.

### A marker after an unpaired backslash is rejected

v0.1.0 rejects a `{{ ins }}` or `{{ outs }}` marker that directly follows an
unpaired backslash in POSIX and Bash `command:` and `script:` text and in a
heredoc delimiter. Write `\\{{ outs }}` for a literal backslash, or place the
marker inside single quotes. The before and after recipes, and the cases that
need no change, are in
[Remove a backslash before a path marker](v0-1-0-migration-guide.md#remove-a-backslash-before-a-path-marker).

### Human-mode failure causes

v0.1.0 prints the ordinary cause chain beneath the context line in default
human output for graph, interpolation, and Ninja-generation failures. A missing
rule therefore reports both the enclosing build step and the failing reference.
A cause that repeats the context line or the cause above it is omitted, so each
message appears once.

An interpolation rejection names the refused syntax, such as
`unmatched backtick`, instead of quoting the recipe. A rendered recipe can
contain a value resolved from the environment, so repeating it would disclose
that value. Since issue #1178, the bounded syntax cause follows the selected
locale in both human and JSON output. JSON output already listed the same chain
in its `causes` array, so the two modes agree at the same depth, except that
human output omits a message repeated by the layer above it.

No action is needed unless a script parses human-readable standard error; such
a script must tolerate the additional cause lines. See
[Interpret failures](users-guide.md#interpret-failures).

### `InvalidCommand` carries a fixed rejection reason

v0.1.0 changes `IrGenError::InvalidCommand`: its `snippet: String` field is
replaced by `reason: &'static str`. A rejection now names the syntax it refused
instead of quoting the rejected command, because a rendered recipe can contain
a value resolved from the environment. A pattern match that binds or
destructures `snippet` must change to bind the new field or ignore it.

Before:

```rust,no_run
use netsuke::ir::IrGenError;

fn describe(err: IrGenError) -> String {
    match err {
        IrGenError::InvalidCommand { snippet, .. } => snippet,
        other => other.to_string(),
    }
}
```

After:

```rust,no_run
use netsuke::ir::IrGenError;

fn describe(err: IrGenError) -> String {
    match err {
        IrGenError::InvalidCommand { reason, .. } => reason.to_owned(),
        other => other.to_string(),
    }
}
```

The variant still carries the rejected command in its `command` field for
callers that inspect it; its `Display` renders the localized message alone.
Since issue #1178, the bounded cause inside that message follows the selected
locale, while `reason` remains the static English description. The command is
retained for Rust callers and is not rendered.

## What does not need to change

- A manifest that generates under v0.1.0 generates unchanged under v0.2.0,
  unless a macro field closes its declaration or the added registration fuel
  exceeds a configured budget.
- Builds do not run the linter; `netsuke check` runs only when invoked.

## Migration checklist

- [ ] Give every macro that a `body` or `signature` declares early its own
      entry under `macros`.
- [ ] Run `netsuke check` and resolve any findings worth adopting.
- [ ] If it stops with `netsuke::lint::collection_limit`, reduce the raw
      findings.
- [ ] If Rust code renders a `GraphView` with `HtmlRenderer`, handle a refusal
      of a very large view.
- [ ] If Rust code looks for `serde_json::Error` in a manifest load error,
      downcast to `ManifestConversionError` instead.
- [ ] When upgrading from a v0.1.0 beta, work through the
      [v0.1.0 migration checklist](v0-1-0-migration-guide.md#migration-checklist)
      first.

## Common errors and fixes

- **Error:** `netsuke::lint::collection_limit`
  - **Fix:** the run exceeded a
    [collection limit](#2-handle-the-netsuke-check-collection-limit). Turn off
    the noisiest rule with `--rule`, or remove the constructs it reports.
- **Error:** `Invalid command interpolation: escape sequence before a recipe
  marker`
  - **Fix:** this rejection arrived in v0.1.0. The template contains a marker
    directly after a single backslash. Write `\\{{ outs }}` for a literal
    backslash, or place the marker inside single quotes. See
    [Remove a backslash before a path marker](v0-1-0-migration-guide.md#remove-a-backslash-before-a-path-marker).
