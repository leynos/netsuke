# Migration guide: v0.1.x to v0.2.0

## Who should read this

Read this guide when upgrading from v0.1.x to v0.2.0. One change is observable:
`netsuke check` becomes standard. A manifest that works under v0.1.0 needs no
edit to build. A very large one can be
[refused by `netsuke check`](#2-handle-the-netsuke-check-collection-limit).

Readers upgrading straight from a v0.1.0 beta should also note the three
changes below that arrived after beta4 and shipped in v0.1.0. They are repeated
here because a direct upgrade skips the v0.1.0 release; follow the
[v0.1.0 migration guide](v0-1-0-migration-guide.md) for the complete list.

## Impact at a glance

| Priority | Area                              | What to do                                                 |
| -------- | --------------------------------- | ---------------------------------------------------------- |
| Optional | `netsuke check`                   | Start using the linter now that every build includes it.   |
| Required | Oversized `netsuke check` runs    | Reduce raw findings below the collection limits.           |
| Required | Pre-v0.1.0 POSIX and Bash recipes | Rewrite a marker that directly follows a single backslash. |
| Required | Pre-v0.1.0 Rust matches           | Bind `reason` instead of the removed `snippet` field.      |
| Optional | Pre-v0.1.0 scripts parsing stderr | Tolerate the additional cause lines in human output.       |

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

## 3. Note changes carried over from v0.1.0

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

- A manifest that generates under v0.1.0 generates unchanged under v0.2.0.
- Builds do not run the linter; `netsuke check` runs only when invoked.

## Migration checklist

- [ ] Run `netsuke check` and resolve any findings worth adopting.
- [ ] If it stops with `netsuke::lint::collection_limit`, reduce the raw
      findings.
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
