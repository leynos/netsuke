# Architectural decision record (ADR) 0019: Select allow-listed structured-command shells

## Status

Accepted. Netsuke will retain Boolean structured-command shell selection and
add named selection through a finite built-in registry plus trusted
configuration entries.

## Date

2026-09-02

## Context and problem statement

[RFC 0001 section 10.1](../rfcs/rfc-0001-structured-command-blocks-and-argv-templates.md#101-selection-and-source-handling)
defines `shell: true` for a structured command block. It selects the platform
shell and treats `invoke` as shell source. The RFC deliberately defers a named
selector in section 23, leaving manifests unable to request a known shell
dialect without falling back to legacy recipe-wide behaviour or a `script` item.

The selector must preserve the compatibility meaning of both Boolean values,
keep arbitrary executable paths and interpreter arguments out of the
Netsukefile, and establish one trusted authority for adding shells. It must
also keep shell source distinct from RFC 0001's direct argument-vector (argv)
safety guarantee and from the existing shebang-based `script` contract.

## Decision

### Selection contract and scope

The structured command `shell` field is a `Boolean | ShellName` union:

- an absent field or `false` selects direct argv execution;
- `true` selects the platform default shell; and
- a string selects a built-in or configured shell by its allow-listed name.

A named selector is valid on any structured command block: a singular block, a
block in a heterogeneous sequence, or any stage of a structured pipeline. It is
not valid on a legacy command string, a rule reference, or a `script` item.
Rule and script items remain execution and stream boundaries.

Named shell blocks retain all Netsuke-managed environment, working-directory,
standard-stream, capture, temporary-directory, sequencing, and pipeline
semantics from RFC 0001 sections 10.3 to 14. Each stage resolves its own
working directory and stream bindings, and a relative stream path resolves
against that stage's resolved `cwd` exactly as it does for a direct or
`shell: true` block. Shell process state never carries to a neighbouring
structured stage.

The stream-path base, the ephemeral-versus-named capture distinction, and the
relationship between the two temporary-directory spellings are consolidated in
[ADR-0043](adr-0043-consolidated-structured-command-execution-contract.md),
which roadmap task 12.1.1 requires this decision to be read alongside. That
consolidation does not change the selection contract, the registry, the
lowering, or the safety model recorded above; it fixes the semantics that every
shell mode shares.

### Built-in registry

The initial built-in set is the following finite enumeration. Netsuke appends
the rendered `invoke` source as the final process argument after the fixed
arguments shown in the table.

| Name         | Supported hosts       | Executable       | Resolution                                        | Fixed arguments                                        |
| ------------ | --------------------- | ---------------- | ------------------------------------------------- | ------------------------------------------------------ |
| `sh`         | Unix-like             | `/bin/sh`        | Fixed absolute path                               | `-c`                                                   |
| `bash`       | Unix-like and Windows | `bash`           | Trusted host `PATH`; `PATHEXT` applies on Windows | `--noprofile`, `--norc`, `-c`                          |
| `pwsh`       | Unix-like and Windows | `pwsh`           | Trusted host `PATH`; `PATHEXT` applies on Windows | `-NoLogo`, `-NoProfile`, `-NonInteractive`, `-Command` |
| `powershell` | Windows               | `powershell.exe` | Trusted host `PATH` and `PATHEXT`                 | `-NoLogo`, `-NoProfile`, `-NonInteractive`, `-Command` |

_Table 1: Initial built-in structured-command shells._

`true` maps to `sh` on Unix-like hosts and the `powershell` invocation on
Windows. This preserves RFC 0001 section 10.1 even when a similarly named
configured entry exists. Built-in names are reserved and cannot be overridden.

Shell resolution captures the host `PATH` and, on Windows, `PATHEXT` through the
[`mockable::Env` seam](adr-0008-environment-seam-taxonomy.md). It may reuse
the executable lookup machinery under `src/stdlib/which/`, but it disables
current-directory and workspace fallback. It also resolves before applying a
structured command's `env` overlay. These rules keep executable authority with
the Netsuke operator: manifest-controlled `PATH` values and repository-local
files cannot replace an allow-listed shell.

The shell resolver applies one fail-closed Windows `PATHEXT` contract. An unset
variable uses the fixed default sequence `.COM`, `.EXE`, `.BAT`, `.CMD`, `.VBS`,
`.VBE`, `.JS`, `.JSE`, `.WSF`, `.WSH`, `.MSC`. A present value must be
non-empty. It is split on `;`; every entry must be non-empty after trimming
ASCII spaces and tabs and must match the raw extension grammar
`\.?[A-Za-z0-9]+`. The resolver lowercases entries, adds a leading dot, and
deduplicates them while retaining first-seen order. Empty, whitespace-only,
malformed, or NUL-containing entries are rejected; they are never skipped or
replaced with the default. A bare executable name is probed with extensions in
`PATHEXT` order within each absolute `PATH` directory in `PATH` order,
selecting the first regular executable. An executable whose final component
already has an extension is probed without appending `PATHEXT`.

The resolver rejects empty or non-absolute `PATH` components and malformed
`PATHEXT` before invoking `which`; it never converts, skips, or falls back from
a rejected component. A typed trusted-environment-misconfiguration outcome names
`PATH` or `PATHEXT` and includes only a bounded component or entry index,
never the complete value. Unknown name, unsupported shell, unavailable shell,
and misconfigured shell remain distinct outcomes. Deterministic `MockEnv` and
probe tests cover ordered matching, duplicate extensions, the fixed unset
default, already extended names, invalid `PATHEXT`, and the existing `PATH`
cases on Unix-like and Windows paths, including a repository-local candidate
beneath a relative component.

### Configured shell registry

`CliConfig` owns additional shell definitions. They are configuration data, not
Netsukefile data, and they are unavailable as command-line flags. The
configuration schema is an append-merged array of tables:

```toml
[[shells]]
name = "dash"
executable = "/usr/bin/dash"
args = ["-c"]
```

Each `ShellDefinition` contains exactly `name`, `executable`, and `args`:

- `name` must match `[a-z][a-z0-9_-]{0,62}`;
- `name` must not equal a built-in name, and merged names must be unique;
- `executable` must be non-empty, valid UTF-8, and contain no NUL;
- `executable` must be either a bare executable name or an absolute path;
  relative paths containing a path separator are invalid;
- `args` must contain between one and sixteen fixed arguments;
- every fixed argument must contain no NUL, and their combined encoded size
  must not exceed 4 KiB; and
- Netsuke always appends the rendered shell source after `args`; configuration
  must therefore include the shell's source-evaluation switch.

Field-local rules run while each entry is deserialized. `PostMergeHook` checks
reserved-name collisions, duplicate configured names, and aggregate limits
after all configuration layers have composed. An invalid definition fails
configuration loading before a manifest is compiled.

The configuration file is the authority boundary. A configured executable may
be an absolute host path because the operator who controls `CliConfig` already
controls Netsuke's execution policy. A Netsukefile may only select the
validated name; it cannot provide or alter the executable or fixed arguments.

The later correction in the addendum narrows this authority to trusted system
and user operator configuration. Automatically discovered project
`.netsuke.toml` definitions remain untrusted, and selecting a file with
`--config` does not grant shell-definition authority.

The shell registry is feature-private. The composition root constructs it from
`CliConfig`, and structured-command validation and lowering consume it. It is
not a general interpreter registry and must not be reused by the MiniJinja
`shell()` or `grep()` helpers, legacy `RecipeShell` selection, shebang
handling, or arbitrary executable discovery.

### Lowering and execution intermediate representation

The Abstract Syntax Tree (AST) preserves the three user choices as `Direct`,
`PlatformDefault`, and `Named(ShellName)`. Resolution converts either shell
choice into a `ResolvedShell` containing a registry name, a resolved executable
path, and fixed arguments. The execution intermediate representation (IR)
contains no Boolean selector and no unresolved configuration lookup:

```rust,no_run
pub enum ProcessKind {
    Direct {
        program: String,
        args: Vec<String>,
    },
    Shell {
        source: String,
        shell: ResolvedShell,
    },
}
```

The manifest-facing shell name and configured-definition types belong outside
the execution IR. The IR receives only the resolved domain value, preserving
the existing AST-to-IR boundary exemplified by `DependencyOrder`. The Ninja
adapter and action runner consume that value without consulting `CliConfig` or
the process environment again.

### Diagnostics

Resolution uses a crate-internal typed error with at least these categories:

- **unknown name:** the selector is neither built in nor configured;
- **unsupported shell:** the built-in name is valid but does not support the
  current platform;
- **unavailable shell:** the definition supports the platform, but its
  executable is absent, not executable, or cannot be resolved safely; and
- **misconfigured shell:** a configured definition violates its field,
  collision, or aggregate rules, or a persisted action plan contains an invalid
  shell definition.

The resolver also reports trusted-environment misconfiguration for a malformed
host `PATH` or `PATHEXT` under the contract above. This is distinct from an
unknown, unsupported, unavailable, or misconfigured shell and is converted to a
user-facing diagnostic at the same boundary.

Configuration errors identify the configuration key and definition name.
Manifest diagnostics identify the action, target, or rule, command-list item,
and pipeline stage, then suggest the supported built-ins or the relevant
`CliConfig` entry. They use bounded path previews and do not print complete
`PATH` values. Domain classification remains internal and is converted to a
localized, user-facing diagnostic at one application boundary, following
[ADR-0005](adr-0005-use-a-typed-which-resolver-error.md). Unsupported and
ambiguous cases fail rather than guessing, following the safe-failure rule in
[ADR-0014](adr-0014-use-a-typed-ninja-text-escaping-seam.md).

### Safety and the `script` boundary

Any selected shell receives rendered `invoke` text as shell source. A Jinja
value can therefore alter quoting, operators, expansion, redirection, or
control flow. Named selection does not inherit direct mode's injection
guarantee. The allow-list constrains which interpreter and fixed arguments a
manifest may select; it does not make the source safe or restrict which
programmes that source may execute.

This distinction means the registry does not remediate the separate audit
finding that the MiniJinja `shell()` and `grep()` helpers permit arbitrary
command execution. That finding still requires a capability-disable control or
a command-level allow-list. Recording the interpreter registry as a complete
remediation would overstate its security effect.

`script` remains a separate recipe item. It retains recipe-level shebang and
interpreter handling and remains an execution and stream boundary under RFC
0001 sections 6.3 and 13.1. A named structured-command shell neither supplies a
shebang nor changes a script item's interpreter.

## Rationale

- **Compatibility by construction.** The Boolean variants preserve RFC 0001's
  direct and platform-default behaviour without making existing manifests pick
  a name.
- **Finite manifest authority.** A manifest selects a reviewed name rather
  than an executable path or interpreter argument list.
- **Trusted composition.** `CliConfig` owns host policy, while the AST and IR
  remain free of configuration-adapter types.
- **Resolver integrity.** Ignoring manifest `PATH`, current-directory lookup,
  and workspace fallback prevents repository content from replacing a trusted
  shell name.
- **Hexagonal boundary.** Configuration and environment adapters compose a
  resolved domain value before it enters the execution IR. The runner does not
  reach back into those adapters.
- **One diagnostic conversion.** Typed internal outcomes remain useful to
  tests and policy code without coupling behaviour to localized message text.
- **Explicit danger.** A named selector communicates dialect intent while
  retaining the visible shell-source trust boundary.

## Consequences

- RFC 0001's field schema, AST sketch, IR sketch, compatibility text, test
  strategy, and open questions must be amended before implementation.
- The structured-command implementation must introduce separate
  manifest-facing selection, registry, resolution, and resolved-IR types.
- `CliConfig` gains an append-merged structured field and post-merge validation;
  sample configuration and configuration documentation must describe it.
- Built-in shell support is platform-specific. A portable manifest must either
  use `true`, select a cross-platform installed shell such as `pwsh`, or
  arrange matching trusted configuration on every target host.
- Generated action plans must version the resolved-shell representation and
  reject unknown variants rather than silently choosing a default.
- Cross-platform tests must cover each built-in, configured definitions,
  duplicate and reserved names, unavailable executables, unsupported hosts, and
  the `false` and `true` compatibility cases.
- User and developer documentation must distinguish interpreter allow-listing
  from shell-source safety and from the unresolved MiniJinja command-helper
  capability finding.

## Alternatives considered

- **Allow a per-command executable and argument list.** Rejected because it
  moves trusted execution policy into the Netsukefile and lets every command
  define a new interpreter surface.
- **Accept only Boolean selection.** Rejected because it cannot express a
  required shell dialect and keeps the RFC 0001 section 23 question unresolved.
- **Replace `true` with a required name.** Rejected because it breaks the
  compatibility spelling and forces existing manifests to know the host default.
- **Let configured names override built-ins.** Rejected because `true` and a
  built-in selector would then vary with configuration layering.
- **Resolve through the command's effective `PATH`.** Rejected because a
  Netsukefile could redirect an allow-listed name to a repository-controlled
  executable.
- **Reuse the workspace fallback from `which`.** Rejected for the same reason;
  command discovery and trusted interpreter resolution have different authority
  boundaries.
- **Treat a shebang as a shell selector.** Rejected because shebang parsing,
  script files, and script stream boundaries belong to the distinct `script`
  item contract.

## Implementation references

- Legacy recipe shell value: [`src/recipe_shell.rs`](../../src/recipe_shell.rs)
- CLI configuration: [`src/cli/config/mod.rs`](../../src/cli/config/mod.rs)
- Executable lookup: [`src/stdlib/which/`](../../src/stdlib/which/)
- Structured command contract:
  [RFC 0001](../rfcs/rfc-0001-structured-command-blocks-and-argv-templates.md)

## Addendum

The following corrections amend the accepted decision above. The original
decision text is retained so that its acceptance history remains auditable; the
addenda define the currently adopted behaviour where they are more specific.

### 2026-09-02: Host eligibility and validation correction

Commit `1b0ba4b6` corrected configured-shell eligibility: configured entries
declare no platform and are eligible on each host where the merged trusted
configuration is active; executable resolution determines whether an entry is
available. A missing configured executable is therefore unavailable, rather
than an unsupported built-in. The same correction removed aggregate-limit
wording from the post-merge validation summary and narrowed the corresponding
misconfigured-shell diagnostic to field and collision rules.

### 2026-09-02: Trusted resolution and registry-model correction

Commit `73c0c0bf` separated the finite `BuiltInShell` enumeration from the
validated `ShellName` registry-name type, and made resolution try built-ins
before trusted configured entries. It recorded the trusted-operator invariant
that fixed arguments must form a complete prefix whose final appended source
argument invokes the executable's source evaluator. It restricted shell
definition authority to trusted system and user operator configuration;
automatically discovered project `.netsuke.toml` definitions are excluded, and
`--config` alone does not establish trust.

The commit also established the fail-closed `PATH` and `PATHEXT` resolver
contract above: reject malformed ambient inputs before `which`, report a typed
trusted-environment misconfiguration with bounded variable and entry/component
indices, and retain distinct unknown, unsupported, unavailable, and
misconfigured outcomes. Finally, it revised lowering to resolve built-in or
configured names into the execution IR and added the corresponding diagnostic
outcome without changing the direct, platform-default, or named selection
intent.

### 2026-09-24: Reserve YAML Boolean spellings as shell names

`ShellName` rejects the eight lower-case YAML 1.1 Boolean spellings, `true`,
`false`, `yes`, `no`, `y`, `n`, `on`, and `off`, in addition to matching
`[a-z][a-z0-9_-]{0,62}`. The rule belongs to the name type itself, so it
applies equally to a Netsukefile `shell` selector and to a configured
`ShellDefinition` name. Upper-case and mixed-case spellings already fail the
name grammar.

The manifest front-end parses YAML with YAML 1.1 Boolean inference before any
typed deserializer runs, so an unquoted `shell: yes` or `shell: on` is the
Boolean `true` and selects the platform default. Without this reservation, a
quoted `shell: "on"` would be a registry name, and an operator could define a
shell called `on`. The same word would then select the platform default when
unquoted and the configured shell when quoted. Reserving the spellings closes
that misroute at one boundary instead of relying on configuration validation
alone, and a quoted Boolean spelling now fails when the manifest or
configuration loads rather than later as an unknown name.

A reserved word is a name-validation failure with its own typed error class. It
is reported with the other malformed-name failures, before registry resolution,
and it is distinct from the unknown, unsupported, unavailable, misconfigured,
and trusted-environment-misconfiguration outcomes. Diagnostics should direct
the author to the unquoted Boolean. Whether the manifest front-end should stop
inferring YAML 1.1 Booleans remains a separate, manifest-wide decision for the
contract consolidation in roadmap task 12.1.1. None of the built-in names is
reserved by this rule. The ExecPlan for roadmap task 11.2.1 implements it.

## Addendum — 2026-11-06: Recipe-shell module rename and locator extraction

The legacy recipe-shell value that this record references as
`src/recipe_shell.rs` now lives in `src/recipe_shell/mod.rs`. The type and the
contract above are unchanged; only the file layout moved when the module gained
the interpreter-binding vocabulary. The implementation reference retains the
path that existed when this decision was recorded.

The Windows PowerShell locator is no longer a child of that module. It is the
adapter `src/power_shell_location/mod.rs`, shared by the runner and the Ninja
generator, so the `RecipeShell` contract stays independent of the filesystem
and of the runner. The binding contract itself, including
`InterpreterExecutable` and `NinjaGenError::InterpreterBindingRequired`,
remains in `src/recipe_shell/mod.rs`.

## Addendum — 2026-11-30: Skip inadmissible `PATH` components and bind Windows PowerShell to its trusted location

The maintainer settled two questions that the planning of roadmap task 11.2.3
raised against the decision above. Both narrow what a shell may resolve to; the
selection contract, the registry, the fixed arguments, and the `true` mapping
are unchanged.

### Inadmissible `PATH` components are skipped, never searched

The resolution contract above rejects the whole search when any trusted `PATH`
component is empty or not absolute. Such components are ordinary on real hosts:
the .NET SDK installs a literal `~/.dotnet/tools` entry on macOS, and a stray
`;` produces an empty entry on Windows. Under that rule one such entry made
every searched shell unavailable, including every configured bare name.

The resolver now skips an inadmissible component instead. A component is
inadmissible when it is empty, not absolute for the host family, not valid
Unicode, contains NUL, contains `"` on Windows, or names a Windows device or
verbatim namespace (`\\.\` or `\\?\`). A skipped component is never converted
against the current directory, never passed to the executable probe, and never
replaced by another directory. The remaining components keep their order. The
resolver records the index and kind of each skipped component, and reports them
when no executable is found, so the omission stays visible. A `PATH` with no
admissible component makes a searched shell unavailable.

This keeps the authority boundary: an executable is still found only inside a
directory that the operator's `PATH` lists as an absolute path. It gives up
only the fail-closed signal for a malformed entry. The trusted-environment
misconfiguration outcome no longer applies to `PATH`.

`PATHEXT` stays strict. An empty value, a value that is not valid Unicode or
contains NUL, and an empty or malformed entry are still rejected, with the
variable and a bounded entry index, before any executable is probed.

### Windows PowerShell is located through the Known Folder API

Table 1 above resolves the `powershell` built-in, and therefore `true` on
Windows, by searching `PATH` for `powershell.exe`.
[ADR-0071](adr-0071-bind-windows-recipe-interpreters-to-trusted-absolute-paths.md),
accepted later for legacy recipes, rejected exactly that route because the
first match may be a workspace-controlled decoy. Tools such as `npm run` and
Python virtual environments put absolute directories inside the repository at
the front of `PATH`, so the two decisions could select different files in one
build.

The `powershell` built-in now uses the trusted locator in
`src/power_shell_location/mod.rs`, which constructs
`<System>\WindowsPowerShell\v1.0\powershell.exe` from the Known Folder API and
accepts only a regular file that is not a reparse point. Resolving it reads
neither `PATH` nor `PATHEXT`. An unavailable, non-UTF-8, or relative system
directory, a missing file, or a file that is not a regular non-reparse file is
an unavailable outcome. `bash` and `pwsh` keep the `PATH` route of Table 1.

The amended row of Table 1 is:

| Name         | Supported hosts | Executable       | Resolution                                        | Fixed arguments                                        |
| ------------ | --------------- | ---------------- | ------------------------------------------------- | ------------------------------------------------------ |
| `powershell` | Windows         | `powershell.exe` | Trusted system location from the Known Folder API | `-NoLogo`, `-NoProfile`, `-NonInteractive`, `-Command` |

_Table 2: The `powershell` row of Table 1 as amended on 2026-11-30._

The ExecPlan for roadmap task 11.2.3 implements both changes.

## Addendum — 2026-12-03: Resolution detail settled by roadmap task 11.2.3

Roadmap task 11.2.3 implemented the resolver this record specifies. The
maintainer decisions of 2026-11-30 are above; this addendum records the
remaining detail the implementation had to settle, so a future change can see
which choices were deliberate. None of it changes the selection contract, the
registry, or the fixed arguments.

### Splitting and admitting `PATH`

The trusted `PATH` value is split on the host family's separator byte using the
operating system string's encoded bytes, and each component is decoded as UTF-8
separately. A component that is not valid UTF-8 is skipped with its index, so
one misencoded entry cannot hide the rest of the search and the report names
the exact position. The production `std::env::split_paths` helper is not used:
it applies only the build host's rules and silently removes quotes on Windows.

A component is skipped when it is not valid Unicode, contains NUL, is empty,
contains a double quote on Windows, names the `\\.\` or `\\?` device or
verbatim namespace in any slash spelling on Windows, or is not absolute for the
host family. The order of those tests is the order in which the reason is
reported. An unset `PATH` is a distinct unavailable outcome: it has no
component to classify and no default search path is assumed. A present but
empty value is one empty component.

### `PATHEXT` grammar

An unset value is the fixed eleven-entry default. A present value must be valid
Unicode, NUL-free, and non-empty. Entries are split on `;`; each is trimmed of
ASCII space and tab only, must be non-empty, must match `\.?[A-Za-z0-9]+` after
that trim, and is then lower-cased and given one leading dot. Normalized
duplicates are removed in first-occurrence order. Any violation is a typed
trusted-environment fault naming the variable and a zero-based entry index;
nothing is skipped and the default never substitutes for a malformed value.

On Windows the value is validated for every bare name before any inspection,
including a name that already carries an extension, because the contract is
stated without that exception.

### Already extended names and unsafe Windows names

A Windows bare name is already extended when its last `.` is neither its first
nor its last character; that rule is textual and independent of the build host,
so `python3.12` receives no suffix while `.dash` and a trailing-dot name do.
The last of those is refused by the unsafe-name rule below.

A final component that cannot be resolved safely is an unavailable outcome,
reported after the environment checks a search needs and before any inspection.
On Windows a name is unsafe when it contains a control character or any of
`<>:"|?*`, ends in a dot or a space, or has a reserved stem: the text before
its first `.`, with trailing spaces removed, equal to `CON`, `PRN`, `AUX`,
`NUL`, `CONIN$`, `CONOUT$`, or `COM` or `LPT` followed by `0`–`9`, `¹`, `²`, or
`³`, ignoring ASCII case. The rule applies to a bare name and to the final
component of an absolute executable, whose prefix must also satisfy the
namespace rule above; it does not reject an entry at configuration time, so one
unsafe definition disables only itself and never the platform default.

### Inspection

Inspection follows symbolic links and accepts a reparse point the operating
system reports as a regular file, and returns the path it inspected rather than
its canonical form. `/bin/sh` is commonly a link, and several shells change
behaviour with the name they are invoked by. A candidate is an executable when
it is a regular file with an execute bit on Unix-like hosts; a missing or
non-directory candidate continues the search; an unusable candidate continues
it too, with the first such entry remembered and reported if nothing is found.
Any other inspection error stops the search with the error retained.

The Windows PowerShell built-in is bound to its trusted system location and
reads neither `PATH` nor `PATHEXT`; every failure of that locator is an
unavailable outcome that names the expected path where one exists.

### Residual risks

- The resolver authenticates a lexical location, not the file's contents. The
  file may be replaced between resolution and launch; this task launches
  nothing, and launch-time obligations are recorded for roadmap task 11.3.1.
- File creation, execute-bit readability, and reparse-point interpretation are
  properties of the host at inspection time. Concurrent change is outside the
  guarantee.
- A `PATH` directory reached over a network may be slow and no deadline bounds
  one blocking metadata call; the resolver inspects at most one candidate per
  directory on Unix-like hosts and one per directory and extension on Windows.
- An unreachable Windows share is reported by the standard library as absent,
  so a later directory can win silently; a drive that is not ready, and a name
  the file system rejects, stop the search instead.
- `bash` on Windows can resolve to the Windows Subsystem for Linux launcher in
  `System32`; the fixed order is deliberate and roadmap task 11.3.1 must print
  the resolved executable when a launch fails.
- A 32-bit process reads a redirected system directory, so the locator binds
  the path that process sees, as ADR-0071 records.

The `powershell` row of Table 1 as amended on 2026-11-30 stands unchanged.
