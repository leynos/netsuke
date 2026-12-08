# Migration guide: v0.1.0 pre-releases to v0.1.0

## Who should read this

Read this guide when moving a project from any v0.1.0 pre-release (beta2,
beta3, or beta4) to v0.1.0. No stable release precedes v0.1.0, so this one
guide covers the whole beta series. Every section states the release that
introduced its change:

- **Coming from beta4:** follow only the sections marked *new in v0.1.0*.
- **Coming from beta3:** also follow the sections marked *beta4*.
- **Coming from beta2:** follow every section.

The guide is grouped by reader, so most readers need one group:

- [Manifest authors](#manifest-authors) maintain a `Netsukefile`.
- [Command-line users and operators](#command-line-users-and-operators) run
  Netsuke, configure it, or parse its output in scripts and continuous
  integration (CI).
- [Source builders](#source-builders) compile Netsuke from a checkout or from
  crates.io.
- [Rust API callers](#rust-api-callers) link against the `netsuke` crate.
- [Release-workflow callers](#release-workflow-callers) invoke this
  repository's reusable GitHub workflows.

Most manifests need no change. The changes that reject or reinterpret an
existing manifest are the *Required* rows for manifest authors in the table
below.

When a manifest is rejected after upgrading, the default output prints a
context line such as `Failed to build graph from the manifest.` and, beneath
it, the cause chain that names the fault. The diagnostic text quoted in this
guide appears in that chain. Running the same command with `--json` before the
command name, for example `netsuke --json build`, reports the same messages in
the `causes` array. The published betas stopped at the context line;
[Update scripts that parse Netsuke output](#33-update-scripts-that-parse-netsuke-output)
records the change.

## Impact at a glance

| Priority           | Changed in | Area                               | What to do                                                                                                                              |
| ------------------ | ---------- | ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Required           | v0.1.0     | `netsuke_version`                  | [Declare schema release `1.0.0`](#1-declare-the-supported-manifest-schema-version).                                                     |
| Required           | beta4      | `script:` recipes                  | [Replace `$in` and `$out` with `{{ ins }}` and `{{ outs }}`](#2-replace-script-in-and-out-path-substitution).                           |
| Required           | beta3      | Shell dollars                      | [Write `$PATH`, not `$$PATH`](#3-write-shell-dollars-normally).                                                                         |
| Required           | v0.1.0     | POSIX and Bash recipes             | [Rewrite a marker that follows a backslash](#4-rewrite-markers-that-follow-a-backslash).                                                |
| Required           | v0.1.0     | POSIX and Bash recipes             | [Separate a substitution closer from a following `#`](#5-separate-a-substitution-closer-and-a-following-).                              |
| Required           | v0.1.0     | POSIX and Bash recipes             | [Move a marker out of a substitution containing `case`](#6-keep-markers-out-of-a-case-inside-a-command-substitution).                   |
| Required           | v0.1.0     | POSIX heredocs                     | [Rewrite delimiters the tracker cannot model](#7-update-heredoc-delimiters-the-tracker-cannot-model).                                   |
| Required           | v0.1.0     | POSIX heredocs                     | [Start each heredoc body on its declaring command line](#8-update-heredoc-boundaries-the-tracker-cannot-place).                         |
| Required           | v0.1.0     | Backtick substitutions             | [Move markers out of the newly rejected nesting](#9-rewrite-backtick-substitutions-that-cross-their-owning-region).                     |
| Required           | v0.1.0     | Shell ANSI-C recipes               | [Move `{{ ins }}` and `{{ outs }}` outside `$'…'`](#10-move-markers-out-of-ansi-c-strings).                                             |
| Required           | v0.1.0     | `script:` recipes                  | [Remove carriage returns and NUL bytes](#11-keep-carriage-returns-and-nul-bytes-out-of-scripts).                                        |
| Required           | v0.1.0     | Dependencies                       | [Remove cycles, including order-only ones](#12-remove-dependency-cycles).                                                               |
| Required           | beta3      | `glob()`                           | [Rename files whose names need shell quoting](#13-check-filenames-used-by-manifest-glob).                                               |
| Required           | beta4      | `which`, `command_available`       | [Opt into recursive workspace discovery](#14-opt-into-recursive-workspace-executable-discovery).                                        |
| Required           | beta3      | Windows recipes                    | [Write PowerShell, or select Bash explicitly](#15-write-windows-recipes-for-windows-powershell).                                        |
| Required           | v0.1.0     | Shared PowerShell lists            | [Close each entry's regions inside that entry](#16-close-every-shared-powershell-command-list-entry).                                   |
| Review if enabled  | v0.1.0     | Phony and `always` targets         | [Move declared paths out of `.netsuke/phony`; expect reruns](#17-expect-phony-and-always-work-to-run).                                  |
| Review if enabled  | v0.1.0     | Stored `generate` output           | [Regenerate it; an old plan keeps the old edge shapes](#17-expect-phony-and-always-work-to-run).                                        |
| Optional           | beta3      | Command lists                      | [Adopt ordered command lists and isolation](#18-adopt-ordered-command-lists).                                                           |
| Optional           | beta3      | Dependency ordering                | [Adopt serial dependency ordering](#19-adopt-serial-dependency-ordering).                                                               |
| Review if enabled  | v0.1.0     | Generated-state directory          | [Replace a `.netsuke` symlink or junction with a real directory](#19-adopt-serial-dependency-ordering).                                 |
| Optional           | v0.1.0     | Console output                     | [Stream output with the console pool](#20-stream-output-with-the-console-pool).                                                         |
| Optional           | beta3      | Discovery                          | [Describe targets for `netsuke help targets`](#21-describe-targets-and-actions).                                                        |
| Required           | beta3      | Paths                              | [Use UTF-8 manifest and directory paths](#22-use-utf-8-manifest-and-working-directory-paths).                                           |
| Required           | v0.1.0     | Configuration precedence           | [Review user-before-system discovery](#23-review-automatic-configuration-precedence).                                                   |
| Required           | v0.1.0     | `extends` chains                   | [Flatten any chain longer than 64 files](#24-flatten-extends-chains-longer-than-64-files).                                              |
| Review if enabled  | beta4      | Project `.netsuke.toml`            | [Move fetch grants to operator configuration](#25-review-the-project-fetch-policy-boundary).                                            |
| Review if enabled  | v0.1.0     | Project blocklists                 | [Write `env_block_var` and `fetch_block_host` as arrays](#26-write-project-blocklists-as-arrays).                                       |
| Review if enabled  | beta4      | `fetch()` redirects                | [Allow redirect destinations explicitly](#27-allow-the-hosts-that-fetch-redirects-reach).                                               |
| Review if enabled  | beta4      | Large manifests                    | [Check the evaluation budgets](#28-check-the-manifest-evaluation-budgets).                                                              |
| Review if enabled  | v0.1.0     | Large `foreach` expansions         | [Raise `manifest_expanded_bytes` above 256 MiB of retained clones](#28-check-the-manifest-evaluation-budgets).                          |
| Review if enabled  | v0.1.0     | Path-placeholder expansion         | [Raise `manifest_rendered_manifest_bytes` above 16 MiB of path lists](#28-check-the-manifest-evaluation-budgets).                       |
| Review if enabled  | v0.1.0     | `flatten`, `compact`, `shell_join` | [Stay within the fixed ceilings](#29-check-the-fixed-template-filter-ceilings).                                                         |
| Review if enabled  | beta4      | File-reading filters               | [Check large or symlinked inputs](#30-check-inputs-read-by-file-filters).                                                               |
| Required           | v0.1.0     | File-reading filters               | [Move reads that leave the workspace into it](#30-check-inputs-read-by-file-filters).                                                   |
| Review if enabled  | v0.1.0     | Windows Bash route                 | [Install Bash before `netsuke generate`](#31-install-bash-before-generating-on-the-windows-bash-route).                                 |
| Required           | v0.1.0     | Windows MSI installations          | [Remove the old `PATH` entry; uninstall beta2 and beta3 by hand](#32-install-the-windows-msi-under-the-native-program-files-directory). |
| Review if enabled  | v0.1.0     | Scripts parsing output             | [Update parsers for changed text](#33-update-scripts-that-parse-netsuke-output).                                                        |
| Review if enabled  | v0.1.0     | Scripts parsing stderr             | [Tolerate the additional cause lines in human output](#33-update-scripts-that-parse-netsuke-output).                                    |
| Review if enabled  | v0.1.0     | Ninja failure diagnostics          | [Match the two diagnostic codes instead of the old summary text](#33-update-scripts-that-parse-netsuke-output).                         |
| Review if enabled  | v0.1.0     | `NO_COLOR`, `--color`              | [Review colour and accessibility selection](#34-review-colour-and-accessible-output-selection).                                         |
| Optional           | v0.1.0     | Configuration values               | [Use mixed-case policy values and `1`/`0` environment Booleans](#35-use-the-accepted-configuration-value-forms).                        |
| Optional           | beta4      | `env()`                            | [Restrict environment access](#36-restrict-manifest-environment-access).                                                                |
| Optional           | v0.1.0     | Configured shell definitions       | [Declare `[[shells]]` only in operator configuration](#37-declare-shells-only-in-operator-configuration).                               |
| Optional           | v0.1.0     | Tooling                            | [Adopt the graph export and the linter](#38-adopt-the-graph-export-and-the-linter).                                                     |
| Optional           | v0.1.0     | Downstream CI                      | [Exercise a release candidate before the release](#39-exercise-a-release-candidate-in-downstream-ci).                                   |
| Required           | beta2      | Source builds                      | [Select the pinned Rust toolchain](#40-select-the-pinned-rust-toolchain).                                                               |
| Required           | beta4      | Linux checkout builds              | [Install the `mold` linker](#41-install-the-linker-the-build-standard-uses).                                                            |
| Required if called | v0.1.0     | Rust literals and matches          | [Add the new fields and variants](#42-update-struct-literals-and-exhaustive-matches).                                                   |
| Required if called | v0.1.0     | `InvalidCommand` matches           | [Bind `reason` instead of the removed `snippet` field](#43-bind-reason-on-irgenerrorinvalidcommand).                                    |
| Required if called | v0.1.0     | Rust console scheduling            | [Move console scheduling onto the edge](#44-move-console-scheduling-onto-the-edge).                                                     |
| Required if called | beta4      | `BuildGraph::targets`              | [Use the graph accessors](#45-resolve-build-graph-outputs-through-the-accessors).                                                       |
| Required if called | v0.1.0     | Ninja generation API               | [Bind the interpreter](#46-bind-the-interpreter-through-the-rust-api).                                                                  |
| Required if called | v0.1.0     | Output and display API             | [Resolve a display plan](#47-resolve-colour-emoji-and-progress-once).                                                                   |
| Required if called | beta3      | Ninja request API                  | [Pass process options and a child environment](#48-pass-process-options-and-an-explicit-child-environment).                             |
| Required if called | beta3      | Configuration API                  | [Use cached configuration discovery](#49-use-the-cached-cli-configuration-api).                                                         |
| Required if called | v0.1.0     | Reusable release workflows         | [Pass the full candidate commit](#51-pass-the-full-candidate-commit-to-the-release-workflows).                                          |
| Required if called | v0.1.0     | Reusable release callers           | [Pass `publish: true` to publish from a reusable call](#52-pass-publish-true-from-a-reusable-release-call-that-publishes).              |

*Table 1: Obligations when moving from a v0.1.0 pre-release to v0.1.0.*

## Manifest authors

### 1. Declare the supported manifest schema version

*New in v0.1.0.* A manifest whose root is a mapping must declare the schema
release it is written against, and the reader accepts exactly `1.0.0`. The
published betas already required the `netsuke_version` key but admitted any
semantic version, so a manifest that declares, for example, `1.0.1`, `1.1.0`, or
`2.0.0` loaded there and is rejected now. The declaration is also checked
earlier: immediately after the YAML is parsed and before any variable, macro,
`foreach`, `when`, or template helper runs, so an unsupported manifest cannot
evaluate `env()`, read a file, or run a shell command on the way to its own
rejection.

**Before:**

<!-- tested-example: migration-schema-version-before -->

```yaml
targets:
  - name: hello
    command: echo hello
```

**After:**

<!-- tested-example: migration-schema-version-after -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: hello
    command: echo hello
```

The reader rejects a missing declaration, a value that is not a string, a
string that is not a semantic version, and a version outside the supported
range. Only the literal schema release is admitted. A version inside the
supported range that is not `MAJOR.MINOR.0` — `1.0.1`, `1.0.0-rc.1`, or a value
carrying build metadata — is reported as non-canonical rather than as
unsupported, because no future reader could start accepting it.

Each rejection prints one of three messages. A missing declaration prints:

<!-- tested-example: migration-schema-version-missing-message -->

```text
[netsuke::manifest::schema_version] The manifest must declare 'netsuke_version'.
```

A value that is not a string, is not a semantic version, or is semantic but not
canonical prints:

<!-- tested-example: migration-schema-version-invalid-message -->

```text
[netsuke::manifest::schema_version] 'netsuke_version' must be a semantic-version release in MAJOR.MINOR.0 form.
```

An unsupported version names the manifest as the loader knew it — the path
given to `--file` or discovered by default — together with the declared
`MAJOR.MINOR` and the schema this release accepts:

<!-- tested-example: migration-schema-version-unsupported-message -->

```text
[netsuke::manifest::schema_version] Netsukefile declares manifest schema 1.1, but this Netsuke supports schema 1.0.
```

Every case carries the same remedy line, which is not part of the bracketed
message:

<!-- tested-example: migration-schema-version-remedy -->

```text
Declare the exact supported schema release in MAJOR.MINOR.0 form, without prerelease or build metadata.
```

The bracketed code is part of the localized message text rather than only a
diagnostic-code field, so it also appears as prose. In human mode the report
keeps the `Failed to load manifest at <path>.` context line, because the schema
diagnostic never names the file it refused. In `--json` output the top-level
`code` is `netsuke::manifest::parse`, and the whole bracketed message appears
as an entry of the `causes` array. See
[Declare the schema version](users-guide.md#declare-the-schema-version) for the
full behaviour, and
[Read a manifest failure in human mode](users-guide.md#read-a-manifest-failure-in-human-mode)
for which manifest failures keep the context line.

Before changing `netsuke_version`, verify that the reader supports the schema
features the manifest uses. Changing the declaration alone does not migrate
unsupported syntax.

Schema admission has its own metric series,
`netsuke_manifest_schema_admissions_total`, labelled only `outcome` with one of
`admitted`, `missing`, `not_string`, `invalid`, `unsupported`, or
`not_canonical`. It counts admission decisions, not load attempts: YAML that
does not parse and manifests refused by the source-size budget return before
the gate and are not counted, and discovery queries and `netsuke test` runs
reach the gate but do not record. See
[manifest schema-admission metrics](users-guide.md#manifest-schema-admission-metrics).

### 2. Replace script `$in` and `$out` path substitution

*Changed in beta4.* Published beta3 lowered `$in` and `$out` in `script:`
recipes to Ninja's own rule variables, so they expanded to the edge's input and
output paths. They are now ordinary shell variables in both `command:` and
`script:` recipes: Netsuke doubles their dollars for Ninja, and the selected
shell receives `$in` and `$out` unchanged. A script that relied on the old
expansion still builds, but reads whatever those shell variables hold, which is
usually nothing.

**Before:**

<!-- tested-example: migration-script-dollar-in-before -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: output.txt
    sources: input.txt
    script: |
      cat $in > $out
defaults: [output.txt]
```

**After:**

<!-- tested-example: migration-script-dollar-in-after -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: output.txt
    sources: input.txt
    script: |
      cat {{ ins }} > {{ outs }}
defaults: [output.txt]
```

`{{ ins }}` and `{{ outs }}` are shell-quoted for the selected route, so no
further quoting is needed. They are the only Netsuke path markers: `$in`,
`$out`, `$ins`, and `$outs` are shell variables. See the
[users' guide safety boundary](users-guide.md#review-the-safety-boundary) for
the full marker contract.

### 3. Write shell dollars normally

*Changed in beta3.* Beta2 passed recipe text to Ninja unescaped, so a shell
dollar had to be written `$$`. Netsuke now escapes recipe dollars for Ninja
itself, and the selected shell receives exactly what the manifest says. A
leftover `$$` therefore reaches the shell as `$$`: the process identifier on
POSIX and Bash routes, and the last token received by the session in PowerShell.

**Before:**

<!-- tested-example: migration-shell-dollar-before -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: path.txt
    command: 'echo "$$PATH" > {{ outs }}'
```

**After:**

<!-- tested-example: migration-shell-dollar-after -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: path.txt
    command: 'echo "$PATH" > {{ outs }}'
```

Build and default-target paths containing spaces are escaped for Ninja, so a
whitespace-containing output remains valid. Paths containing `|`, `$`, a colon,
or a control character are rejected.

### 4. Rewrite markers that follow a backslash

*New in v0.1.0.* On POSIX and Bash routes, Netsuke rejects a `{{ ins }}` or
`{{ outs }}` marker that directly follows an unpaired backslash, in `command:`,
`script:`, and heredoc-delimiter text. The backslash would escape the first
character of the substituted path, so a path beginning with `"` could close a
double-quoted string and reach the shell as syntax. PowerShell is unaffected,
because its escape character is the backtick. The decision is recorded in
[ADR-0027](adrs/adr-0027-command-placeholder-contract.md).

**Before:**

<!-- tested-example: migration-backslash-marker-before -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: greeting.txt
    command: printf 'Hello from %s\n' \{{ outs }} > greeting.txt
```

**After:**

<!-- tested-example: migration-backslash-marker-after -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: greeting.txt
    command: printf 'Hello from %s\n' {{ outs }} > greeting.txt
```

Netsuke already quotes the path, so the backslash was never needed. To keep one
literal backslash in front of the path, write `\\{{ outs }}`; a marker inside
single quotes is also accepted.

### 5. Separate a substitution closer and a following `#`

*New in v0.1.0.* Netsuke rejects a POSIX or Bash `command:` or `script:` recipe
when a `)` that closes a `$(...)` or `$((...))` substitution is immediately
followed by `#` and the substitution source contains the `case` reserved word. A
`)` that closes a substitution stays part of the surrounding word, so `#`
after it is word data; a `)` that terminates a `case` pattern is an operator, so
`#` after it starts a comment. The scanner cannot tell the two apart without
the `case` grammar, so it fails closed rather than encode a later path for the
wrong shell context. PowerShell recipes apply the same rejection when the
substitution closer is outside quotes.

The check matches a whole-word `case` followed by a whole-word `in` in the
substitution's raw text. That over-approximation is deliberate: narrowing it
would mean parsing the substitution again, which is the ambiguity the check
exists to avoid. Two consequences follow. Quoted argument data that keeps the
two words adjacent, such as `printf %s 'x case in y'`, is rejected even though
the shell reads it as a string. A wholly quoted header such as
`printf '%s' 'case in'` is accepted, because the quote between the words breaks
the pair. Either way a recipe of that shape takes the same remedy as any other
rejected one.

The remedy depends on what the `#` means in the recipe:

- When `#` starts a comment, separate it from the closer with a space, a tab,
  or a newline. The shell then sees the comment it always did.
- When `#` is literal word data, keep it inside a quoted region or escape it as
  `\#` in an unquoted word. Both forms leave the word the shell receives
  unchanged.

**Before:**

<!-- tested-example: migration-substitution-closer-before -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: output.txt
    sources: input.txt
    script: |
      echo "$(case x in x) :;; esac)# trailing comment"
      echo {{ ins }} > {{ outs }}
defaults: [output.txt]
```

The `#` there is word data: the double quote that opens before `$(` closes after
`comment`, so the literal text reaches `echo`.

**After:**

This rewrite keeps that output. It closes the double quote after the closer and
reopens a single-quoted region for the literal hash:

<!-- tested-example: migration-substitution-closer-after-quoted -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: output.txt
    sources: input.txt
    script: |
      echo "$(case x in x) :;; esac)"'# trailing comment'
      echo {{ ins }} > {{ outs }}
defaults: [output.txt]
```

Placing a space before the `#` also clears the rejection, as in
`... esac)" # trailing comment`, but it turns the text into a real comment:
that is the correct form when the recipe never meant to echo it, and the wrong
form when it did.

An unquoted word takes the other rewrite, escaping the `#`. Escaping is not an
option inside the double-quoted recipe above, because a backslash inside double
quotes does not escape `#`:

<!-- tested-example: migration-substitution-closer-after-escaped -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: output.txt
    sources: input.txt
    script: |
      echo $(case x in x) :;; esac)\#literal
      echo {{ ins }} > {{ outs }}
defaults: [output.txt]
```

Without the escape this recipe is rejected, because `#literal` sits directly
after the closer. With it, the `case` still emits nothing and the word stays
`#literal`.

The check scans raw recipe source, so it can also reject a `case` that appears
as a separate word inside a string or a comment within the substitution.
Anything that separates the `#` from the closer, including the `\#` escape,
lifts the rejection whether or not the `case` was a real keyword. A rejection
therefore means "the scanner cannot prove which `)` this is", not "this recipe
is unsafe". Recipes that do not place `#` directly after a substitution closer
are unaffected.

### 6. Keep markers out of a `case` inside a command substitution

*New in v0.1.0.* A `case` construct inside a POSIX or Bash `$(...)`
substitution no longer ends the substitution early. The scanner tracks the
construct's pattern lists and arms, so the `)` that terminates a pattern stays
inside the substitution and only the real closer is checked. A path marker in
the arm is still refused, because Netsuke does not lower a marker inside a
command substitution; move the marker after the substitution, or compute the
value first and use a shell variable inside it.

Bash allows one optional `(` before a pattern list, and the whole list may be
spelled `esac`, as in `case esac in (esac) …`. The opener now starts the list,
so that pattern is text rather than the construct's end. A recipe that placed a
path marker in such an arm used to be accepted with the marker encoded for the
enclosing quote context; it is rejected like any other marker inside a command
substitution, with
`Invalid command interpolation: recipe marker inside a protected shell region.`

The check also scans raw source, so a substitution whose text reads as a
`case ... in` header, such as `grep case in file`, is rejected when a later
marker follows. Move the marker before that substitution, or pass the word
through a variable so the substitution no longer contains the header.

### 7. Update heredoc delimiters the tracker cannot model

*New in v0.1.0.* Netsuke tracks POSIX heredoc bodies so it never lowers a path
marker into text the shell still expands. The tracker now reproduces the
shell's own word and line rules and fails closed instead of copying a delimiter
it cannot model.

**Before:**

<!-- tested-example: migration-heredoc-delimiter-before -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: output.txt
    script: |
      cat <<"$DELIM" > {{ outs }}
      literal $text
      $DELIM
defaults: [output.txt]
```

**After:**

<!-- tested-example: migration-heredoc-delimiter-after -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: output.txt
    script: |
      cat <<'$DELIM' > {{ outs }}
      literal $text
      $DELIM
defaults: [output.txt]
```

The rejected delimiter forms, and their rewrites, are:

- **Missing delimiter**, or a leading unquoted `#` that the shell reads as a
  comment: `cat <<` and `cat <<#EOF`. Write the delimiter immediately after
  `<<` or `<<-`, and keep comments on their own line.
- **Unclosed quote**: `cat <<'EOF`. Close every quote in the word, as in
  `cat <<'EOF'`.
- **Trailing backslash**, or a backslash-newline continuation whether it is
  unquoted or inside double quotes: `cat <<EOF\`, an unquoted delimiter split
  across two lines, and `cat <<"EO\` followed by a newline and `F"`. Write the
  whole delimiter on one line.
- **Unescaped `$` or backtick outside single quotes**: `cat <<$DELIM`,
  `` cat <<`delim` ``, `cat <<"$DELIM"`, and `` cat <<"`delim`" ``. The shell
  performs quote removal on a delimiter word and no expansion, so these words
  are valid shell. Netsuke rejects them because its tracker does not model an
  expansion in a delimiter word, and double quotes do not change that. Use an
  unquoted literal delimiter, such as `cat <<END` with a terminating `END`
  line, when the body needs parameter expansion, command substitution, or
  arithmetic expansion. Quoting or escaping the delimiter, as in
  `cat <<'$DELIM'`, `` cat <<'`delim`' ``, or `cat <<\$DELIM`, suppresses those
  expansions throughout the body, because the shell treats a delimiter word
  with any quoted part as quoted. Use a quoted or escaped delimiter only when
  the body must stay literal.

The comment and unclosed-quote entries also apply to a rendered delimiter: if a
marker inside the delimiter lowers to a path that would introduce one of those
forms, Netsuke rejects the substitution too. A rendered delimiter must also
stay one word. A marker expands to every bound path, joined by blanks, so a
marker that binds more than one path renders a delimiter the shell would split;
Netsuke rejects that rather than guessing which word the shell keeps. Use a
literal delimiter when the word must stay unambiguous.

Two further rules change behaviour without a rejection:

- A delimiter word ends only at an ASCII space, tab, or newline, or at one of
  `;`, `&`, `|`, `(`, `)`, `<`, and `>`. A non-ASCII space, carriage return,
  vertical tab, or form feed stays part of the delimiter, so the closing line
  must spell the complete word. A recipe that wrote a delimiter such as `EOF`
  followed by a no-break space and `X` used to close its body at a line spelling
  `EOF`; that line is body text now, and the recipe must either spell the
  whole delimiter on the closing line or change the delimiter.
- A marker in a heredoc body is not lowered, because the body is inert text:
  the shell receives Netsuke's internal token rather than a path. A marker in
  the delimiter word is interpolated. A recipe that needs a path on a body line
  must close the heredoc first, so the marker stands in ordinary script text.

Two rules are unchanged in intent and now stated explicitly. A `<<` inside a
`$(( ))` arithmetic expansion is a left shift, not a heredoc, so arithmetic
expressions pass through unchanged. A `#` inside a `${ }` parameter expansion
is expansion syntax rather than a comment — `${name# #}` is one such pattern
removal — so a heredoc declared later on that line is still tracked.

See
[Heredoc delimiters and bodies](users-guide.md#heredoc-delimiters-and-bodies)
for the full heredoc contract.

### 8. Update heredoc boundaries the tracker cannot place

*New in v0.1.0.* Netsuke starts a queued heredoc body only at the unquoted
newline that ends the command line declaring it, and rejects a boundary it
cannot place rather than guessing. A recipe that relied on one of the rejected
forms below now fails at IR lowering with a diagnostic naming the reason, for
example
`Invalid command interpolation: unsupported heredoc boundary: command
substitution newline.`

- **Newline inside a quoted argument.** A newline that is part of a quoted
  argument no longer starts the body; the body waits for the line that closes
  the quote. Supported recipes are unaffected, but check any recipe that
  expected a marker inside what the shell reads as an argument to be treated as
  body text.
- **Newline in a different shell region**: a pending body whose command-line
  newline lies inside `$()`, backticks, `$(( ))`, an open `${ }`, or a
  substitution region that has already closed. Write the declaration so its
  body starts on the declaring line. A heredoc declared and completed inside a
  single `$()` region remains supported.
- **Escape-bearing ANSI-C string**, such as `$'a\'b'`, wherever command text is
  scanned, whether or not a heredoc declaration is pending, and including a `$`
  and quote split by a backslash-newline continuation. Bash and the POSIX quote
  rules end the string at different quotes, so Netsuke cannot place a later
  boundary or encode a later marker. Rewrite it as an ordinary quoted string,
  for example `'a'\''b'` or `"a'b"`, or drop the escape. An escape-free
  `$'...'` string is accepted, and heredoc bodies and comments are copied
  without this check. The rejection reads
  `Invalid command interpolation: escape-bearing ANSI-C quote.`
- **End of script.** The end of the input is not a boundary. In a script, a body
  that never reaches its terminator is copied literally and not reported. A
  command recipe additionally runs the rendered command through the `shlex`
  check, so it fails as an invalid command only when that check finds an
  unmatched quote in the text. Keep the terminator inside the recipe.

See
[Heredoc delimiters and bodies](users-guide.md#heredoc-delimiters-and-bodies)
for the full heredoc contract.

### 9. Rewrite backtick substitutions that cross their owning region

*New in v0.1.0.* A closing backtick now restores the quote state of the shell
region that opened it, rather than the script-level state. A marker after the
substitution is encoded for that region, so a recipe that used to lower a
marker with the wrong quoting now produces a correctly quoted argument. Most
recipes see no difference: a top-level backtick still restores the script level.

Four shapes that could not be lowered safely now fail closed at IR lowering
with an `Invalid command interpolation:` diagnostic instead of producing a
command whose quoting disagrees with the shell:

- An unquoted `)` that would close the `$()` region owning an open backtick, as
  in ``printf '%s' $(printf %s `printf x) printf y` {{ ins }}``.
- A closing backtick reached while an inner `$()` is still open, as in
  ``printf '%s' `printf %s $(printf x` {{ ins }}``.
- A backslash that would consume the first character of a marker inside a
  backtick body, as in ``printf '%s' `printf %s \{{ ins }}` ``.
- A marker that relies on a parenthesis in a backtick body closing the `$()`
  that owns the backtick, as in
  ``printf '%s' "$( (printf %s `printf x)`) {{ ins }} )"``. The body's
  parentheses group its own commands, so the owning substitution stays open and
  the marker is rejected as protected.

Move the marker outside the substitution, or rewrite the nesting so each
backtick closes inside the region that opened it.

A backtick escaped inside a `$()` frame in the body is now accepted, because
the shell protects it before it parses the body: in
``printf '%s' `printf %s "$(printf %s '\`')"` {{ ins }}`` the escaped backtick
is data, not the closer. Every other escape still follows the innermost
region's own quoting.

The body is parsed twice, so a `\\` pair leaves one literal backslash for that
second parse. In unquoted body text `\\)` is therefore a literal `)`, not the
end of the owning `$()`, and a recipe such as
``printf '<%s>\n' $(printf %s `printf %s \\)`) {{ ins }}`` lowers and runs.
Inside the body's single quotes the survivor is literal instead, so
`` `printf %s '\\'` `` is a backslash and the quote after it still closes the
quote.

See the
[users' guide safety boundary](users-guide.md#review-the-safety-boundary) for
the full backtick and substitution contract.

### 10. Move markers out of ANSI-C strings

*New in v0.1.0.* Bash reads `$'…'` as an ANSI-C string, where a backslash
escapes the character after it. A POSIX or Bash `command:` or `script:` recipe
that places `{{ ins }}` or `{{ outs }}` inside one is now rejected. The rule
applies to both the `Posix` and `Bash` recipe shells, because a host's
`/bin/sh` may or may not implement ANSI-C quoting and Netsuke cannot see which
interpreter runs last.

Each apostrophe in the substituted path is rewritten as `'"'"'`, which assumes
those five characters only close and reopen ordinary single quotes. A path that
places a backslash immediately before an apostrophe then escapes the first
rewritten apostrophe, and a later apostrophe closes the ANSI-C string. The rest
of the path is parsed in a different quote state, so the emitted word can
change, the line can fail to parse, or path characters can become executable
shell syntax (CWE-78).

**Before:**

<!-- tested-example: migration-ansi-c-marker-before -->

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    script: |
      echo $'input: {{ ins }}' > {{ outs }}
defaults: [output.txt]
```

**After:**

<!-- tested-example: migration-ansi-c-marker-after -->

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    script: |
      echo $'input: '{{ ins }} > {{ outs }}
defaults: [output.txt]
```

`echo` joins the quoted prefix and the substituted path into one word, so the
rewritten line produces the word the rejected recipe meant to produce. Any
other site outside the open string works equally well: an unquoted position, an
ordinary single-quoted site, or a double-quoted site is encoded for its own
context in the usual way.

Marker-free `$'…'` text is copied unchanged, and a marker after the closing
quote keeps its site's encoding, so a recipe that never places a marker in an
open string needs no change. A string whose body contains a backslash is
refused outright, because its extent differs between the ANSI-C and POSIX
readings, so such a recipe must be rewritten rather than merely moved; see
[Update heredoc boundaries the tracker cannot place](#8-update-heredoc-boundaries-the-tracker-cannot-place).

PowerShell is unchanged, because `$'` is ordinary text there rather than an
ANSI-C opener. A marker inside the string is reported as

<!-- tested-example: migration-ansi-c-marker-message -->

```text
Invalid command interpolation: recipe marker inside a protected shell region.
```

and an escape-bearing string is reported as

<!-- tested-example: migration-ansi-c-escape-message -->

```text
Invalid command interpolation: escape-bearing ANSI-C quote.
```

Both use the existing localized invalid-command diagnostic, so no new error
channel appears. The
[users' guide safety boundary](users-guide.md#review-the-safety-boundary)
documents the full marker contract, and
[ADR-0027](adrs/adr-0027-command-placeholder-contract.md) records the decision.

### 11. Keep carriage returns and NUL bytes out of scripts

*New in v0.1.0.* On Unix and the Windows Bash route, a `script:` now reaches
its interpreter byte for byte, including literal backslash sequences; earlier
releases could turn a backslash sequence supplied through a marker, `env()`, or
`shell_quote` back into shell syntax. Two byte values cannot cross that
transport, so Netsuke rejects a carriage return or NUL in script text before
writing Ninja. Convert a manifest saved with Windows line endings to line feeds
if its scripts run on those routes. The final interpreter is `/bin/sh -e` on
both routes, so write POSIX script text.

### 12. Remove dependency cycles

*Order-only edges are new in v0.1.0; `sources` and `deps` were already
checked.* Cycle validation now includes `order_only_deps` as well as `sources`
and `deps`. An order-only dependency does not trigger a rebuild when it
changes, but the dependent still must wait for it. Netsuke checks the whole
manifest before running Ninja, so a cycle in a target that is not currently
requested can still make `generate` or `build` fail.

This manifest is now rejected:

<!-- tested-example: migration-order-only-cycle -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: tool
    command: "touch tool"
    order_only_deps: headers.stamp
  - name: headers.stamp
    command: "touch headers.stamp"
    deps: tool
```

Remove the cycle by changing the dependency graph so that no target depends,
directly or transitively, on itself. A multi-output target is one build step:
referencing a different output path does not break the cycle. See
[Dependency and build-graph semantics](users-guide.md#dependency-and-build-graph-semantics)
and [ADR-0068](adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md).

### 13. Check filenames used by manifest `glob()`

*Changed in beta3; the comma and backslash rules are new in v0.1.0.* The Jinja
`glob()` helper rejects a matched path unless it can be inserted as one
portable unquoted shell word. A manifest that expands a matched path containing
whitespace, control characters, or shell punctuation fails during manifest
loading. This prevents a checkout filename from becoming executable shell
syntax when a `foreach` item is interpolated into a `command` or `script`.
Published beta2 does not reject these paths.

The accepted characters are ASCII letters, digits, `/`, `:`, full stop,
underscore, and hyphen. Rename affected files to use that set, or change the
manifest so filesystem-derived paths do not cross the Jinja command-template
boundary.

Relative patterns, including parent-relative patterns such as
`glob('../shared/*.h')`, resolve from the directory containing the manifest
rather than the process working directory. Relative results retain their
pattern-relative spelling; absolute patterns remain absolute.

#### Reject commas in `glob()` matched paths

*New in v0.1.0.* Beta3 and beta4 also accepted a comma. PowerShell cmdlet
argument parsing treats a bare comma as an array separator, so a pattern such as
`foreach: glob('assets/*.txt')` could turn one matched path into several
arguments of a trusted recipe. A matched path containing a comma now fails
during manifest loading with a diagnostic that mentions
`characters that require shell quoting`.

Rename the file so the comma is gone, or remove the matching `glob()` call or
narrow its pattern so the path is excluded. The rejection happens while
`glob()` is evaluated, whatever the recipe or the selected shell, so passing
the path through the `shell_quote` or `shell_join` helper does not rescue it.

On Unix, a matched filename that contains a literal backslash is also rejected
in v0.1.0: the backslash is preserved rather than rewritten into a directory
separator, and it is not in the accepted set. See
[Discover files with `glob`](users-guide.md#discover-files-with-glob) for the
full rules.

### 14. Opt into recursive workspace executable discovery

*Changed in beta4.* Published beta3 recursively searched the workspace after a
default `which` or `command_available` lookup missed with an empty or unset
`PATH`. That allowed a checkout-controlled executable to become the resolved
command without the manifest explicitly naming the workspace search.

The default `cwd_mode="auto"` now searches only `PATH` and reports the command
missing when `PATH` is empty or unset. `cwd_mode="always"` adds only the
workspace root/current directory, while `cwd_mode="never"` excludes it.

If a trusted manifest deliberately needs recursive discovery, change that call
to `which('tool', cwd_mode='workspace-recursive')` or
`command_available('tool', cwd_mode='workspace-recursive')`. Treat this as a
trust-boundary decision: the recursive mode may resolve an executable supplied
by the checkout. `NETSUKE_WHICH_WORKSPACE=0` remains a kill-switch for that
explicit mode. See
[Select optional tools](users-guide.md#select-optional-tools).

### 15. Write Windows recipes for Windows PowerShell

*Changed in beta3; the trusted interpreter path is new in v0.1.0.* On Windows,
Netsuke runs every scalar command, ordered list, and script with Windows
PowerShell, regardless of whether the CLI was launched by `pwsh`, `cmd.exe`, an
IDE, or Git Bash. The default is Windows PowerShell, not PowerShell Core. From
v0.1.0 the interpreter is named by its absolute path beneath the Windows system
directory, so a `powershell.exe` in the working directory or earlier on `PATH`
is never selected.

Existing Windows manifests that contain POSIX-only syntax must either move to
PowerShell syntax or opt into the Bash compatibility route:

<!-- tested-example: migration-windows-bash-compatibility -->

```powershell
choco install git --yes --no-progress
$env:PATH = "C:\Program Files\Git\bin;$env:PATH"
$env:NETSUKE_WINDOWS_SHELL = "bash"
netsuke build
```

MSYS2 is equally suitable when its `bash.exe` is on `PATH`. The executable is
checked before `build` and Ninja-tool commands, so an absent selected Bash
runtime produces an actionable Netsuke error instead of a Ninja
command-not-found failure. `help targets` does not run recipes and does not
require the optional runtime.

In the default route:

- Write `$name` for a PowerShell variable and `$env:NAME` for an environment
  variable, with single dollars. PowerShell parses the braced variable name in
  `${VAR:-default}`, but does not perform POSIX default-value expansion.
- Place `{{ ins }}` and `{{ outs }}` only at unquoted sites; Netsuke supplies
  its own single-quoted path literal. If a marker is inside an existing quoted
  string, remove the surrounding quotes. Markers in single- or double-quoted
  strings, here-strings, `$()` command substitutions, immediately after a
  backtick, in the raw native-command region after `--%`, or touching a
  single-quote character or another marker are rejected.
- Expect ordered lists to share one PowerShell process, so variables,
  environment assignments, and location changes persist between entries.
  Netsuke checks `$LASTEXITCODE` after each entry, so a failure stops the list.
  Set `command_isolation: isolated` to run each entry in a child process from
  the action's starting state.

The
[Windows legacy recipe contract](users-guide.md#windows-legacy-recipe-contract)
in the users' guide gives the full contract, including the response-file
transport for recipes that exceed the Windows command-line limit.

For reproducible Windows CI, use a `pwsh` step and let Netsuke select
PowerShell; do not use a workflow-level `shell: bash` setting as evidence of
recipe behaviour. If selecting Bash, install Git with Chocolatey as above,
prepend `C:\Program Files\Git\bin` to that step's `PATH`, and set
`NETSUKE_WINDOWS_SHELL=bash` explicitly.

This is deliberately a v0.1.x shell-string compatibility boundary. The
structured command blocks and argv templates in
[RFC: structured command blocks and argv templates #573](https://github.com/leynos/netsuke/pull/573)
are planned for v0.2.0 to remove shell-dependent quoting, paths, variable
expansion, and exit-status ambiguity.

### 16. Close every shared PowerShell command-list entry

*New in v0.1.0.* A `shared` PowerShell `command` list runs as one script, so
PowerShell parses each entry where the previous one stopped. An entry that ends
inside a single- or double-quoted string, a here-string, a block comment, a
`$()` substitution, or a trailing backtick escape is now rejected, because the
next entry's path literal would otherwise be parsed inside that region. Close
the region inside its entry and keep the marker at an unquoted site. Merging
the entries alone does not help when the merged text still places the marker
inside the quoted region.

**Before:**

The first entry leaves a double-quoted string open, and the second entry's
marker is parsed inside it:

<!-- tested-example: migration-powershell-shared-list-before -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: out.txt
    sources: input.txt
    command:
      - Write-Output "prefix
      - Copy-Item {{ ins }} {{ outs }}
```

**After:**

The quote closes in the first entry, so the marker is lowered at its own
unquoted site:

<!-- tested-example: migration-powershell-shared-list-after -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: out.txt
    sources: input.txt
    command:
      - Write-Output "prefix"
      - Copy-Item {{ ins }} {{ outs }}
```

Comment openers are recognized only at an unescaped token boundary: a
backtick-escaped separator before `<#` is not a comment opener, so a marker
that follows one fails closed. An escaped `<` and a `#` after an escaped
separator start no region, so the text after either stays argument text. A
completed block comment counts as whitespace, so a `#` or `<#` immediately after
`#>` starts a comment of that kind. See the
[users' guide](users-guide.md#author-a-manifest) for the full shared-list
contract.

### 17. Expect phony and `always` work to run

*New in v0.1.0.* No manifest needs an edit for these two shapes, but they now
behave as their names promised. One reservation is new: a manifest that already
declares a target or output inside `.netsuke/phony` must move it, because that
spelling now names generated state. Generation rejects the literal and foldable
spellings, and it ignores ASCII case, because a case-insensitive volume resolves
`.NETSUKE/PHONY` to the same tree. A spelling only the working directory can
resolve, such as an absolute path beneath it, passes that lexical check and is
refused later, when the build resolves it against the working directory before
it publishes a dyndep sidecar, prunes an obsolete one, or writes anything else.

Every executable action, and every target declaring `phony: true` with a
recipe, runs each time it is reached, even when a file or directory of that
name exists. An action is implicitly phony, so it needs no flag to acquire this
behaviour. Previously such a path made the edge look up to date, so the recipe
was skipped after its first run. `netsuke clean` now leaves that path alone and
removes the generated output under `.netsuke/phony` instead. A dependency-only
aggregate has no recipe and no generated recipe output; it keeps its
dependency-only `phony` form whether or not it declares the flag.

A phony recipe may still write a nested output such as `build/report`. The
generated plan creates that directory just before the recipe runs, and only for
a target the build actually reaches.

A recipe that previously wrote a file at its declared name left that file
behind as the edge's declared output. `netsuke clean` no longer removes it, and
will not remove it after the upgrade either, because the generated
`.netsuke/phony` output does not replace the old path. Identify stale build
products from earlier runs and delete only those confirmed to be the recipe's
own products. A recipe that still writes its declared name recreates it
whenever the target is reached, so remove that file on every run only when it
is no longer wanted. Unrelated files that merely share a target's name must be
left alone.

A target declaring `always: true` re-runs on every invocation that reaches it,
even when its inputs and output are unchanged. For a non-phony target, Ninja
records the output's modification time after the run: an otherwise up-to-date
dependant rebuilds when that recorded time changes and is skipped when it does
not. A recipe that rewrites identical bytes and restores the original
modification time therefore still lets `restat` skip such a dependant, while a
dependant with another changed input can still run. A target that also declares
`phony: true` takes the hidden-output lowering instead, where `restat` is
suppressed and an unchanged same-named file prunes nothing.

Because the generated Ninja text changes shape for these edges, a project that
compares `netsuke generate` output against a stored copy must update that copy.
A plan saved before the upgrade and still executed must be regenerated: the
saved file keeps the old edge statements and does not gain these behaviours. See
[Rely on phony and always work running](users-guide.md#rely-on-phony-and-always-work-running)
and
[ADR-0084](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md).

### 18. Adopt ordered command lists

*Optional. Lists arrived in beta3; `command_isolation` is new in v0.1.0.*
Existing scalar `command` recipes remain valid. A `command` may instead be a
YAML list, whose entries run in order and stop at the first failure. The
`command_isolation` mode defaults to `shared`, so entries share one shell and
its state. Set `command_isolation: isolated` to start each entry from the
action's initial working directory and environment. POSIX and Bash use a
subshell per entry; Windows PowerShell uses a child process per entry. See
[Rules and recipes](users-guide.md#rules-and-recipes).

### 19. Adopt serial dependency ordering

*Optional, beta3.* Set `dependency_order: serial` on an action or target to run
its direct `deps` in declaration order. Omitting the field, or setting it to
`parallel`, keeps the existing parallel behaviour. Serial ordering stops later
direct dependencies after an earlier one fails, while shared work still
executes at most once in the enclosing Ninja invocation.

Three things change for a manifest that adopts it:

- Serial lists containing two or more dependencies require Ninja 1.10 or
  newer.
- Netsuke writes supporting state beneath `.netsuke/dyndep` in the working
  directory. Add `.netsuke/` to the project's ignore file.
- User targets must not use `.netsuke/dyndep` or `.netsuke/serial`: both
  namespaces are reserved for Netsuke's generated state, as is `.netsuke/phony`
  ([section 17](#17-expect-phony-and-always-work-to-run)).

An aggregate whose dependencies are its whole operation needs no recipe: remove
a placeholder `command: ":"` and keep the non-empty `deps` list. The
[users' guide](users-guide.md#run-direct-dependencies-serially) documents the
execution scope, sidecar retention, and the independent-reachability boundary;
[ADR-0012](adrs/adr-0012-bound-dyndep-sidecar-retention.md) records the
retention decision.

#### Refuse an aliased generated-state directory

*New in v0.1.0.* Netsuke refuses to use `.netsuke` or `.netsuke/dyndep` when
either part of the generated-state directory is a symbolic link, a Windows
junction, or not a directory. `build`, `clean`, and `generate` report a
localized error naming the offending path. Retention resolved both parts
through the workspace before this change, so a project-supplied alias could
make unrelated files look like disposable sidecar entries.

Replace the alias with a real directory before retrying. A command carrying
sidecars refuses before it does any work. A bundle with no sidecars checks the
directory only at retention, and `clean` prunes after `ninja -t clean`, so a
sidecar-free `clean` can remove its declared build outputs before it reports
the alias.

### 20. Stream output with the console pool

*Optional, new in v0.1.0.* The `console` field for actions and targets selects
Ninja's console pool for that build edge, so a long-running or interactive step
shows its output as it runs. Ninja runs one console edge at a time; other edges
keep running, but Ninja buffers their output and progress while a console edge
is active. Existing manifests need no change: the field defaults to `false`.
The beta releases reject it as an unknown field.

A dependency-only aggregate cannot set `console: true`, because it has no
recipe to run. Console scheduling needs Ninja 1.5 or later. See the
[console-pool guidance](users-guide.md#stream-long-running-output-with-the-console-pool).

### 21. Describe targets and actions

*Optional, beta3.* Target and action `description` values are discovery
metadata shown by `netsuke help targets`. Adding them does not change manifest
compatibility or build execution, and existing manifests without them remain
valid.

<!-- tested-example: migration-help-targets -->

```sh
netsuke help targets
```

The command prints actions and targets without running recipes or creating
build outputs. It renders the manifest through a restricted, side-effect-free
set of template helpers, so a manifest whose `foreach` calls a host-dependent
helper such as `glob()` cannot be listed; a `when` expression that uses such a
helper keeps its entry and marks it conditional instead. See
[Generate and inspect artefacts](users-guide.md#generate-and-inspect-artefacts)
for the allowed helpers and the conditional marker.

## Command-line users and operators

### 22. Use UTF-8 manifest and working-directory paths

*Changed in beta3.* Netsuke accepts only UTF-8 paths for the manifest selected
by `--file` or `NETSUKE_FILE` and for the working directory selected by
`--directory`. The `directory` setting is CLI-only; it has no
configuration-file counterpart.

Command-line `--file` and `--directory` values are checked before manifest
discovery. If the operating system supplies bytes that are not valid UTF-8,
parsing fails with a localized diagnostic naming the affected option. A `file`
value in a configuration file and a `NETSUKE_FILE` value fail the same way
before a build starts.

Rename or relocate a manifest or working directory whose path is not
representable as UTF-8. Environment-variable values passed to recipes remain
platform-native and are not subject to this restriction.

### 23. Review automatic configuration precedence

*New in v0.1.0.* Automatic configuration discovery now checks every user
location before any system location. On Unix, with `XDG_CONFIG_HOME` unset,
`$HOME/.netsuke.toml` and `$HOME/.config/netsuke/config.toml` now outrank
`/etc/xdg` system configuration.

The two scopes are not merged. The winning user file and the `extends` parents
it names replace the system file, so every setting that exists only in the
system file stops applying. A system file that sets `fetch_default_deny = true`
no longer restricts a user file that sets only `jobs`, and the same loss
applies to every other system-only setting. Operators who keep both files must
review their fetch and `env_allow_var` policy and move any restriction they
still require into the user file or into another layer they trust, since a
restriction left only in the system file no longer takes effect.

That advice does not apply to a user location that is also the project
configuration: `$HOME/.netsuke.toml` when `netsuke` runs from `$HOME`, or a
user candidate that resolves to the project file. Netsuke does not adopt such a
candidate as the user scope, so it does not replace the system file. The system
file's `env_block_var` and `fetch_default_deny` restrictions keep applying, and
the project file is appended as project configuration. Its own `env_allow_var`
and fetch allow entries remain quarantined as project policy, so an allowlist
that must restrict environment reads belongs in the system file.

A distinct user file supplies the allowlist only when discovery reaches it
before the project candidate. The refusal is decisive, so the user locations
after the project file are not consulted in this layout: with
`XDG_CONFIG_HOME=$HOME` and the project file at `$HOME/.netsuke.toml`, the
candidate `$HOME/.config/netsuke/config.toml` never loads. When neither file
can carry the allowlist, declare it in an operator-owned layer instead:
`NETSUKE_ENV_ALLOW_VAR`, a repeated `--env-allow-var`, or an explicit
`--config` selection of a file that is not the project configuration. Running
`netsuke` from a directory other than `$HOME` also helps, because the home
dotfile is then no longer the project file and is adopted as user
configuration, which replaces the system file as described above. Change the
selected project directory, not only the shell's working directory:
`-C/--directory` takes precedence over the working directory, so an invocation
that still passes `-C "$HOME"` keeps `$HOME/.netsuke.toml` selected and must
drop or retarget that argument.

A user file that exists but cannot be loaded now stops discovery; it no longer
falls back to a system file. That covers malformed TOML, an `extends` parent
that does not exist, and a symbolic link whose target is missing. The reported
error names the user file, so the remedy is to repair or remove it.

A user location variable that is empty or names a relative path is ignored
rather than resolved against the working directory. On Windows that also covers
a rooted path without a drive, such as `\config`. Netsuke only reads a base
directory from an absolute value, so a misconfigured `XDG_CONFIG_HOME`,
`APPDATA`, `LOCALAPPDATA`, `HOME`, or `USERPROFILE` cannot make the
configuration that applies depend on the directory, or the current drive, the
tool was run from.

See [Configure Netsuke](users-guide.md#configure-netsuke) for the full order.

### 24. Flatten `extends` chains longer than 64 files

*New in v0.1.0.* A configuration file's `extends` chain may now name at most 64
files, counting the file that starts it. The limit arrives with the OrthoConfig
0.12.0 dependency upgrade; earlier releases loaded chains of any length. A
chain that exceeds the limit fails before the excess file is read, with a
diagnostic that names the limit and the chain admitted so far.

An explicitly selected chain (`--config` or `NETSUKE_CONFIG`) and a project or
user configuration chain fail the load when they exceed the limit. A chain
reached only through the dependency's automatic candidate walk is not fatal by
itself: when no candidate loads, discovery reports the first retained failure,
which may belong to a different candidate. Flatten any chain longer than 64
files: merge inherited values into fewer files, or remove a link that no longer
carries settings.

### 25. Review the project fetch-policy boundary

*Changed in beta4; inherited `extends` files are covered from v0.1.0.* The
fetch-policy merge distinguishes operator policy from project requests. System
and user configuration, `NETSUKE_` environment variables, and explicit CLI
options are operator-controlled. The project `.netsuke.toml`, and every file it
reaches through `extends`, is untrusted by default:

- Its `fetch_allow_scheme` and `fetch_allow_host` entries do not widen the
  operator's allowlists.
- Its `fetch_default_deny = true` can tighten the operator policy, but
  `fetch_default_deny = false` cannot weaken it.
- Its `fetch_block_host` entries remain cumulative, and a block wins over an
  allow.
- Its `trust_project_fetch_policy` setting is ignored, so a project cannot
  authorize itself.

A project that relied on its own `.netsuke.toml` to allow a host or scheme
therefore stops fetching after the upgrade. Either move the grant to operator
configuration, or trust the checkout deliberately: set
`trust_project_fetch_policy = true` in system or user configuration, set
`NETSUKE_TRUST_PROJECT_FETCH_POLICY=true`, or pass
`--trust-project-fetch-policy`. With that opt-in, project scheme and host
grants append to the operator values, and the last present project
`fetch_default_deny` value applies directly.

If one file is reached from both project and operator roots, each occurrence
retains the authority of its own root. See
[Configure network access](users-guide.md#configure-network-access).

### 26. Write project blocklists as arrays

*New in v0.1.0.* A project configuration file, meaning the primary
`.netsuke.toml` or any file it reaches through `extends`, must write
`env_block_var` and `fetch_block_host` as arrays. This release rejects any
other shape. A `null`, a scalar, an object, a non-finite TOML float such as
`nan`, `inf`, or `-inf`, and an array holding a non-string entry or an invalid
host pattern all stop loading with a validation error that names the field. No
discovered file layer is merged after such a failure.

The reset is what this release removes. A non-finite TOML float becomes JSON
`null` on the way to the configuration merge, and the append strategy treats a
`null` collection as a reset, so a project file could clear block entries the
operator had set and invert the promise that a project blocklist only adds
restrictions.

**Before:**

<!-- tested-example: migration-project-blocklist-before -->

```toml
# .netsuke.toml: a non-array blocklist. Earlier releases accepted this and the
# merge cleared the operator's block entries; loading is now refused.
env_block_var = nan
fetch_block_host = inf
```

**After:**

<!-- tested-example: migration-project-blocklist-after -->

```toml
# .netsuke.toml: name the additional entries explicitly.
env_block_var = ["CI_TOKEN"]
fetch_block_host = ["169.254.169.254"]
```

An empty array adds no restriction and removes none. Writing
`env_block_var = []` or `fetch_block_host = []` in a project file leaves every
operator block entry in force, and omitting the field changes nothing. Operator
configuration is unaffected by this rule, and a project blocklist that was
already an array of valid entries needs no change.

Failing closed here matters because a project blocklist only restricts access.
See [Network fetch policy](users-guide.md#network-fetch-policy) and
[Control manifest environment access](users-guide.md#control-manifest-environment-access)
for the operator surface, and
[ADR-0021](adrs/adr-0021-keep-project-fetch-policy-below-the-operator-ceiling.md)
and
[ADR-0026](adrs/adr-0026-keep-project-environment-policy-below-the-operator-ceiling.md)
for the trust boundary.

### 27. Allow the hosts that `fetch()` redirects reach

*Changed in beta4.* Earlier releases checked only the caller-supplied URL
against the network policy and let the HTTP client follow redirects itself.
Every redirect destination is now resolved and evaluated before a connection is
opened. A manifest that fetched through a redirect to a host or scheme the
policy refuses now fails with a localized diagnostic instead of silently
reaching the destination; grant that host explicitly if the redirect is
intended.

The redirect behaviour most callers depend on is retained. Statuses `301`,
`302`, `303`, `307`, and `308` are followed, relative `Location` values resolve
against the current URL, GET remains the method at every hop, and the chain
stops after five redirects. A destination that was already visited is refused
as a loop. Credentials in the URL are removed when a redirect changes origin.
The cache entry is still keyed by the original URL. See
[Network fetch policy](users-guide.md#network-fetch-policy) and
[ADR-0023](adrs/adr-0023-revalidate-every-fetch-redirect.md).

### 28. Check the manifest evaluation budgets

*Changed in beta4; the retained-byte ceiling and the recipe-expansion charge
are new in v0.1.0.* Netsuke applies resource limits while it parses, expands,
and renders a manifest, including in `help targets` queries. The defaults are
1,000,000 instructions per evaluation, 100,000,000 instructions per manifest, 1
MiB per rendered value, 16 MiB of rendered output, 4 MiB of template source,
10,000 `foreach` values, 50,000 expanded entries, and 256 MiB of modelled bytes
retained by expanded `foreach` entries.

A manifest that exceeds a limit fails with
`Manifest resource budget exhausted`. Operators can raise or narrow a limit
through trusted configuration, environment variables, or CLI flags; project
configuration and its `extends` chain may narrow an established limit but
cannot widen it. Invalid or non-positive values now fail configuration loading.
See [Resource budgets](users-guide.md#resource-budgets) for the keys,
environment variables, and flags.

The retained-byte ceiling is new in v0.1.0. Before cloning an entry for one
`foreach` item, Netsuke estimates the structure that clone retains and charges
the estimate to one shared allowance. A manifest that previously loaded can now
fail with `Manifest resource budget exhausted` when its expanded entries retain
more than 256 MiB in total. Raise the ceiling through the
`manifest_expanded_bytes` configuration key, the
`NETSUKE_MANIFEST_EXPANDED_BYTES` environment variable, or the
`--manifest-expanded-bytes` flag when a manifest genuinely needs more.

v0.1.0 also applies the rendered-manifest ceiling to delayed path-placeholder
expansion during graph construction. Manifest rendering leaves a short internal
marker where a recipe writes `{{ ins }}` or `{{ outs }}`; lowering later
replaces each accepted marker with its complete path list. Those binding bytes
were previously unbounded. A manifest that previously loaded can now fail with
`Manifest resource budget exhausted` at stage `graph_construction` when its
expanded path lists exceed the 16 MiB default. The allowance is shared by every
command, target, and action in one lowering pass, so splitting an expansion
across recipes does not reset it. Raise the ceiling through the
`manifest_rendered_manifest_bytes` configuration key, the
`NETSUKE_MANIFEST_RENDERED_MANIFEST_BYTES` environment variable, or the
`--manifest-rendered-manifest-bytes` flag when a manifest genuinely needs more.

A build that fails this way records one
`netsuke_manifest_budget_exhausted_total` count labelled
`stage="graph_construction"` and `budget="recipe_expansion_bytes"`, and the
build path reports `error_category="recipe_expansion_budget_exceeded"` in its
graph-generation telemetry. Manifest-query loads (`check` and `help targets`)
report the diagnostic without that counter.

### 29. Check the fixed template-filter ceilings

*New in v0.1.0.* Three template filters gained fixed ceilings. No flag,
configuration key, or environment variable changes them, and they apply to
discovery and build rendering alike.

- **`flatten`** allows 1,000,000 traversal visits (containers included), 100,000
  retained leaves, and a nesting depth of 128. The visit and leaf ceilings are
  shared by every `flatten` call in one manifest load, so a template loop that
  calls the filter repeatedly draws from the same allowance rather than
  multiplying its work by the iteration count. The depth ceiling applies to
  each traversal. A breach fails with an `InvalidOperation` error that names
  the exhausted ceiling. Reduce the nesting depth or the shared expansion, or
  split the work across manifests.
- **`compact`** charges each member it examines against ceilings of 100,000 per
  call and 1,000,000 per manifest; no call retains more than 100,000. When the
  per-call ceiling binds, a call that would need more fails with
  `Manifest resource budget exhausted during collection` after the 100,001st
  pull; when the manifest allowance runs out first, the call fails earlier at
  the `collection_aggregate` stage. Only the manifest-wide ceiling is shared by
  every `compact` call in one load; each call has its own 100,000 ceiling.
  Engine work that happens before a member exists, such as a repetition of an
  empty sequence or a slice with a very large start, is outside the per-member
  allowance.
- **`shell_join`** fails with `netsuke::jinja::shell::join_limit` when a join's
  encoded command line exceeds 1 MiB. Reduce the joined input, or split the
  join into smaller fragments.

See [Resource budgets](users-guide.md#resource-budgets) for these ceilings
alongside the configurable manifest-evaluation limits.

### 30. Check inputs read by file filters

*Changed in beta4; workspace confinement is new in v0.1.0.* The `contents`,
`linecount`, `hash`, and `digest` filters read through a single bounded stream:

- One read is limited to 8 MiB. That ceiling is fixed in v0.1.0: no flag,
  configuration key, or environment variable raises it. A per-call `max_bytes`
  argument can only narrow it; a larger request is clamped rather than
  rejected. Hash a larger artefact in a recipe instead.
- A symlink as the final path component is rejected unless the call passes
  `follow_symlinks=true`.
- The opened object must be a regular file, so FIFOs and devices are rejected.
- `contents` and `linecount` require UTF-8 input; `hash` and `digest` accept
  any bytes.

From v0.1.0 the same four filters are also confined to the configured workspace
([#968](https://github.com/leynos/netsuke/issues/968)). Relative paths now
resolve beneath the workspace root rather than the process working directory,
an absolute path is accepted only when it lies beneath that root, and a request
that climbs above the root — at its start or after naming a directory — or that
reaches outside it through a link in an intermediate component is refused
before any file is opened. A `..` component keeps the meaning the filesystem
gives it. A template that reads outside the workspace must move that file
inside it or name it beneath the root. A directory link on the way to the file
is followed only when its target is written as a relative path; an absolute
target is refused even when it resolves inside the workspace, so an existing
absolute-target directory link must be recreated with a relative one.

See
[Configure file reading limits](users-guide.md#configure-file-reading-limits)
for the full policy and its diagnostics.

### 31. Install Bash before generating on the Windows Bash route

*New in v0.1.0.* With `NETSUKE_WINDOWS_SHELL=bash`, `netsuke generate` now
resolves `bash.exe` from `PATH` and writes its absolute path into the saved
plan. When no `bash.exe` is available it fails with a missing-runtime
diagnostic and writes no plan; earlier releases wrote the bare name and left
resolution to a later run. Install Git or MSYS2 and put its `bin` directory on
`PATH` before generating, and regenerate a saved plan if the runtime moves.

### 32. Install the Windows MSI under the native program files directory

*New in v0.1.0.* The x64 and Arm64 MSIs now install the payload under
`C:\Program Files\netsuke` instead of `C:\Program Files (x86)\netsuke`. The
earlier authoring named `ProgramFilesFolder`, which WiX resolves to the 32-bit
directory even for a 64-bit package, so a 64-bit `netsuke.exe` was installed
beneath the directory reserved for 32-bit programs. The root now names
`ProgramFiles6432Folder`, which follows the package architecture: both shipping
MSIs install natively, and only an x86 package would use the 32-bit directory.

Installing v0.1.0 over a beta4 installation moves the payload. Windows
Installer removes the installed MSI payload, but the old directory disappears
only when nothing else remains in it; leave any unrelated files alone. The MSI
does not edit `PATH`, so a beta4 entry still names
`C:\Program Files (x86)\netsuke` after the upgrade and must be removed by hand.
Follow [Complete Windows setup](users-guide.md#complete-windows-setup) to add
the directory v0.1.0 uses instead. The executable's target location changed,
which Windows Installer treats as a new component, so the component that owns
it also carries a new identity; the previous identity remains only in a frozen
fixture that the release's MSI gate builds to prove the migration.

The beta2 and beta3 MSIs were built from generated authoring with a different
upgrade identity, so the v0.1.0 MSI does not replace them. Uninstall either
version from Installed apps first, then install v0.1.0. A beta4 installation
does not need to be uninstalled first: installing v0.1.0 replaces it in place.

Nothing else changes. Manifests, the executable name, and the package contents
are unaffected, and the MSI still ships for both x64 and Arm64.

### 33. Update scripts that parse Netsuke output

*New in v0.1.0.* Several pieces of human-readable, diagnostic, and metric text
changed. Scripts that match them need updating. JSON documents keep their
shape; the values that change are noted below.

- **Cause lines on stderr.** Default human output now prints the ordinary cause
  chain beneath the context line for graph, interpolation, and Ninja-generation
  failures, where the published betas stopped at a context line such as
  `Failed to build graph from the manifest.` A missing rule therefore reports
  both the enclosing build step and the failing reference. A cause that repeats
  the context line or the cause above it is omitted, so each message appears
  once. JSON output already listed the same chain in its `causes` array, so the
  two modes agree at the same depth, except that human output omits a message
  repeated by the layer above it. A script that parses human-readable standard
  error must tolerate the additional lines. A YAML parse failure shows a quoted
  snippet of the offending line in place of the context line. See
  [Interpret failures](users-guide.md#interpret-failures).
- **Interpolation rejections.** A rejected recipe now names the refused syntax,
  such as `unmatched backtick`, instead of quoting the recipe, in both human
  output and the JSON `causes` array. A rendered recipe can contain a value
  resolved from the environment, so repeating it would disclose that value. The
  bounded syntax cause follows the selected locale.
- **Ninja failure diagnostics.** A Ninja that cannot be started and a Ninja that
  ran and reported a failed recipe now carry separate diagnostics. A missing or
  non-executable Ninja reports `netsuke::runner::ninja_spawn_failed` instead of
  the previous `running ninja with build file …` summary; its message names the
  program that was attempted, and its help offers both remedies: install Ninja,
  or set `NETSUKE_NINJA`. A failed recipe reports
  `netsuke::runner::ninja_failed`, and its summary carries the status Ninja
  exited with. Neither summary names the temporary build file. Under `--json`,
  `code` is now set for both, where the earlier invocation-context diagnostic
  left it null. Automation that expects `code: null`, or that matches the old
  summary text, must accept the new values. See
  [Read a Ninja failure in human and JSON mode](users-guide.md#read-a-ninja-failure-in-human-and-json-mode).
- **Progress labels.** An inline `command` or `script` recipe now shows a
  localized label such as `Building hello.txt` in Ninja's progress line, where
  earlier releases showed the command text. A named rule's `description` is
  still used as written.
- **Command-list failures.** The line
  `netsuke command-list failure: action HASH, entry 2` now ends with the
  failing target when Netsuke can resolve it, as in
  `netsuke command-list failure: action HASH, entry 2 (target "report.txt")`.
- **A warning on stdout.** When stderr is the destination that rejected a write,
  for example under `netsuke build 2>&-`, the closed pipe cannot carry its own
  warning, so Netsuke writes a line beginning
  `netsuke: warning: failed to forward child stderr` to stdout. A script that
  parses stdout must tolerate that line. Forwarding loss does not change the
  build result, and JSON mode never reaches the fallback. See
  [Bounded output-forwarding metrics](users-guide.md#bounded-output-forwarding-metrics).
- **Metric labels.** The `netsuke_stdlib_which_cache_total` and
  `netsuke_stdlib_which_resolution_total` counters in the verbose metrics
  snapshot gained a `cwd_mode` label. A query that matched the previous fixed
  label set must add it. See
  [`which` resolver observability](users-guide.md#which-resolver-observability).

Generated help also shows readable value placeholders such as `<FILE>` and
`<N>`, and a rejected option value renders as
`Validation failed for <option>: <value>`.

### 34. Review colour and accessible-output selection

*New in v0.1.0.* Netsuke resolves colour, emoji, progress, accessibility, and
JSON into a single display plan before any output is written. Existing command
lines and configuration files keep working, with these visible differences:

- An empty `NO_COLOR` no longer suppresses colour or selects accessible
  output. The variable counts as set only when it has a non-empty value, which
  is what the `NO_COLOR` convention asks for. Previously any presence of the
  variable was enough.
- `--color always` styles Netsuke's own tracing messages, diagnostics, and
  help and version output even when the stream is a pipe, and overrides colour
  suppression from both `NO_COLOR` and `TERM=dumb`. Generated artefacts and
  forwarded subprocess output stay unstyled.
- Output mode is a separate decision: with `--accessibility auto` a dumb
  terminal still selects accessible mode, because it cannot render live redraws.
  `--accessibility on` and `--accessibility off` name the output mode directly
  and take precedence over every inferred choice.
- Usage errors and the human-readable configuration-load error stay plain
  under every policy.

See [Colour](users-guide.md#colour) and
[Accessible output](users-guide.md#accessible-output) for the full precedence
rules.

### 35. Use the accepted configuration value forms

*Optional, new in v0.1.0.* Configuration-file and environment deserialization
now delegates to the same parser as the command line, so mixed-case policy
values such as `color = "AlWaYs"` and `NETSUKE_COLOR=ALWAYS` are accepted
alongside the canonical lowercase spellings; the published betas accepted mixed
case only on the command line. No existing value stops working. The remaining
edges are:

- Surrounding whitespace is still not part of a policy spelling: a quoted file
  value such as `color = " always "` is rejected, while the environment value
  parser trims it, so `NETSUKE_COLOR=' always '` is accepted.
- Boolean environment variables additionally accept `1` and `0`, so
  `NETSUKE_JSON=1` enables JSON output. Configuration files keep strict Boolean
  typing.
- `NETSUKE_NO_INPUT` carries a policy check as well, so `NETSUKE_NO_INPUT=0`
  parses to `false` and is then rejected; only `true` and `1` are usable.
- List variables accept a scalar or a serialized JSON array. The indexed
  `NETSUKE_<KEY>__0` spelling remains unsupported and must be replaced with one
  of the supported forms.

See [Policy values and parsing](users-guide.md#policy-values-and-parsing) and
[ADR-0083](adrs/adr-0083-accept-environment-boolean-digits-and-case-insensitive-policies.md).

### 36. Restrict manifest environment access

*Optional, beta4.* The Jinja `env()` helper can read process environment
variables while rendering a manifest. An optional policy restricts which names
it may read; with no list configured, every name remains readable. Use arrays
in configuration files:

<!-- tested-example: migration-environment-policy -->

```toml
env_allow_var = ["CI", "PACKAGE_REGISTRY_TOKEN"]
env_block_var = ["AWS_SECRET_ACCESS_KEY", "GITHUB_TOKEN"]
```

The corresponding environment values are serialized JSON arrays, and the
command-line options take one name and can be repeated:

<!-- tested-example: migration-environment-policy-commands -->

```sh
export NETSUKE_ENV_ALLOW_VAR='["CI","PACKAGE_REGISTRY_TOKEN"]'
export NETSUKE_ENV_BLOCK_VAR='["AWS_SECRET_ACCESS_KEY","GITHUB_TOKEN"]'
netsuke --env-allow-var CI --env-block-var AWS_SECRET_ACCESS_KEY
```

Once at least one effective `env_allow_var` entry exists, names outside that
list are denied. `env_block_var` entries deny only their exact names when no
allowlist is active, and always override matching allow entries. The policy has
no glob or pattern matching.

`env_allow_var` entries in the project `.netsuke.toml`, and in every file it
reaches through `extends`, are ignored, so a checkout cannot widen the operator
allowlist or switch on default-deny. `env_block_var` entries remain cumulative
because they only restrict access. Operator configuration, and an explicitly
selected `--config` chain that does not include the project file, keep their
grants. See
[Control manifest environment access](users-guide.md#control-manifest-environment-access).

### 37. Declare `[[shells]]` only in operator configuration

*Optional, new in v0.1.0.* An operator can declare additional
structured-command shells with a `[[shells]]` registry. A definition names the
shell, the program that name would run, and the fixed arguments that program
receives. Declare the key only in system or user operator configuration: a
project `.netsuke.toml`, a file selected with `--config` or `NETSUKE_CONFIG`,
and the environment each reject it with a configuration-key error before any
manifest is compiled, so a checked-in Netsukefile cannot widen the shells a
build may run. The definitions merge by concatenation, and the merged registry
may not reuse a built-in name or declare a name twice.

A configuration that declares no `[[shells]]` key keeps the built-in shells and
needs no change. If a project `.netsuke.toml`, a file selected with `--config`
or `NETSUKE_CONFIG`, or the environment already carries the key, remove it
there or move those definitions to operator configuration, because startup now
fails the authority check before compiling a manifest. See
[Configure shell definitions](users-guide.md#configure-shell-definitions) for
the definition fields, the merge rules, and the validation diagnostics.

### 38. Adopt the graph export and the linter

*Optional, new in v0.1.0.* Two additions help tooling and review:

- `netsuke --json help targets --edges` adds a versioned `graph` object with
  authored dependency edges and unrendered recipes beside the existing
  catalogue. The root-level `--json` option must precede `help`; omitting
  `--edges` preserves the previous output. See the
  [graph export reference](users-guide.md#export-dependency-edges-and-raw-recipes).
- `netsuke check` analyses a manifest for likely mistakes without running it.
  It is compiled only with the `lint` Cargo feature, so the v0.1.0 release
  binaries do not include it; build from source with `--features lint` to try
  it. See
  [Lint a manifest with `netsuke check`](users-guide.md#lint-a-manifest-with-netsuke-check).

### 39. Exercise a release candidate in downstream CI

*Optional, new in v0.1.0.* Run a downstream Netsukefile quality gate against a
proposed candidate to find migration problems before the release. Pin the
installer action reference and its `revision` input to the same candidate
commit, and state the package version that the candidate must report:

<!-- tested-example: migration-release-candidate-action -->

```yaml
- name: Install Netsuke release candidate
  id: netsuke
  uses: leynos/netsuke/.github/actions/install-release-candidate@<candidate-sha>
  with:
    revision: <candidate-sha>
    expected-version: 0.1.0-beta4

- name: Run the selected Netsuke gate
  env:
    NETSUKE: ${{ steps.netsuke.outputs.binary }}
  shell: bash
  run: |
    "$NETSUKE" build all
```

The required `revision` and `expected-version` inputs cause the installer to
build the exact checked-out candidate. The optional `repository` input names
the GitHub `owner/name` to fetch it from, and defaults to `leynos/netsuke`. It
exposes verified `binary`, `revision`, and `version` outputs only after the
resolved commit and `netsuke --version` match. On Windows, `binary` names the
built `netsuke.exe`; invoke that output directly rather than constructing a
platform-specific path.

Netsuke's own v0.1.0 release is admitted by three pinned downstream migration
canaries, which its release workflow runs against the exact candidate; see
[release-admission migration canaries](release-admission-canaries.md). A
downstream gate like the one above needs nothing from that process.

## Source builders

### 40. Select the pinned Rust toolchain

*Required throughout the beta series; the pinned date moves with each release.*
Source builds require the dated nightly pinned in `rust-toolchain.toml`. Inside
a checkout, `rustup` selects that toolchain automatically, so no command-line
argument is required. Registry installs run outside the checkout and must
select the same nightly explicitly:

<!-- tested-example: migration-crates-io-install -->

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

#### Published beta1 installation

The v0.1.0-beta1 release has no uploaded prebuilt artefacts.
`cargo binstall netsuke-build` therefore cannot fetch a prebuilt beta1 binary,
and no beta1 Debian (`.deb`), RPM (`.rpm`), macOS (`.pkg`), or Windows (`.msi`)
package exists. The users' guide tagged with that release described planned
packaging, not published artefacts.

For beta1, compiling `netsuke-build` from crates.io is the only available
installation path:

<!-- tested-example: migration-beta1-install -->

```sh
rustup toolchain install nightly-2026-06-25
RUSTFLAGS=-Zpolonius=next cargo +nightly-2026-06-25 install netsuke-build --version 0.1.0-beta1 --locked
```

PowerShell cannot use that `RUSTFLAGS=...` prefix, so set the variable in the
environment before running `cargo`:

<!-- tested-example: migration-beta1-install-powershell -->

```powershell
rustup toolchain install nightly-2026-06-25
$env:RUSTFLAGS = "-Zpolonius=next"
cargo +nightly-2026-06-25 install netsuke-build --version 0.1.0-beta1 --locked
```

`--version 0.1.0-beta1` selects the beta1 crate. `--locked` uses the
`Cargo.lock` shipped in the published crate. `nightly-2026-06-25` is the
compiler contract recorded for beta1, and `-Zpolonius=next` is required because
that nightly predates 2026-08-04; nightlies from that date enable Polonius by
default.

Do not mix this command with the current `nightly-2026-11-10` command above:
each selects the toolchain its release was built with. The command installs the
`netsuke` executable, and Ninja must be on `PATH` when it runs.

### 41. Install the linker the build standard uses

*Changed in beta4.* Builds that run inside a checkout take a committed build
standard, because `.cargo/config.toml` is auto-discovered rather than opt-in.
There is nothing to enable for the compiler part: the parallel `rustc` front
end applies on every platform, and the pinned nightly above supplies the
compiler it needs.

Linux is the exception. That configuration also passes `-fuse-ld=mold`, and
`mold` is a separate program the compiler must be able to find. On Linux,
install it before the first build:

<!-- tested-example: migration-install-build-tools -->

```sh
make install-build-tools
export PATH="${BUILD_TOOLS_PREFIX:-$HOME/.local}/bin:$PATH"
```

The installer unpacks the pinned release into `$(BUILD_TOOLS_PREFIX)/bin`,
`~/.local/bin` by default, and does not edit any shell profile; the `PATH`
export above is therefore a manual step, and one to keep for any later shell.
The Make targets add that directory for the recipes they run, so a build driven
by `make` needs no export. A distribution `mold` on `PATH` also works for a
local install, though the development gates additionally check the version
against `tools/mold/VERSION`.

Without it the build fails at link time rather than falling back quietly: the
linker is named explicitly. macOS and Windows name no linker and need no extra
prerequisite; neither does any platform once `.cargo/config.toml` is removed. A
registry install builds from packaged source, where that file is absent, so it
never needs `mold`.

The opt-in `install-dev-fast` and `dev-fast-check` targets are gone. The
acceleration is the default now: `install-build-tools` installs the pinned
linker, and `check-build-tools` verifies it is present and is the pinned
version. `make build`, `make test`, `make lint`, and `make typecheck` depend on
that check, so a missing prerequisite is reported as such rather than surfacing
later as a linker error.

The [users' guide](users-guide.md#install-netsuke) covers installation, and the
[developers' guide](developers-guide.md#the-build-standard)
records the standard's rationale and the release and coverage builds it
excludes.

## Rust API callers

Netsuke is intended to be used as a command-line build tool. The only surfaces
it commits to are the Netsukefile manifest format and the graph export.
Everything else — the Rust API described below included — is private in intent
and unstable in practice: it may change shape, or vanish, in any release
without a deprecation period. Reliance on it is conditional on tracking those
changes.

### 42. Update struct literals and exhaustive matches

*New in v0.1.0 unless noted.* Several public types gained fields or variants
and none of them is `#[non_exhaustive]`, so literals and exhaustive matches
stop compiling until they are updated:

| Type              | Addition                                                                                                                                                                                                                                                                              | What to write                                                                                |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `Target`          | `description` (beta3) and `console`                                                                                                                                                                                                                                                   | `description: None` and `console: false` for the previous behaviour.                         |
| `BuildEdge`       | `output_visibility` and `progress_label`                                                                                                                                                                                                                                              | `output_visibility: EdgeOutputVisibility::Buffered` and `progress_label: None`.              |
| `Recipe::Command` | `isolation`                                                                                                                                                                                                                                                                           | `isolation: CommandIsolation::Shared` in literals; add `..` to patterns.                     |
| `Action`          | `names_hidden_output`                                                                                                                                                                                                                                                                 | `names_hidden_output: false` for the previous behaviour.                                     |
| `NinjaGenError`   | `ConsoleDependencyOnly`, `ConsolePoolConflict`, `DepfileDeclaredAsOutput`, `HiddenOutputUnavailable`, `InvalidActionId`, `InvalidCommandIsolation`, `InterpreterBindingRequired`, `InterpreterResolutionFailed`, `PowerShellParentCommandLineTooLong`, `PowerShellCommandLineTooLong` | An arm for each variant, or a `_` arm. Callers that only propagate the error need no change. |
| `RunnerError`     | `NinjaSpawnFailed`, `NinjaFailed`, `HelpTargetsEdgesRequireJson`, and, with the `lint` feature, `LintThresholdExceeded`, `CheckPolicy`, and `CheckSourceIndex`                                                                                                                        | An arm for each variant, or a `_` arm.                                                       |

*Table 2: Public types whose literals and matches need updating.*

Deserialized manifests remain compatible, because every new manifest field has
a default.

The developers' guide lists every variant of both enums with the condition it
reports; see
[Error enums at the generation and runner boundaries](developers-guide.md#error-enums-at-the-generation-and-runner-boundaries).

`Action::names_hidden_output` defaults to `false` and is omitted from the
serialized action only at that default, so an action that does not opt in keeps
its digest and its generated text; an action that sets it serializes the
`true`. Manifest lowering always uses the default, because `Action` has no
deserialization path. Generation returns
`NinjaGenError::HiddenOutputUnavailable` for an action that asks to name its
edge's phony output on an edge that has none.
[Rely on phony and always work running](users-guide.md#rely-on-phony-and-always-work-running)
describes what opting in does and when a graph is refused for it.

`RunnerError::NinjaSpawnFailed` and `RunnerError::NinjaFailed` separate a Ninja
that could not be started from one that ran and failed;
[Update scripts that parse Netsuke output](#33-update-scripts-that-parse-netsuke-output)
describes the diagnostics they carry.

### 43. Bind `reason` on `IrGenError::InvalidCommand`

*New in v0.1.0.* The `snippet: String` field of `IrGenError::InvalidCommand` is
replaced by `reason: &'static str`. A rejection now names the syntax it refused
instead of quoting the rejected command, because a rendered recipe can contain
a value resolved from the environment. A pattern match that binds or
destructures `snippet` must change to bind the new field or ignore it.

**Before:**

<!-- tested-example: migration-invalid-command-reason-before -->

```rust,no_run
use netsuke::ir::IrGenError;

fn describe(err: IrGenError) -> String {
    match err {
        IrGenError::InvalidCommand { snippet, .. } => snippet,
        other => other.to_string(),
    }
}
```

**After:**

<!-- tested-example: migration-invalid-command-reason-after -->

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
callers that inspect it; its `Display` renders the localized message alone. The
bounded cause inside that message follows the selected locale, while `reason`
remains the static English description. The command is retained for Rust
callers and is not rendered.

### 44. Move console scheduling onto the edge

*New in v0.1.0.* The edge, not the action, selects the console pool. An
`Action::pool` of `Some("console")` no longer gives a `Buffered` edge console
scheduling, because Netsuke clears the inherited rule-level binding on edges
that did not opt in. A caller that relied on the action pool alone must set
`output_visibility` to `EdgeOutputVisibility::Immediate` to keep it.
`Immediate` and a custom action pool are mutually exclusive: generation rejects
a pool other than `console` on a console edge, so clear the pool or set it to
`console`. `Action::pool` has no manifest counterpart; a manifest expresses the
same choice with `console: true`.

### 45. Resolve build-graph outputs through the accessors

*Changed in beta4.* The intermediate build graph owns each logical build edge
once, however many outputs it declares, and indexes every output alias,
explicit and implicit, to a stable `EdgeId`. The public `BuildGraph::targets`
map, which held one cloned edge per output, is gone. Use:

- `BuildGraph::edges` to iterate each logical edge exactly once;
- `BuildGraph::output_paths` to iterate every output alias, explicit and
  implicit;
- `BuildGraph::target_for_output` to fetch an output together with its edge;
- `BuildGraph::edge_id_for_output` to obtain the edge's stable identity.

Count logical edges with `edge_count()`. Note that `output_paths()` and
`output_count()` also include implicit outputs, which the old `targets` map
never held. Code that needs only the declared explicit outputs should iterate
`edges()` and read each edge's `explicit_outputs`.

### 46. Bind the interpreter through the Rust API

*New in v0.1.0.* The library entry points `generate`, `generate_into`,
`generate_with_shell`, and `generate_bundle` resolve the platform default
interpreter before rendering. On Windows they bind
`<System>\WindowsPowerShell\v1.0\powershell.exe` for PowerShell recipes through
the known-folder locator, and return
`NinjaGenError::InterpreterResolutionFailed` when that lookup fails. For Bash,
and on every other platform, they bind nothing. Rendering a recipe that needs
an unbound interpreter returns `NinjaGenError::InterpreterBindingRequired`,
while a dependency-only graph still renders because it has no command.

Call `generate_with_interpreter` or `generate_bundle_with_interpreter` to
supply the binding. Construct the `InterpreterExecutable` with
`InterpreterExecutable::from_absolute_path`, which rejects a relative path and
a path containing a NUL byte. Recipe rendering is a pure function of the graph,
shell, and binding, so the trust decision belongs to the embedder: no
Authenticode signature is checked, and Ninja launches whatever file occupies
the bound path at execution time. Choose a location the embedder controls.

### 47. Resolve colour, emoji, and progress once

*New in v0.1.0.* Rust callers of the output API must migrate:

- `netsuke::output_prefs::resolve_from_theme` is removed. Use
  `resolve_from_signals` with captured `EnvSignals`, or the existing `resolve`
  and `resolve_with` when an environment seam is what the caller holds.
  `resolve_from_theme_with` remains available for callers that hold a theme
  preference and an environment reader rather than captured signals.
- `netsuke::display_plan` is new. `resolve_display_plan` is a `const fn` over
  `DisplayPolicies` and `TerminalFacts` that returns the whole `DisplayPlan`,
  so a caller can make every presentation decision once instead of re-deriving
  it per adapter.
- `netsuke::output_mode::resolve` is removed, because it read the environment
  itself. Capture `EnvSignals::read` with the caller's own environment seam and
  pass it to `EnvSignals::resolve_output_mode`, or use `resolve_with`, which
  keeps its signature.
- `netsuke::runner::run` and `run_with_ninja_program` take a `DisplayPlan` in
  place of the `OutputPrefs` they used to accept.
- `netsuke::cli::parse_with_localizer_from` takes a third argument, the Clap
  `ColorChoice` for help and version output. `netsuke::cli::ColorChoice` is
  re-exported so a caller need not depend on Clap directly.
- `Cli::display_policies` is new, and `AccessibilityPolicy::explicit_override`,
  `EmojiPolicy::unicode_override`, and `ProgressPolicy::is_enabled` expose the
  policy values a caller needs to build `DisplayPolicies` by hand.

The policy enums `ColourPolicy`, `ProgressPolicy`, `EmojiPolicy`, and
`AccessibilityPolicy` no longer implement `clap::ValueEnum` (beta3). Parse them
with `str::parse`; accepted spellings remain case-insensitive and are listed in
[Policy values and parsing](users-guide.md#policy-values-and-parsing).

### 48. Pass process options and an explicit child environment

*Changed in beta3.* Callers constructing `NinjaBuildRequest` or
`NinjaToolRequest` must replace `cli: &cli` with `options: &options`, a
`NinjaProcessOptions`, and supply the required `stderr_mode: StderrMode` field.
`NinjaProcessOptions::working_dir` is `Option<Utf8PathBuf>`, and the program
and build-file parameters of the convenience wrappers take `&Utf8Path`, so
callers holding `std::path::Path` values must convert them.

**Before:**

A beta2 request literal:

<!-- tested-example: migration-ninja-request-before -->

```rust,no_run
use netsuke::runner::{BuildTargets, CommandEnv, NinjaBuildRequest, StderrMode};
use std::path::Path;

let targets = BuildTargets::default();
let build = NinjaBuildRequest {
    program: Path::new("ninja"),
    cli: &cli,
    build_file: Path::new("build.ninja"),
    targets: &targets,
    env: &CommandEnv::inherit(),
    stderr_mode: StderrMode::from_json_enabled(cli.json),
};
```

**After:**

The same literal on the beta3 shape:

<!-- tested-example: migration-ninja-request-after -->

```rust,no_run
use netsuke::runner::{
    BuildTargets, CommandEnv, NinjaBuildRequest, NinjaProcessOptions, StderrMode,
};
use camino::Utf8Path;

let targets = BuildTargets::default();
let options = NinjaProcessOptions::default();
let build = NinjaBuildRequest {
    program: Utf8Path::new("ninja"),
    options: &options,
    build_file: Utf8Path::new("build.ninja"),
    targets: &targets,
    env: &CommandEnv::inherit(),
    stderr_mode: StderrMode::Forward,
};
```

`NinjaToolRequest` changes the same way, with `tool:` in place of `targets:`.

To control the environment of the Ninja child, construct a `CommandEnv`, name
the variables to add, and pass it through the request forms:

- `run_ninja_with` runs a build described by a `NinjaBuildRequest`;
- `run_ninja_tool_with` runs `ninja -t <tool>` described by a
  `NinjaToolRequest`.

Overrides are additive: variables not named are inherited. The injected `PATH`
governs what commands the Ninja child can see. Relative program names remain
valid and resolve through that child `PATH`; supply an absolute `program` only
when executable selection must stay isolated from the injected `PATH`. Both
request types borrow their fields, so one `CommandEnv` and one
`NinjaProcessOptions` can serve several invocations.

Ninja subprocess spans and warning events carry two bounded fields,
`env_override_count` and `path_overridden`, so environment-caused failures are
diagnosable from logs. Variable names and values are never recorded;
`CommandEnv`'s `Debug` output is redacted to the same counts. Worked examples
live in the developers' guide's
[Ninja invocation with an explicit environment](developers-guide.md#ninja-invocation-with-an-explicit-environment)
section.

### 49. Use the cached CLI configuration API

*Changed in beta3.* Callers of the configuration API must update to the cached
configuration discovery flow. `ConfigEnvProvider` is the public environment
seam, and `ConfigStdEnvProvider` supplies process-backed access for production
callers. Tests and other adapters can implement `ConfigEnvProvider` without
mutating the process environment.

For the normal flow:

1. Call `resolve_json_and_layers_outcome_with_env` with a
   `ConfigEnvProvider`.
2. Call `emit_diagnostics()` after tracing is configured, then call
   `into_layers()` on the returned `DiscoveryOutcome`.
3. Pass the resulting `DiscoveredLayers` to
   `merge_with_cached_file_layers` with the same environment provider.

`DiscoveryOutcome` owns the deferred diagnostics until `emit_diagnostics()` and
the discovered layers until `into_layers()`. Reusing the same discovered layers
avoids a second configuration-file discovery and loading pass.
`merge_with_config` and `merge_with_config_and_env` remain standalone
alternatives: each discovers and merges configuration in one call. The
developers' guide's
[Cached configuration merge](developers-guide.md#cached-configuration-merge)
section has the details.

### 50. Review the smaller API changes

- **Glob queries.** `manifest::glob_paths(pattern, base)` takes the base
  directory explicitly and continues to return any matching UTF-8 file path,
  because its callers own their downstream escaping; only the Jinja `glob()`
  helper applies the shell-word allowlist. On Unix, a literal backslash in a
  matched name is now preserved rather than rewritten to `/` (v0.1.0).
- **File-reading budget.** `StdlibConfig::with_file_max_read_bytes` changes
  the 8 MiB ceiling for an embedder. The `netsuke` binary always uses the
  default.
- **Timing output.** `VerboseTimingReporter::new` keeps its stderr sink;
  callers that need to capture summaries can opt into
  `VerboseTimingReporter::with_writer`. See the developers' guide's
  [Verbose timing sink](developers-guide.md#verbose-timing-sink) section.
- **Convenience wrappers.** `run_ninja` and `run_ninja_tool` keep their
  behaviour: the child inherits the calling process's environment.

## Release-workflow callers

These changes affect only repositories that call this repository's reusable
workflows or actions. Manifests, local builds, and the published crate are
unchanged. The [developers' guide](developers-guide.md#release-publication)
records the job graph, the verification each job performs, and the recovery
runbook.

### 51. Pass the full candidate commit to the release workflows

*New in v0.1.0.* Two inputs now carry a binding requirement:

- `./.github/workflows/build-and-package.yml` gained a required `commit`
  input. A caller that omits it is refused when the workflow is invoked.
- The `commit` input of `./.github/actions/upload-declared-assets` must match
  the `commit` every producer recorded.

In both places the value must be the full, lowercase 40-character hexadecimal
commit the release publishes. An abbreviated SHA, an uppercase spelling, a tag,
or a branch name is refused: the producer checks out that value and refuses to
build when the checkout's `HEAD` differs. Forward `release.yml`'s
`metadata.candidate_commit` output rather than deriving the value from the
triggering ref, because only the metadata job applies the spelling rule. Pull
requests that call `release.yml` itself are unaffected.

### 52. Pass `publish: true` from a reusable release call that publishes

*New in v0.1.0.* A reusable call to `release.yml` no longer publishes merely
because a push trigger reached it. The workflow decides publication from the
caller's own inputs: a caller that passes `dry-run: true` never publishes, even
beside `publish: true`, and a caller must pass `publish: true` to authorize the
draft release, its asset uploads, and the finalization that un-drafts it. An
unauthorized run still builds, packages, and stages its artefacts, and the
authorization step records the denial reason in its outputs.

Add `publish: true` to the caller job's `with:` block in every reusable caller
that publishes. A caller that relied on an inherited push trigger to publish
now stops at the draft release instead of filling and publishing it. Callers
that already passed `publish: true` need no change, and a direct `v*.*.*` tag
push of `.github/workflows/release.yml` keeps its previous behaviour.

Callers that only rehearse are unaffected: `publish` defaults to `false`, and
`dry-run: true` still suppresses build diagnostic artefact uploads. Each run's
authorization decision also appears in the job summary and as a
`Release authorization` notice, with fixed fields and a bounded reason
category, so a caller can confirm what the run decided without reading the
step's outputs. The
[users' guide](developers-guide.md#choose-whether-a-reusable-release-call-publishes)
states the rules, and
[ADR-0082](adrs/adr-0082-authorize-release-writes-from-the-callers-policy.md)
records the decision.

### 53. Expect stricter release publication

*New in v0.1.0.* Four behaviours matter to anyone re-running a release:

- **The packaged crate is validated offline before upload.** The package
  identity, the single recorded `.crate`, its SHA-256 digest, and the packaged
  `Cargo.toml` must agree with the run. A dry run must record no release tag.
- **Only declared assets are uploaded.** Producer records are bound to the
  candidate commit and the workflow run; a stale, missing, doubled, or
  undeclared release-shaped artefact is refused before any asset is
  transferred. An attached asset with the recorded digest is skipped; one with
  different bytes stops the run and is never replaced, so a rerun cannot swap a
  release's bytes for a second build's.
- **A release stays a draft until it is verified.** A later job downloads
  every attached asset and compares it with the recorded digests, and the
  finalizer un-drafts the release only when every declared asset holds its
  recorded digest and no undeclared attachment is present.
- **Publication requires packaging and enforced admission.** A publishing run
  requires the `package-crate` and `release-admission-canaries` jobs to succeed
  before any job that writes starts. The crates.io publisher, the release
  publisher, inventory verification, and finalization each declare both, and
  each also requires the gate's enforcement to be on, its outcome to be
  `success`, and its `candidate_commit` output to name the run's own commit.
  Enforcement follows the run's mode, so a pull-request dry run observes rather
  than enforces and its rehearsal lane keeps running after a failed package or
  a refused admission.

The admission gate refuses with `error_category=missing_evidence` while the run
has no `release-admission-evidence` manifest, or while the manifest lacks a
required result. Attribution is checked after identity and results: a manifest
that passes those checks is refused with `error_category=untrusted_evidence`
when its bytes do not hash to the digest the producer job published. The
`release-admission-evidence` job writes the manifest after the downstream
canary jobs conclude, including skipped ones, and records a canary whose
provenance record is missing, or carries no completion time, as that canary's
failure. A produced manifest is therefore not proof that every canary ran: a
canary counts as successful only when its job succeeded and its provenance
record names this candidate and reports a pass. Each canary result keeps the
time its run completed, so a rerun cannot present an old result as fresh. The
manifest also includes the `history_scan` result from the candidate's
full-history scan and the `release_candidate` result from candidate packaging
and offline validation.

Both refusals are deliberate: the path that published without evidence is
closed, and a same-run document that the producer did not write is refused.
Every write job skips when admission fails. The admission job runs the gate
from this repository's own workflow commit, so a calling workflow cannot supply
an older or modified gate that reports a more favourable decision. A caller of
the reusable `release.yml` needs no new input for admission, because the
producer runs inside the workflow. See
[Install Netsuke](users-guide.md#install-netsuke) for the caller-visible rules
and the conditions the manifest must satisfy.

No new release input was added: the dry run and the publishing lane keep using
the same `dry-run` output.

## What does not need to change

- A manifest that declares `netsuke_version: "1.0.0"`, uses only scalar
  commands, `sources`, `deps`, and rules, and does not rely on the behaviours
  listed for manifest authors above, builds unchanged.
- Every new manifest field — `description`, `console`, `dependency_order`, and
  `command_isolation` — is optional, and its default preserves the earlier
  behaviour.
- A recipe that never places a marker inside a backtick substitution, a `$'…'`
  string, or a command substitution containing `case` lowers as before.
- A project blocklist that was already an array of valid entries, and all
  operator configuration, load unchanged.
- A configuration that declares no `[[shells]]` key keeps the built-in shells.
- Every configuration value spelling the betas accepted is still accepted.
- Generated Ninja files and graph exports are unaffected by the build-graph API
  change. Generated text does change shape for executable phony and `always`
  edges.
- The convenience wrappers `run_ninja` and `run_ninja_tool` keep their
  child-process behaviour.
- `VerboseTimingReporter::new` continues to write timing summaries to stderr.
- A reusable release caller that already passes `publish: true`, and a direct
  `v*.*.*` tag push of `release.yml`, publish as before.

## Migration checklist

Manifest authors:

- [ ] Declare `netsuke_version: "1.0.0"` in every mapping-root manifest.
- [ ] Replace `$in` and `$out` in `script:` recipes with `{{ ins }}` and
  `{{ outs }}`.
- [ ] Replace `$$NAME` with `$NAME` in recipes.
- [ ] Remove a backslash written directly before `{{ ins }}` or `{{ outs }}`.
- [ ] Separate `#` from a preceding `)` that closes a substitution containing
  `case`.
- [ ] Move a marker out of a command substitution that contains a `case`
  construct or reads as a `case ... in` header.
- [ ] Rewrite heredoc delimiters that contain `$`, a backtick, an unclosed
  quote, or a line continuation.
- [ ] Start every heredoc body at the unquoted newline that ends its declaring
  command line.
- [ ] Move markers out of backtick nesting that closes across its owning region.
- [ ] Move `{{ ins }}` and `{{ outs }}` outside `$'…'` strings, and rewrite
  `$'…'` strings that contain a backslash.
- [ ] Remove dependency cycles, including those through `order_only_deps`.
- [ ] Rename files matched by `glob()` whose names contain whitespace, commas,
  or shell punctuation.
- [ ] Add `cwd_mode='workspace-recursive'` where a manifest relied on workspace
  executable discovery.
- [ ] On Windows, write recipes in PowerShell syntax or set
  `NETSUKE_WINDOWS_SHELL=bash`.
- [ ] Close every quoted string, here-string, comment, and substitution inside
  the shared PowerShell list entry that opened it.
- [ ] Move any declared target or output out of `.netsuke/phony`.
- [ ] Regenerate stored `netsuke generate` output and any saved plan that is
  still executed.

Command-line users and operators:

- [ ] Move restrictions that exist only in system configuration into a layer
  that still applies when a user file is present.
- [ ] Flatten any `extends` chain longer than 64 files.
- [ ] Move project fetch grants to operator configuration, or trust the checkout
  explicitly.
- [ ] Write project `env_block_var` and `fetch_block_host` values as arrays.
- [ ] Allow the hosts that `fetch()` redirects reach.
- [ ] Raise `manifest_expanded_bytes` or `manifest_rendered_manifest_bytes`
  where a large manifest exhausts the new allowances.
- [ ] Reduce `flatten`, `compact`, and `shell_join` inputs that exceed the fixed
  ceilings.
- [ ] Move any `contents`, `linecount`, `hash`, or `digest` read that leaves the
  workspace into it.
- [ ] On the Windows Bash route, install Bash before running `netsuke generate`.
- [ ] On Windows, remove the `C:\Program Files (x86)\netsuke` entry from `PATH`,
  and uninstall a beta2 or beta3 MSI before installing v0.1.0.
- [ ] Update scripts that parse progress labels, command-list failure lines,
  stdout, or the `which` metric labels.
- [ ] Where a script parses human-readable stderr, tolerate the additional cause
  lines.
- [ ] Where automation parses Netsuke errors, match
  `netsuke::runner::ninja_spawn_failed` and `netsuke::runner::ninja_failed`
  rather than the old summary text.
- [ ] Give `NO_COLOR` a non-empty value where colour must stay off.
- [ ] Declare `[[shells]]` only in system or user configuration, not in a
  project file, a `--config` file, or the environment.

Source builders:

- [ ] Install the pinned Rust toolchain.
- [ ] On Linux, install the pinned linker before the first checkout build.

Rust API callers:

- [ ] Add `console` and `description` to `Target` literals.
- [ ] Add `output_visibility` and `progress_label` to `BuildEdge` literals.
- [ ] Add `isolation` to `Recipe::Command` literals.
- [ ] Add `names_hidden_output` to `Action` literals.
- [ ] Add the eight `NinjaGenError` variants listed in table 2 to exhaustive
  matches.
- [ ] Add arms for `RunnerError::NinjaSpawnFailed` and
  `RunnerError::NinjaFailed`, or a wildcard arm, to exhaustive matches.
- [ ] Bind `reason` instead of the removed `snippet` field in matches on
  `IrGenError::InvalidCommand`.
- [ ] Move console scheduling that relied on `Action::pool` onto
  `BuildEdge::output_visibility`.
- [ ] Replace `BuildGraph::targets` with the graph accessors.
- [ ] Supply an interpreter binding where a recipe needs one.
- [ ] Pass a `DisplayPlan` to `runner::run`.
- [ ] Replace `cli` with `options` and add `stderr_mode` in `NinjaBuildRequest`
  and `NinjaToolRequest` literals.

Release-workflow callers:

- [ ] Pass the full, lowercase 40-character commit to `build-and-package.yml`
  and `upload-declared-assets`.
- [ ] Pass `publish: true` from every reusable call that publishes the release.

## Common errors and fixes

The default output prints a context line and then the cause chain. Each cause
below appears beneath that line, and in the `causes` array when the command is
run with `--json`.

- **Context line:** `Failed to build graph from the manifest.` or
  `Failed to load manifest at Netsukefile.`
  - **Fix:** Match the first specific cause printed beneath the line against the
    entries below.
- **Error:** `[netsuke::manifest::schema_version] The manifest must declare
  'netsuke_version'.`
  - **Fix:** Add `netsuke_version: "1.0.0"` to the manifest
    ([section 1](#1-declare-the-supported-manifest-schema-version)).
- **Error:** `[netsuke::manifest::schema_version] 'netsuke_version' must be a
  semantic-version release in MAJOR.MINOR.0 form.`
  - **Fix:** Declare exactly `"1.0.0"`, as a quoted string without a patch,
    prerelease, or build suffix
    ([section 1](#1-declare-the-supported-manifest-schema-version)).
- **Error:**
  `Invalid command interpolation: escape sequence before a recipe marker.`
  - **Fix:** Remove a backslash written directly before a marker
    ([section 4](#4-rewrite-markers-that-follow-a-backslash)).
- **Error:**
  `Invalid command interpolation: recipe marker inside a protected shell region.`
  - **Fix:** Move the marker out of backticks, `$( … )`, or a `$'…'` string
    ([section 9](#9-rewrite-backtick-substitutions-that-cross-their-owning-region)
    and [section 10](#10-move-markers-out-of-ansi-c-strings)).
- **Error:** `Invalid command interpolation: escape-bearing ANSI-C quote.`
  - **Fix:** Rewrite the `$'…'` string as an ordinary quoted string, or drop the
    escape ([section 10](#10-move-markers-out-of-ansi-c-strings)).
- **Error:** `Ambiguous command substitution boundary at character N; separate
  the substitution closer from a following '#'.`
  - **Fix:** Separate or escape the `#`
    ([section 5](#5-separate-a-substitution-closer-and-a-following-)).
- **Error:**
  `Invalid command interpolation: unsupported heredoc delimiter syntax: expansion.`
  The final word names the rejected form, for example `unclosed quote`.
  - **Fix:** Rewrite the delimiter
    ([section 7](#7-update-heredoc-delimiters-the-tracker-cannot-model)).
- **Error:** `Invalid command interpolation:` followed by
  `unsupported heredoc boundary: command substitution newline.` The final words
  name the region that holds the newline.
  - **Fix:** Start the heredoc body on its declaring command line
    ([section 8](#8-update-heredoc-boundaries-the-tracker-cannot-place)).
- **Error:** `PowerShell command-list entry N ends inside REGION; close that
  region or merge the entry with the next one.`
  - **Fix:** Close the named region inside its own entry
    ([section 16](#16-close-every-shared-powershell-command-list-entry)).
- **Error:** `recipe text contains an unsafe Ninja control character`
  - **Fix:** Remove carriage returns and NUL bytes from the script
    ([section 11](#11-keep-carriage-returns-and-nul-bytes-out-of-scripts)).
- **Error:**
  `Circular dependency detected: ["headers.stamp", "tool", "headers.stamp"].`
  - **Fix:** Break the cycle the list names
    ([section 12](#12-remove-dependency-cycles)).
- **Error:** `The path '.netsuke/phony/report' is reserved for Netsuke's
  generated build state.`
  - **Fix:** Move the declared target or output out of the reserved directory
    ([section 17](#17-expect-phony-and-always-work-to-run)).
- **Error:** `Manifest resource budget exhausted`
  - **Fix:** Reduce the manifest's expansion, or raise the named limit in
    operator configuration
    ([section 28](#28-check-the-manifest-evaluation-budgets)). The `collection`
    stages name the fixed `compact` ceilings, which cannot be raised
    ([section 29](#29-check-the-fixed-template-filter-ceilings)).
- **Error:** `File 'PATH' is outside the workspace; file-reading filters read
  only within the configured workspace root.`
  - **Fix:** Move the file into the workspace, or name it beneath the root
    ([section 30](#30-check-inputs-read-by-file-filters)).
- **Error:**
  `Validation failed for 'env_block_var': invalid type: null, expected a sequence`
  - **Fix:** Replace the project `env_block_var` value with an array of variable
    names. Use `[]` only when the project adds no entry; an empty array removes
    no operator restriction
    ([section 26](#26-write-project-blocklists-as-arrays)).
- **Error:** `Validation failed for 'fetch_block_host': invalid type: null,
  expected a sequence`
  - **Fix:** Replace the project `fetch_block_host` value with an array of valid
    host patterns. Use `[]` only when the project adds no entry.
- **Error:** ``Could not start the Ninja program `ninja`.``
  - **Fix:** Install Ninja so the named program is on `PATH` and executable, or
    set `NETSUKE_NINJA` to the path of a Ninja executable.
- **Error:** `Dependency-only entries cannot select the console pool.`
  - **Fix:** Remove `console: true` from any action or target that has no
    recipe.
- **Error:** `Build edge 'build/stamp' cannot select the console pool because
  its action is dependency-only.`
  - **Fix:** For Rust callers, enable console scheduling only on an edge whose
    action has a recipe.
- **Error:** `Build edge 'build/stamp' selects the console pool but its action
  requests custom pool 'compile'.`
  - **Fix:** For Rust callers, remove the conflicting `Action::pool` value or
    set it to `console`.
- **Error:** `the Bash legacy recipe interpreter is not bound to an executable`
  - **Fix:** For Rust callers, supply a binding
    ([section 46](#46-bind-the-interpreter-through-the-rust-api)).
