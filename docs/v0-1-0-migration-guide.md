# Migrating to v0.1.0

Netsuke v0.1.0 is the first full release. This guide lists what to change when
moving to it from any of the v0.1.0 betas. Most projects have a short list:
check the declared schema version, run a build, and fix whatever Netsuke
reports.

## Who should read this

This guide covers upgrades from any v0.1.0 beta to v0.1.0. New installations
can start with the [quickstart](quickstart.md).

The guide serves five kinds of reader, and each has a table under
[Impact at a glance](#impact-at-a-glance):

- **Manifest authors and command-line users**, who write a `Netsukefile` and
  run `netsuke`.
- **Operators and automation authors**, who own configuration files, the
  environment, an installed package, or a script that parses Netsuke's output.
- **People who build Netsuke from a checkout.**
- **Callers of the unstable Rust API.**
- **Repositories that call Netsuke's release workflows.**

Anyone who installs a package or uses `cargo binstall` can skip the toolchain
and linker sections.

## Start here

1. Work through the [migration checklist](#migration-checklist) for the
   applicable reader category. Each item links to the section that explains it.
2. If a build fails, look the message up under
   [Common errors and fixes](#common-errors-and-fixes).
3. Skip changes that are already complete.

### Changes by the source beta

Each release includes the changes of those before it, so read from the source
beta's entry to the end of the list.

- **From beta1 or beta2**, everything in this guide applies. Beta3 introduced
  manifest-relative `glob()` expansion with the shell-inert filename rule,
  UTF-8 path boundaries, PowerShell as the default Windows recipe shell,
  brace-only `{{ ins }}` and `{{ outs }}` path markers, target and action
  `description` values with `netsuke help targets`, and, for Rust callers, the
  injectable child environment, the named Ninja request types, and cached
  configuration discovery. The beta2 MSI must be
  [uninstalled by hand](#install-windows-msis-under-the-native-program-files-directory).
- **From beta3**, add the beta4 changes: manifest evaluation budgets, optional
  `env()` allow and block lists, bounded file-reading filters, executable
  discovery that searches only `PATH`, `$in` and `$out` as shell variables in
  `script:` recipes, the project fetch-policy boundary, redirect revalidation,
  and the `mold` linker for Linux checkout builds. The beta3 MSI must also be
  uninstalled by hand.
- **From beta4**, only the changes made after it apply. They are:
  - the [manifest schema version](#declare-the-manifest-schema-version) must
    be exactly `1.0.0`;
  - the stricter recipe scanning rules for
    [backslashes](#remove-a-backslash-before-a-path-marker),
    [`)#`](#separate-a-substitution-closer-and-a-following-),
    [`case`](#keep-a-case-pattern-list-inside-its-command-substitution),
    heredoc [delimiters](#update-heredoc-delimiters-netsuke-cannot-model) and
    [boundaries](#update-heredoc-boundaries-netsuke-cannot-place),
    [backticks](#backtick-substitutions-restore-their-owning-region),
    [ANSI-C strings](#remove-markers-from-bash-ansi-c-strings), and
    [shared PowerShell lists](#close-every-shared-powershell-command-list-entry);
  - [commas in `glob()` matches](#reject-commas-in-glob-matched-paths),
    [workspace confinement](#file-reading-filters-are-bounded-and-confined-to-the-workspace)
    of the file-reading filters,
    [`extends` chain length](#bound-extends-chains), and
    [dependency cycles](#remove-order-only-dependency-cycles);
  - [configuration precedence](#review-automatic-configuration-precedence),
    [project blocklists](#write-project-blocklists-as-arrays), and
    [environment value spellings](#environment-and-configuration-value-spellings);
  - the
    [Windows MSI location](#install-windows-msis-under-the-native-program-files-directory),
    [Ninja failure diagnostics](#read-the-new-ninja-failure-diagnostics), and
    [human-mode failure causes](#human-mode-failure-causes);
  - the opt-in additions: `console`, `dependency_order: serial`,
    `command_isolation`, `[[shells]]`, and
    `netsuke --json help targets --edges`.
  - dependency-only aggregates may omit a shell no-op recipe, and the `which`
    resolver metrics include the `cwd_mode` label.

No `v0.1.0-beta5` was published. Where an earlier draft of this guide said
"beta5" or "the next pre-release", that change shipped in v0.1.0.

## Terms used in this guide

- **Path marker:** `{{ ins }}` or `{{ outs }}` in a recipe, which Netsuke
  replaces with the input or output paths.
- **Legacy recipe:** a `command:` or `script:` written as shell text. Every
  recipe in v0.1.0 is one; structured commands are planned for v0.2.0.
- **Lowering:** the step that turns a loaded manifest into Ninja build
  statements. An error "at lowering" appears after the manifest has parsed and
  before Ninja starts.
- **Fails closed:** Netsuke rejects the manifest instead of building it from a
  guess.
- **Operator:** whoever controls the system and user configuration files, the
  environment, and the command line, as opposed to the checked-out project.

## Impact at a glance

Each table is sorted with required changes first. "Review" means the change
matters only if a manifest or configuration uses the feature named.

### Manifest authors and command-line users

| Priority                          | Area                       | What to do                                                                                                                                                    | Section                                                                                                                           |
| --------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| Required                          | Manifest schema version    | Declare `netsuke_version: "1.0.0"`; any other version is refused.                                                                                             | [Declare the manifest schema version](#declare-the-manifest-schema-version)                                                       |
| Required                          | `script:` recipes          | Replace `$in` and `$out` path substitution with `{{ ins }}` and `{{ outs }}`.                                                                                 | [Replace script `$in` and `$out` path substitution](#replace-script-in-and-out-path-substitution)                                 |
| Required                          | Windows recipes            | Port POSIX recipe syntax to PowerShell, or set `NETSUKE_WINDOWS_SHELL=bash`.                                                                                  | [Windows legacy recipe interpreter](#windows-legacy-recipe-interpreter)                                                           |
| Required                          | Shared PowerShell lists    | Close each entry's regions and keep markers at unquoted sites.                                                                                                | [Close every shared PowerShell command-list entry](#close-every-shared-powershell-command-list-entry)                             |
| Required                          | Dependency cycles          | Remove cycles through `sources`, `deps`, or `order_only_deps`, even in targets Ninja is not asked to build.                                                   | [Remove order-only dependency cycles](#remove-order-only-dependency-cycles)                                                       |
| Required                          | Backslash before a marker  | Write `\\{{ outs }}`, or put the marker in single quotes.                                                                                                     | [Remove a backslash before a path marker](#remove-a-backslash-before-a-path-marker)                                               |
| Required                          | Shell ANSI-C recipes       | Move `{{ ins }}` and `{{ outs }}` outside `$'…'` for POSIX and Bash.                                                                                          | [Remove markers from Bash ANSI-C strings](#remove-markers-from-bash-ansi-c-strings)                                               |
| Required                          | Backtick substitutions     | Move markers out of the newly rejected nesting.                                                                                                               | [Backtick substitutions restore their owning region](#backtick-substitutions-restore-their-owning-region)                         |
| Required                          | `)` followed by `#`        | Put a space before a comment's `#`, or quote a literal `#`.                                                                                                   | [Separate a substitution closer and a following `#`](#separate-a-substitution-closer-and-a-following-)                            |
| Required                          | `case` in a substitution   | Start the `case` at the beginning of the substitution or of a brace group.                                                                                    | [Keep a `case` pattern list inside its command substitution](#keep-a-case-pattern-list-inside-its-command-substitution)           |
| Required                          | Heredoc delimiters         | Quote the literal part of a delimiter Netsuke cannot model, for example `<<'$DELIM'`.                                                                         | [Update heredoc delimiters Netsuke cannot model](#update-heredoc-delimiters-netsuke-cannot-model)                                 |
| Required                          | Heredoc boundaries         | Move a heredoc declaration so its body starts on its own line.                                                                                                | [Update heredoc boundaries Netsuke cannot place](#update-heredoc-boundaries-netsuke-cannot-place)                                 |
| Required                          | `glob()` matches           | Rename matched files whose names hold whitespace, commas, or shell punctuation.                                                                               | [Check filenames used by manifest `glob()`](#check-filenames-used-by-manifest-glob)                                               |
| Required                          | File-reading filters       | Move reads that leave the workspace into it, or name a path beneath it.                                                                                       | [File-reading filters are bounded and confined to the workspace](#file-reading-filters-are-bounded-and-confined-to-the-workspace) |
| Required                          | `extends` chains           | Flatten any configuration chain longer than 64 files.                                                                                                         | [Bound `extends` chains](#bound-extends-chains)                                                                                   |
| Required                          | Executable discovery       | Expect `which` and `command_available` to search only `PATH`; opt in to the workspace search where it is trusted.                                             | [Opt into recursive workspace executable discovery](#opt-into-recursive-workspace-executable-discovery)                           |
| Required                          | Non-UTF-8 paths            | Use UTF-8 manifest and working-directory paths.                                                                                                               | [Use UTF-8 manifest and working-directory paths](#use-utf-8-manifest-and-working-directory-paths)                                 |
| Required for plans still executed | Stored `generate` output   | Regenerate it; an old plan keeps the old edge shapes.                                                                                                         | [Expect phony and always work to run](#expect-phony-and-always-work-to-run)                                                       |
| Review                            | Phony and `always` targets | Move any declared path out of `.netsuke/phony`; no other manifest edit is needed.                                                                             | [Expect phony and always work to run](#expect-phony-and-always-work-to-run)                                                       |
| Review                            | Large `foreach` expansions | Raise `manifest_expanded_bytes` if retained clones exceed 256 MiB.                                                                                            | [Bound manifest evaluation](#bound-manifest-evaluation)                                                                           |
| Review                            | Long path lists            | Raise `manifest_rendered_manifest_bytes` if expanded `{{ ins }}` or `{{ outs }}` lists exceed 16 MiB.                                                         | [Bound delayed path-placeholder expansion](#bound-delayed-path-placeholder-expansion)                                             |
| Review                            | `flatten`                  | Reduce nesting or split the work if a load exceeds the fixed ceilings.                                                                                        | [Bound `flatten` traversal](#bound-flatten-traversal)                                                                             |
| Review                            | `uniq` and `group_by`      | Group by a smaller value if a call exceeds the key allowance.                                                                                                 | [Bound `uniq` and `group_by` key hashing](#bound-uniq-and-group_by-key-hashing)                                                   |
| Review                            | `compact`                  | Expect a resource-limit error above 100,000 members per call or 1,000,000 per manifest.                                                                       | [Bound `compact` collection](#bound-compact-collection)                                                                           |
| Review                            | `shell_join`               | Split a join whose encoded command line exceeds 1 MiB.                                                                                                        | [Bound `shell_join` output](#bound-shell_join-output)                                                                             |
| Review                            | `fetch()` redirects        | Allow every redirect destination in the network policy.                                                                                                       | [Revalidate every redirected fetch](#revalidate-every-redirected-fetch)                                                           |
| Review                            | Graph projection limits    | Split graphs whose independent output and dependency lists exceed 100,000 edges, 200,000 references, or 32 MiB, or whose DOT or HTML artefact exceeds 16 MiB. | [Graph view projection limits](#graph-view-projection-limits)                                                                     |
| Optional                          | Console output             | Add `console: true` only where immediate output is useful; it defaults to false.                                                                              | [Opting into console output](#opting-into-console-output)                                                                         |
| Optional                          | Serial dependencies        | Add `dependency_order: serial` to run direct `deps` in declaration order.                                                                                     | [Opting into serial dependency ordering](#opting-into-serial-dependency-ordering)                                                 |
| Optional                          | Command lists              | Add `command_isolation: isolated` to start each entry from a clean state.                                                                                     | [Opting into ordered command lists](#opting-into-ordered-command-lists)                                                           |
| Optional                          | Target discovery           | Add `description` values and run `netsuke help targets`.                                                                                                      | [Discover targets and actions](#discover-targets-and-actions)                                                                     |
| Optional                          | Graph export               | Run `netsuke --json help targets --edges` for a versioned graph.                                                                                              | [Graph export reference](users-guide.md#export-dependency-edges-and-raw-recipes)                                                  |
| Optional                          | Dependency-only aggregates | Remove `command: ":"` when an action or target only groups dependencies.                                                                                      | [Expect phony and always work to run](#expect-phony-and-always-work-to-run)                                                       |

_Table 1: changes for manifest authors and command-line users._

### Operators and automation authors

| Priority | Area                          | What to do                                                                             | Section                                                                                                                         |
| -------- | ----------------------------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Required | Windows MSI installations     | Remove the old `PATH` entry; uninstall beta2 and beta3 by hand.                        | [Install Windows MSIs under the native program files directory](#install-windows-msis-under-the-native-program-files-directory) |
| Required | Configuration precedence      | Copy any restriction that lives only in a system file into the user file.              | [Review automatic configuration precedence](#review-automatic-configuration-precedence)                                         |
| Required | Project blocklists            | Write project `env_block_var` and `fetch_block_host` as arrays.                        | [Write project blocklists as arrays](#write-project-blocklists-as-arrays)                                                       |
| Required | Project fetch policy          | Grant fetch access from operator configuration; a project file can no longer widen it. | [Review the project fetch-policy boundary](#review-the-project-fetch-policy-boundary)                                           |
| Review   | Environment list variables    | Replace indexed `NETSUKE_<KEY>__0` variables with a scalar or a JSON array.            | [Environment and configuration value spellings](#environment-and-configuration-value-spellings)                                 |
| Review   | `NO_COLOR`                    | Give `NO_COLOR` a non-empty value; an empty one no longer suppresses colour.           | [Colour, emoji and progress are resolved once](#colour-emoji-and-progress-are-resolved-once)                                    |
| Review   | Scripts matching Ninja errors | Match the two diagnostic codes instead of the old summary text.                        | [Read the new Ninja failure diagnostics](#read-the-new-ninja-failure-diagnostics)                                               |
| Review   | Windows Bash route            | Put `bash.exe` on `PATH` before `netsuke generate`; it now fails without one.          | [Windows legacy recipe interpreter](#windows-legacy-recipe-interpreter)                                                         |
| Optional | Scripts parsing stdout        | Tolerate the forwarding-failure warning on stdout.                                     | [Tolerate the forwarding-failure warning on stdout](#tolerate-the-forwarding-failure-warning-on-stdout)                         |
| Optional | Scripts parsing stderr        | Tolerate the additional cause lines in human output.                                   | [Human-mode failure causes](#human-mode-failure-causes)                                                                         |
| Optional | Manifest environment access   | Add `env()` allow and block lists; without them every variable stays readable.         | [Control manifest environment access](#control-manifest-environment-access)                                                     |
| Optional | Configured shell definitions  | Declare `[[shells]]` only in system or user configuration.                             | [Configure shell definitions](#configure-shell-definitions)                                                                     |
| Optional | Shell completions             | Use the Bash, Zsh, and Fish scripts the Linux and macOS packages install.              | [Enable shell completions](users-guide.md#enable-shell-completions)                                                             |
| Optional | PowerShell help               | Import the module the MSI installs.                                                    | [Load help and completions after upgrading](#load-help-and-completions-after-upgrading)                                         |
| Review   | `which` metric queries        | Include the `cwd_mode` label in fixed-label queries for both resolver counters.        | [Review `which` resolver metrics](#review-which-resolver-metrics)                                                               |

_Table 2: changes for operators and automation authors._

### Building from a checkout

| Priority | Area                   | What to do                                                        | Section                                                                                   |
| -------- | ---------------------- | ----------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| Required | Checkout source builds | Use the pinned Rust toolchain before building from a checkout.    | [Select the pinned Rust toolchain](#select-the-pinned-rust-toolchain)                     |
| Required | Linux checkout builds  | Install the pinned `mold` linker before building from a checkout. | [Install the linker the build standard uses](#install-the-linker-the-build-standard-uses) |

_Table 3: changes for source builds._

### Rust API callers

The Rust API is unstable; see
[Netsuke is a build tool, not a library](#netsuke-is-a-build-tool-not-a-library).
Every row here is required only for code that calls the API named.

| Priority         | Area                     | What to do                                                                                            | Section                                                                                                 |
| ---------------- | ------------------------ | ----------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Required if used | `Target` literals        | Add `console` to every literal, and `description` when coming from beta2.                             | [Rust callers may need migration changes](#rust-callers-may-need-migration-changes)                     |
| Required if used | `BuildEdge` literals     | Add `output_visibility` and `progress_label` to every literal.                                        | [Rust callers may need migration changes](#rust-callers-may-need-migration-changes)                     |
| Required if used | `Recipe::Command`        | Add `isolation: CommandIsolation::Shared` to literals and exhaustive patterns.                        | [Rust callers may need migration changes](#rust-callers-may-need-migration-changes)                     |
| Required if used | `NinjaGenError` matches  | Add arms for the ten new variants, or a wildcard arm.                                                 | [Rust callers may need migration changes](#rust-callers-may-need-migration-changes)                     |
| Required if used | `IrGenError` matches     | Add arms for `AmbiguousSubstitutionBoundary` and `RecipeExpansionBudgetExceeded`, or a wildcard arm.  | [Rust callers may need migration changes](#rust-callers-may-need-migration-changes)                     |
| Required if used | `InvalidCommand` matches | Bind `reason` instead of the removed `snippet` field.                                                 | [`InvalidCommand` carries a fixed rejection reason](#invalidcommand-carries-a-fixed-rejection-reason)   |
| Required if used | `RunnerError` matches    | Add arms for `NinjaSpawnFailed`, `NinjaFailed`, and `HelpTargetsEdgesRequireJson`, or a wildcard arm. | [Read the new Ninja failure diagnostics](#read-the-new-ninja-failure-diagnostics)                       |
| Required if used | Request types            | Pass `options: &options` in place of `cli: &cli`, and `&Utf8Path` paths.                              | [Rust callers may need migration changes](#rust-callers-may-need-migration-changes)                     |
| Required if used | Build graph              | Read outputs through the graph accessors; `BuildGraph::targets` is no longer public.                  | [Resolve build-graph outputs through the accessors](#resolve-build-graph-outputs-through-the-accessors) |
| Required if used | Action keyed `phony`     | Rename an executable action keyed `phony` and every edge that names it.                               | [Rename an executable action keyed `phony`](#rename-an-executable-action-keyed-phony)                   |
| Required if used | Cached configuration API | Use the cached discovery flow with a `ConfigEnvProvider`.                                             | [Rust API: cached configuration discovery](#rust-api-cached-configuration-discovery)                    |
| Required if used | Output API               | Pass a `DisplayPlan` to the runner in place of `OutputPrefs`.                                         | [Rust API: resolve a display plan](#rust-api-resolve-a-display-plan)                                    |
| Required if used | Policy enums             | Parse with `str::parse`; the enums no longer implement `clap::ValueEnum`.                             | [Policy enum parsing](#policy-enum-parsing)                                                             |
| Required if used | Recipe interpreter       | Supply an interpreter binding when rendering Bash recipes, or PowerShell recipes off Windows.         | [Bind the interpreter through the Rust API](#bind-the-interpreter-through-the-rust-api)                 |
| Review           | `Action.pool`            | Move console scheduling onto the edge; keep custom pools off it.                                      | [Rust callers may need migration changes](#rust-callers-may-need-migration-changes)                     |
| Optional         | Child environment        | Use `CommandEnv` for additive variable overrides and an injected `PATH`.                              | [Rust API: pass an explicit child environment](#rust-api-pass-an-explicit-child-environment)            |
| Optional         | Timing output            | Use `VerboseTimingReporter::with_writer` to capture timing summaries.                                 | [Developers' guide](developers-guide.md#verbose-timing-sink)                                            |

_Table 4: changes for callers of the unstable Rust API._

### Repositories that call Netsuke's release workflows

| Priority | Area                                | What to do                                                                | Section                                                                                                 |
| -------- | ----------------------------------- | ------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Required | Reusable release callers            | Pass `publish: true` to publish from a reusable call.                     | [Reusable release calls must request publication](#reusable-release-calls-must-request-publication)     |
| Required | Direct action and packaging callers | Pass a full lowercase 40-character `commit`.                              | [Release uploads only the assets this run declared](#release-uploads-only-the-assets-this-run-declared) |
| Optional | Release packaging                   | No new input is needed; the candidate is validated offline before upload. | [Release packaging validates its candidate offline](#release-packaging-validates-its-candidate-offline) |

_Table 5: changes for callers of Netsuke's release workflows._

[console]: users-guide.md#stream-long-running-output-with-the-console-pool

## Select the pinned Rust toolchain

Source builds from a checkout require the dated nightly pinned in
`rust-toolchain.toml`. Inside the checkout, `rustup` selects that toolchain
automatically, so no command-line argument is required. Registry installs run
outside the checkout and must select the same nightly explicitly:

<!-- tested-example: migration-crates-io-install -->
```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

### Published beta1 installation

The v0.1.0-beta1 release has no uploaded prebuilt artefacts.
`cargo binstall netsuke-build` therefore cannot fetch a prebuilt beta1 binary,
and no beta1 Debian (`.deb`), RPM (`.rpm`), macOS (`.pkg`), or Windows (`.msi`)
package exists. The users' guide tagged with that release described planned
packaging, not published artefacts.

For beta1, compiling `netsuke-build` from crates.io is the only available
installation path:

<!-- tested-example: migration-beta1-install-posix -->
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

## Install the linker the build standard uses

Builds that run inside a checkout now take a committed build standard, because
`.cargo/config.toml` is auto-discovered rather than opt-in. There is nothing to
enable for the compiler part: the parallel `rustc` front end applies on every
platform, and the pinned nightly above supplies the compiler it needs.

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
linker is named explicitly, so gcc reports that it cannot find `mold` and
stops. macOS and Windows name no linker and need no extra prerequisite; so does
any platform once `.cargo/config.toml` is removed.

Three build shapes are deliberately excluded and keep the platform linker: a
release or packaging build, whose output ships; a coverage build, whose output
is a measurement; and a Kani run. Each assigns `RUSTFLAGS`, which displaces the
`rustflags` tables in the configuration file, and sets
`NETSUKE_PLATFORM_LINKER=1`, which makes the `.cargo/mold-linker` wrapper drop
mold. Exporting `RUSTFLAGS` alone does not opt out: the `linker` key still
selects mold, so `mold` must be installed.

The opt-in `install-dev-fast` and `dev-fast-check` targets are gone. The
acceleration is the default now, so there is nothing to opt into:
`install-build-tools` installs the pinned linker, and `check-build-tools`
verifies it is present and is the pinned version. Every gate target depends on
that check, so a missing prerequisite is reported as such rather than surfacing
later as a linker error.

The [users' guide](users-guide.md#install-netsuke) covers the same ground in
more detail, and the
[developers' guide](developers-guide.md#the-build-standard) records the
standard's rationale and its exclusions.

## Install Windows MSIs under the native program files directory

The x64 and Arm64 MSIs now install the payload under `C:\Program Files\netsuke`
instead of `C:\Program Files (x86)\netsuke`. What to do depends on the MSI
already installed:

- **beta4:** install the v0.1.0 MSI over it, then remove the old
  `C:\Program Files (x86)\netsuke` entry from `PATH` by hand.
- **beta2 or beta3:** uninstall that version from Installed apps first, then
  install v0.1.0.

Installing v0.1.0 over a v0.1.0-beta4 installation moves the payload. Windows
Installer removes the installed MSI payload, but the old directory disappears
only when nothing else remains in it; leave any unrelated files alone. The MSI
does not edit `PATH`, so a beta4 entry still names
`C:\Program Files (x86)\netsuke` after the upgrade and must be removed by hand.
Follow [Complete Windows setup](users-guide.md#complete-windows-setup) to add
the directory v0.1.0 uses instead.

The beta2 and beta3 MSIs were built from generated authoring with a different
upgrade identity, so v0.1.0 does not replace them. A beta4 installation does
not need to be uninstalled first: installing v0.1.0 replaces it in place.

The move itself corrects an authoring defect. The earlier MSIs named
`ProgramFilesFolder`, which WiX resolves to the 32-bit directory even for a
64-bit package. The root now names `ProgramFiles6432Folder`, which follows the
package architecture, so both shipping MSIs install natively.

### Load help and completions after upgrading

Remove the beta4 profile script that tried to download and reconstruct the
PowerShell module from loose release files. The MSI now includes the module and
its localized help. In PowerShell 7, point the wrapper at the executable and
import the installed manifest to register completion.

<!-- tested-example: migration-windows-help-install -->
```powershell
$programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
$env:ORTHOHELP_BIN_DIR = Join-Path $programFiles 'netsuke'
Import-Module (Join-Path $env:ORTHOHELP_BIN_DIR 'Netsuke\Netsuke.psd1') -Force
```

For Elvish or a `cargo binstall` installation, extract the matching target
archive and
[load the script for the relevant shell](users-guide.md#enable-shell-completions).

## Exercise a v0.1.0 release candidate in downstream CI

Run a downstream Netsukefile quality gate against a proposed candidate to find
migration problems before the release. Pin the installer action reference and
its `revision` input to the same candidate commit, and state the package
version that the candidate must report:

<!-- tested-example: migration-release-candidate-steps -->
```yaml
- name: Install Netsuke release candidate
  id: netsuke
  uses: leynos/netsuke/.github/actions/install-release-candidate@<candidate-sha>
  with:
    revision: <candidate-sha>
    expected-version: 0.1.0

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

## Remove order-only dependency cycles

Cycle validation now includes `order_only_deps` as well as `sources` and
`deps`. An order-only dependency does not trigger a rebuild when it changes,
but the dependent still must wait for it. Netsuke checks the whole manifest
before running Ninja, so a cycle in a target that is not currently requested
can still make `generate` or `build` fail with `Circular dependency detected`.

Remove the cycle by changing the dependency graph so that no target depends,
directly or transitively, on itself. A multi-output target is one build step:
referencing a different output path does not break the cycle. See the tested
[order-only cycle example](users-guide.md#dependency-and-build-graph-semantics)
and [ADR-0068](adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md).

## Bound manifest evaluation

The v0.1.0 release applies resource limits while Netsuke parses, expands, and
renders a manifest, including in `help targets` queries. The defaults are
1,000,000 instructions per evaluation, 100,000,000 instructions per manifest, 1
MiB per rendered value, 16 MiB of rendered output, 4 MiB of template source,
10,000 `foreach` values, 50,000 expanded entries, and 256 MiB of modelled bytes
retained by expanded `foreach` entries.

The retained-byte ceiling is new in this release. Before cloning an entry for
one `foreach` item, Netsuke estimates the structure that clone retains and
charges the estimate to one shared allowance. A manifest that previously loaded
can now fail with `Manifest resource budget exhausted` when its expanded
entries retain more than 256 MiB in total. Raise the ceiling through the
`manifest_expanded_bytes` configuration key, the
`NETSUKE_MANIFEST_EXPANDED_BYTES` environment variable, or the
`--manifest-expanded-bytes` flag when a manifest genuinely needs more; project
configuration and its `extends` chain may only narrow the value.

The limits use the existing configuration precedence. Operators can set or
narrow them through trusted configuration, environment variables, or CLI flags;
project configuration and its `extends` chain may narrow an established limit
but cannot widen it. Invalid or non-positive values now fail configuration
loading. See the [resource budgets](users-guide.md#resource-budgets) section
for the complete key, environment-variable, and flag reference, along with the
failure diagnostic.

## Bound delayed path-placeholder expansion

The v0.1.0 release also applies the rendered-manifest ceiling to delayed
path-placeholder expansion during graph construction. Manifest rendering leaves
a short internal marker where a recipe writes `{{ ins }}` or `{{ outs }}`;
lowering later replaces each accepted marker with its complete path list. Those
binding bytes were previously unbounded. A manifest that previously loaded can
now fail with `Manifest resource budget exhausted` at stage
`graph_construction` when its expanded path lists exceed the 16 MiB default.

The allowance is shared by every command, target, and action in one lowering
pass, so splitting an expansion across recipes does not reset it. Raise the
ceiling through the `manifest_rendered_manifest_bytes` configuration key, the
`NETSUKE_MANIFEST_RENDERED_MANIFEST_BYTES` environment variable, or the
`--manifest-rendered-manifest-bytes` flag when a manifest genuinely needs more;
project configuration and its `extends` chain may only narrow the value. A
build failure records one `netsuke_manifest_budget_exhausted_total` count
labelled `stage="graph_construction"` and `budget="recipe_expansion_bytes"`,
and the build path reports `error_category="recipe_expansion_budget_exceeded"`
in its graph-generation telemetry. Manifest-query loads (`help targets`, and
`check` in a build with the `lint` feature) report the diagnostic without that
counter. See the [resource budgets](users-guide.md#resource-budgets) section
for the complete reference and diagnostic.

## Bound `flatten` traversal

The `flatten` filter now has fixed ceilings: 1,000,000 traversal visits
(containers included), 100,000 retained leaves, and a nesting depth of 128. The
visit and leaf ceilings are shared by every `flatten` call in one manifest
load, so a template loop that calls the filter repeatedly draws from the same
allowance rather than multiplying its work by the iteration count. The depth
ceiling applies to each traversal.

A breach fails with an `InvalidOperation` error that names the exhausted
ceiling. Reduce the nesting depth or the shared expansion, or split the work
across manifests. The ceilings are fixed and apply to discovery and build
rendering alike; they are covered under
[resource budgets](users-guide.md#resource-budgets) alongside the existing
manifest-evaluation limits.

## Bound `uniq` and `group_by` key hashing

The `uniq` and `group_by` filters now validate each candidate key with a fixed
per-call allowance: 100,000 value occurrences, a nesting depth of 128, and 8
MiB of string and byte payload. The walk counts every occurrence, so a
descendant shared between two parents is charged for each reference. A value
the engine marks invalid is refused rather than hashed. A breach fails with an
`InvalidOperation` error that names the filter; a refused `group_by` lookup
returns no match rather than an error.

These ceilings apply to each filter call and are separate from the `compact` and
`flatten` allowances. Group by a smaller attribute value, or split the work
across manifests. Splitting does not preserve global semantics by concatenating
the results: a key can recur in several partitions, so merge the partitions and
deduplicate or regroup them before use. The ceiling is fixed, so an input that
exceeds it needs a smaller key or preprocessing rather than a larger limit. See
[resource budgets](users-guide.md#resource-budgets).

## Bound `compact` collection

The `compact` filter now charges each member it examines against two fixed
ceilings: 100,000 members per call and 1,000,000 per manifest load. No call
retains more than 100,000 members. Only the manifest-wide ceiling is shared by
every `compact` call in one load; each call has its own 100,000 ceiling.

A call that needs more than the per-call ceiling fails with
`Manifest resource budget exhausted during collection`. When the manifest
allowance runs out first, the call fails earlier, at the `collection_aggregate`
stage. Engine work that happens before a member exists, such as a repetition of
an empty sequence or a slice with a very large start, is outside the per-member
allowance.

The ceilings are fixed. Reduce the sequence, or split the work across
manifests. See [resource budgets](users-guide.md#resource-budgets).

## Bound `shell_join` output

`shell_join` now fails with `netsuke::jinja::shell::join_limit` when one join's
encoded command line exceeds a fixed 1 MiB ceiling. Reduce the joined input, or
split the join into smaller fragments. See
[resource budgets](users-guide.md#resource-budgets).

## Bound `extends` chains

A configuration file's `extends` chain may now name at most 64 files, counting
the file that starts it. The limit arrives with the OrthoConfig 0.12.0
dependency upgrade; earlier releases loaded chains of any length. A chain that
exceeds the limit fails before the excess file is read, with a diagnostic that
names the limit and the chain admitted so far.

An explicitly selected chain (`--config` or `NETSUKE_CONFIG`) and a project or
user configuration chain fail the load when they exceed the limit. A chain
reached only through the dependency's automatic candidate walk is not fatal by
itself: when no candidate loads, discovery reports the first retained failure,
which may belong to a different candidate. Flatten any chain longer than 64
files: merge inherited values into fewer files, or remove a link that no longer
carries settings.

## Declare the manifest schema version

Earlier betas required `netsuke_version` but accepted any semantic version
there. v0.1.0 admits exactly `1.0.0`, the release of the manifest schema it
reads. This is the schema's version, not Netsuke's: a manifest for Netsuke
v0.1.0 declares `"1.0.0"`, not `"0.1.0"`.

### Before: a declaration earlier betas accepted

<!-- tested-example: migration-schema-before -->
```yaml
netsuke_version: "0.1.0"
targets:
  - name: hello
    command: echo hello
```

### After: the one schema release v0.1.0 admits

<!-- tested-example: migration-schema-after -->
```yaml
netsuke_version: "1.0.0"
targets:
  - name: hello
    command: echo hello
```

The reader rejects a missing declaration, a value that is not a string, a
string that is not a semantic version, and a version outside the supported
range. All four rejections happen immediately after the YAML is parsed and
before any variable, macro, `foreach`, `when`, or template helper runs, so an
unsupported manifest cannot evaluate `env()`, read a file, or run a shell
command on the way to its own rejection.

Only the literal schema release is admitted. A version inside the supported
range that is not `MAJOR.MINOR.0` — `1.0.1`, `1.0.0-rc.1`, or a value carrying
build metadata — is reported as non-canonical rather than as unsupported,
because no future reader could start accepting it. A non-canonical version uses
the invalid-version message rather than the unsupported-version one, so the
diagnostic does not name the declared and supported schemas; it reports the
`netsuke::manifest::schema_version` code. Only an unsupported version names
both schemas.

Each rejection prints one of three messages. A missing declaration prints:

<!-- tested-example: migration-schema-missing-message -->
```text
[netsuke::manifest::schema_version] The manifest must declare 'netsuke_version'.
```

A value that is not a string, is not a semantic version, or is semantic but not
canonical prints:

<!-- tested-example: migration-schema-noncanonical-message -->
```text
[netsuke::manifest::schema_version] 'netsuke_version' must be a semantic-version release in MAJOR.MINOR.0 form.
```

An unsupported version names the manifest as the loader knew it — the path
given to `--file` or discovered by default — together with the declared
`MAJOR.MINOR` and the schema this release accepts:

<!-- tested-example: migration-schema-mismatch-message -->
```text
[netsuke::manifest::schema_version] Netsukefile declares manifest schema 1.1, but this Netsuke supports schema 1.0.
```

Every case carries the same remedy line, which is not part of the bracketed
message:

<!-- tested-example: migration-schema-help-message -->
```text
Declare the exact supported schema release in MAJOR.MINOR.0 form, without prerelease or build metadata.
```

The bracketed code is part of the localized message text rather than only a
diagnostic-code field, so it also appears as prose. In human mode the report
keeps the `Failed to load manifest at <path>.` context line, because the schema
diagnostic names the declared and supported schemas but never the file it
refused. In `--json` output the top-level `code` is `netsuke::manifest::parse`,
and the whole bracketed message appears as an entry of the `causes` array. See
[Declare the schema version](users-guide.md#declare-the-schema-version) for the
full behaviour and the diagnostic shape.

Human mode now also renders the manifest diagnostic itself. A schema rejection
keeps its "Failed to load manifest at …" context line, while a YAML parse
failure shows a quoted snippet of the offending line instead. See
[Read a manifest failure in human mode](users-guide.md#read-a-manifest-failure-in-human-mode)
for which failures show which.

Before changing `netsuke_version`, verify that the reader supports the schema
features used by the manifest. Changing the declaration alone does not migrate
unsupported syntax.

## Use UTF-8 manifest and working-directory paths

The Ninja invocation chain accepts only UTF-8 paths. This includes the manifest
selected by `--file` or `NETSUKE_FILE`, the working directory selected by
`--directory`, and the paths passed to the unstable Rust Ninja APIs. The
`directory` setting is CLI-only; it has no configuration-file counterpart.

Command-line `--file` and `--directory` values are checked before manifest
discovery or runner setup. If the operating system supplies bytes that are not
valid UTF-8, parsing fails with a localized diagnostic naming the affected
option. A `file` value in a configuration file must decode as UTF-8, while a
`NETSUKE_FILE` value is checked while the environment layer extracts it; both
fail before the merged configuration reaches the runner.

Callers migrating from a non-UTF-8 path must rename or relocate the manifest or
working directory, so its path is representable as UTF-8, then pass the
supported path through `--file`, `--directory`, configuration, or
`NETSUKE_FILE` as appropriate. Environment-variable payloads used for the Ninja
child remain platform-native and are not subject to this path restriction.

## Check filenames used by manifest `glob()`

The beta3 release tightens the Jinja `glob()` helper. A manifest that expands a
matched path containing whitespace, control characters, or shell punctuation
now fails during manifest loading. Beta3 accepted ASCII letters, digits, `/`,
`:`, full stop, underscore, hyphen, and comma. The
[v0.1.0 subsection](#reject-commas-in-glob-matched-paths) drops the comma from
that set, so only ASCII letters, digits, `/`, `:`, full stop, underscore, and
hyphen remain accepted. This beta3 change prevents a checkout filename from
becoming executable shell syntax when a `foreach` item is interpolated into a
`command` or `script`.

Published beta2 does not reject these non-portable unquoted paths.

Rename affected files to use the accepted character set, or change the manifest
so filesystem-derived paths do not cross the Jinja command-template boundary.
The Rust `manifest::glob_paths` query retains its previous contract and
continues to return any matching UTF-8 file path because its callers own their
downstream escaping boundary.

### Reject commas in `glob()` matched paths

v0.1.0 also rejects a matched path that contains a comma. PowerShell cmdlet
argument parsing treats a bare comma as an array separator, so a pattern such as
`foreach: glob('assets/*.txt')` could turn one matched path into several
arguments of a trusted recipe. Such a manifest now fails during manifest
loading with `characters that require shell quoting`.

Rename the file so the comma is gone, or remove the matching `glob()` call or
narrow its pattern so the path is excluded. The rejection happens while
`glob()` is evaluated, whatever the recipe or the selected shell, so passing
the path through the `shell_quote` or `shell_join` helper does not rescue it.
See [Discover files with `glob`](users-guide.md#discover-files-with-glob) for
the accepted characters.

Relative manifest glob patterns, including parent-relative patterns, now
resolve from the manifest directory or workspace root rather than the process
working directory. Relative results retain their pattern-relative spelling
after the workspace base is stripped; absolute patterns remain absolute. The
manifest parse boundary supplies this base, so glob expansion does not read or
mutate process-global working-directory state. Callers of the Rust
`glob_paths(pattern, base)` API can supply the same base explicitly.

## Opt into recursive workspace executable discovery

Published beta3 recursively searched the workspace after a default `which` or
`command_available` lookup missed with an empty or unset `PATH`. That allowed a
checkout-controlled executable to become the resolved command without the
manifest explicitly naming the workspace search.

The default `cwd_mode="auto"` now searches only `PATH` and reports the command
missing when `PATH` is empty or unset. `cwd_mode="always"` adds only the
workspace root/current directory, while `cwd_mode="never"` excludes it.

If a trusted manifest deliberately needs recursive discovery, change that call
to `which('tool', cwd_mode='workspace-recursive')` or
`command_available('tool', cwd_mode='workspace-recursive')`. Treat this as a
trust-boundary decision: the recursive mode may resolve an executable supplied
by the checkout. `NETSUKE_WHICH_WORKSPACE=0` remains a kill-switch for that
explicit mode.

## Review `which` resolver metrics

The `netsuke_stdlib_which_cache_total` and
`netsuke_stdlib_which_resolution_total` counters include a `cwd_mode` label.
The label uses `auto`, `always`, `never`, or `workspace_recursive`. The
manifest option is spelled `workspace-recursive`, with a hyphen, while the
metric label uses an underscore. Update fixed-label queries, recording rules,
dashboards, and alerts that match either counter. See the
[users' guide](users-guide.md#which-resolver-observability) for the full label
reference and
[ADR-0024](adrs/adr-0024-require-explicit-recursive-which-search.md) for the
decision.

## Environment and configuration value spellings

Configuration files and environment variables now share one policy parser, so
mixed-case policy values such as `color = "AlWaYs"` and `NETSUKE_COLOR=ALWAYS`
are accepted alongside the canonical lowercase spellings. Surrounding
whitespace is still not part of a policy spelling: a quoted file value such as
`color = " always "` is rejected, while the environment value parser trims it,
so `NETSUKE_COLOR=' always '` is accepted. Boolean environment variables
additionally accept `1` and `0`, while configuration files keep strict Boolean
typing. `NETSUKE_NO_INPUT` carries a policy check as well, so
`NETSUKE_NO_INPUT=0` parses to `false` and is then rejected; only `true` and
`1` are usable. List variables accept a scalar or a serialized JSON array. The
indexed `NETSUKE_<KEY>__0` spelling is not a list form: replace it with a
scalar or a JSON array. See
[ADR-0083](adrs/adr-0083-accept-environment-boolean-digits-and-case-insensitive-policies.md).

## Colour, emoji and progress are resolved once

Netsuke now resolves colour, emoji, progress, accessibility and JSON into a
single display plan before any output is written. Existing command lines and
configuration files keep working. The behaviour changes are listed here; Rust
callers should also read
[Rust API: resolve a display plan](#rust-api-resolve-a-display-plan).

Behaviour users should know about:

- `--color always` styles Netsuke's own tracing messages, Miette diagnostics,
  and Clap help and version output even when the stream is a pipe. Generated
  artefacts and forwarded subprocess output stay unstyled.
- `--color always` overrides colour suppression from both `NO_COLOR` and
  `TERM=dumb`, so Netsuke's own output is still styled. Output mode is a
  separate decision: with `--accessibility auto` a dumb terminal still selects
  accessible mode, because it cannot render live redraws. Use
  `--accessibility off` to force standard mode against it; live redraws stay
  disabled.
- `--accessibility on` and `--accessibility off` name the output mode directly
  and take precedence over every inferred choice.
- An empty `NO_COLOR` no longer suppresses colour. The variable counts as set
  only when it has a non-empty value, which is what the `NO_COLOR` convention
  asks for; a bare `NO_COLOR=` in a shell or CI environment now leaves colour
  and accessible mode alone. Previously any presence of the variable was enough.
- Usage errors and the human-readable configuration-load error stay plain under
  every policy, because the configuration that would select a policy has not
  been read yet. The structured `tracing` events emitted beside them do follow
  `--color`.

See [Colour](users-guide.md#colour) and
[Accessible output](users-guide.md#accessible-output) for the full precedence
rules.

## Opting into console output

v0.1.0 adds the opt-in `console` field for actions and targets. It selects
Ninja's special console pool for that build edge, so a long-running recipe can
show its output as it runs. Existing manifests need no change: `console`
defaults to `false`.

Ninja runs one console edge at a time; other edges keep running, but Ninja
buffers their output and progress while a console edge is active. Only the
edges a manifest marks with `console: true` use the pool: where a shared rule
sets `pool = console`, Netsuke clears that inherited binding on edges that did
not opt in. Netsuke forwards Ninja's output as it reads it outside JSON mode,
but recipes receive a pipe rather than a PTY and may buffer their own output.
See the [console-pool guidance][console].

## Opting into ordered command lists

Existing scalar `command` recipes remain valid, and command lists remain
opt-in, ordered and fail-fast. Their `command_isolation` mode defaults to
`shared`, so entries share one shell and its state. Set
`command_isolation: isolated` to start each entry from the action's initial
working directory and environment. POSIX and Bash use a subshell per entry;
Windows PowerShell uses a child process per entry. Isolated mode has a distinct
action identity; existing manifests need no migration. See
[Rules and recipes](users-guide.md#rules-and-recipes) and the
[Windows legacy recipe contract](users-guide.md#windows-legacy-recipe-contract)
for the syntax and shell-specific behaviour.

## Close every shared PowerShell command-list entry

A `shared` PowerShell `command` list runs as one script, so PowerShell parses
each entry where the previous one stopped. An entry that ends inside a single-
or double-quoted string, a here-string, a block comment, a `$()` substitution,
or a trailing backtick escape is now rejected, because the next entry's path
literal would otherwise be parsed inside that region. Close the region inside
its entry and keep the marker at an unquoted site. Merging the entries alone
does not help when the merged text still places the marker inside the quoted
region.

Before, the first entry leaves a double-quoted string open and the second
entry's marker is parsed inside it:

<!-- tested-example: migration-powershell-list-before -->
```yaml
netsuke_version: "1.0.0"
targets:
  - name: out.txt
    sources: input.txt
    command:
      - Write-Output "prefix
      - Copy-Item {{ ins }} {{ outs }}
```

After, the quote closes in the first entry, so the marker is lowered at its own
unquoted site:

<!-- tested-example: migration-powershell-list-after -->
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

## Replace script `$in` and `$out` path substitution

Published beta3 lowered `$in` and `$out` in `script:` recipes to Ninja's own
rule variables, so they expanded to the edge's input and output paths. In beta4
they are ordinary shell variables in both `command:` and `script:` recipes:
Netsuke doubles their dollars for Ninja, and the selected shell receives `$in`
and `$out` unchanged. A script that relied on the old expansion now reads
whatever those shell variables hold, which is usually nothing.

Replace each such use with the Netsuke path markers:

<!-- tested-example: migration-path-markers-manifest -->
```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    script: |
      cat {{ ins }} > {{ outs }}
defaults: [output.txt]
```

`{{ ins }}` and `{{ outs }}` are shell-quoted for the selected route, so no
further quoting is needed. See the
[users' guide safety boundary](users-guide.md#review-the-safety-boundary) for
the full marker contract.

Write every other shell dollar normally. `$PATH`, `$in`, `$out`, `$ins`, and
`$outs` are shell variables in both recipe forms; Netsuke doubles the dollar
only in the generated Ninja file, so the shell receives the single-dollar
spelling. Remove any `$$PATH` workaround a manifest carried for an earlier beta.

Paths and metadata are escaped separately from recipe text:

- A space in a build or default-target path is escaped for Ninja, so outputs
  whose names contain spaces remain valid.
- A path containing `|`, a control character, `$`, or a colon is rejected.
- A literal dollar in a `description`, `depfile`, `deps`, or `pool` value is
  doubled, so `depfile: $out.d` names a file called `$out.d` rather than
  expanding a Ninja variable. Newline, carriage-return, and NUL characters in
  those fields are rejected.

## Separate a substitution closer and a following `#`

**What to do:** if a recipe is rejected with an invalid-command diagnostic that
names an ambiguous substitution boundary, find the `)#` it points at. Put a
space before the `#` when it starts a comment, or quote it when it is data. The
rest of this section explains why and shows both forms.

Netsuke now rejects a POSIX or Bash `command:` or `script:` recipe when a `)`
that closes a `$(...)` or `$((...))` substitution is immediately followed by
`#` and the substitution source contains the `case` reserved word. A `)` that
closes a substitution stays part of the surrounding word, so `#` after it is
word data; a `)` that terminates a `case` pattern is an operator, so `#` after
it starts a comment. The scanner cannot tell the two apart without the `case`
grammar, so it fails closed rather than encode a later path for the wrong shell
context.

The check matches a whole-word `case` followed by a whole-word `in` in the
substitution's raw text. That over-approximation is deliberate: narrowing it
would mean parsing the substitution again, which is the ambiguity the check
exists to avoid. Two consequences follow. Quoted argument data that keeps the
two words adjacent, such as `printf %s 'x case in y'`, is rejected even though
the shell reads it as a string. A wholly quoted header such as
`printf '%s' 'case in'` is accepted, because the quote between the words breaks
the pair. Either way a recipe of that shape takes the same remedy as any other
rejected one.

The remedy depends on what the `#` means in the recipe.

- When `#` starts a comment, separate it from the closer with a space, a tab,
  or a newline. The shell then sees the comment it always did, and the text of
  that comment stops reaching the command's arguments.
- When `#` is literal word data, keep it inside a quoted region or escape it as
  `\#` in an unquoted word. Both forms leave the word the shell receives
  unchanged; only whitespace or an escape may separate it from the closer.

This recipe triggers the rejection:

<!-- tested-example: migration-case-hash-rejected -->
```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    script: |
      echo "$(case x in x) :;; esac)# trailing comment"
      echo {{ ins }} > {{ outs }}
defaults: [output.txt]
```

The `#` there is word data: the double quote that opens before `$(` closes after
`comment`, so the literal text reaches `echo`. This rewrite clears the
rejection while keeping that output: it closes the double quote after the
closer and reopens a single-quoted region for the literal hash.

<!-- tested-example: migration-case-hash-quoted-fix -->
```yaml
      echo "$(case x in x) :;; esac)"'# trailing comment'
```

The argument is unchanged, so the recipe prints what it printed before. Placing
a space before the `#` also clears the rejection, as in
`... esac)" # trailing comment`, but it turns the text into a real comment:
that is the correct form when the recipe never meant to echo it, and the wrong
form when it did.

A separate unquoted recipe takes the other rewrite, escaping the `#`. Escaping
is not an option inside the quoted recipe above, because a backslash inside
double quotes does not escape `#`:

<!-- tested-example: migration-case-hash-escaped-fix -->
```yaml
      echo $(case x in x) :;; esac)\#literal
```

Without the escape this line is rejected, because `#literal` sits directly
after the closer. With it, the `case` still emits nothing and the word stays
`#literal`, so the line prints `#literal` rather than starting a comment.

The check scans raw recipe source, so it also rejects a `case` that appears
inside a string or a comment within the substitution. Anything that separates
the `#` from the closer, including the `\#` escape, lifts the rejection whether
or not the `case` was a real keyword. A rejection therefore means "the scanner
cannot prove which `)` this is", not "this recipe is unsafe".

Recipes that do not place `#` directly after a substitution closer are
unaffected by the ambiguity rejection. The
[users' guide safety boundary](users-guide.md#review-the-safety-boundary)
describes the full comment and substitution rules.

## Keep a `case` pattern list inside its command substitution

A `case` construct inside a POSIX or Bash `$(...)` substitution no longer ends
the substitution early. The scanner tracks the construct's pattern lists and
arms, so the `)` that terminates a pattern stays inside the substitution and
only the real closer is checked. A path marker in the arm is still refused,
because Netsuke does not lower a marker inside a command substitution; move the
marker after the substitution, or compute the value first and use a shell
variable inside it.

Bash allows one optional `(` before a pattern list, and the whole list may be
spelled `esac`, as in `case esac in (esac) …`. The opener now starts the list,
so that pattern is text rather than the construct's end. A recipe that placed a
path marker in such an arm used to be accepted with the marker encoded for the
enclosing quote context; it is rejected like any other marker inside a command
substitution.

The check also scans raw source, so a substitution whose text reads as a
`case ... in` header, such as `grep case in file`, is rejected when a later
marker follows. Move the marker before that substitution, or pass the word
through a variable so the substitution no longer contains the header.

## Update heredoc delimiters Netsuke cannot model

Netsuke tracks POSIX heredoc bodies so it never lowers a path marker into text
the shell still expands. It now reproduces the shell's own word and line rules
and fails closed instead of copying a delimiter it cannot model. A recipe that
used one of the rejected forms below now fails at IR lowering with an
`ir.invalid_command` diagnostic naming the reason, for example
`unsupported heredoc delimiter syntax: unclosed quote`.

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
  are valid shell. Netsuke rejects them because it does not model an expansion
  in a delimiter word, and double quotes do not change that. Use an unquoted
  literal delimiter, such as `cat <<END` with a terminating `END` line, when
  the body needs parameter expansion, command substitution, or arithmetic
  expansion. Quoting or escaping the delimiter, as in `cat <<'$DELIM'`,
  `` cat <<'`delim`' ``, or `cat <<\$DELIM`, suppresses those expansions
  throughout the body, because the shell treats a delimiter word with any
  quoted part as quoted. Use a quoted or escaped delimiter only when the body
  must stay literal.

The comment and unclosed-quote entries also apply to a rendered delimiter: if a
marker inside the delimiter lowers to a path that would introduce one of those
forms, Netsuke rejects the substitution too. A rendered delimiter must also
stay one word. A marker expands to every bound path, joined by blanks, so a
marker that binds more than one path renders a delimiter the shell would split;
Netsuke rejects that rather than guessing which word the shell keeps. Use a
literal delimiter when the word must stay unambiguous.

Netsuke does not interpolate markers in a heredoc body in a `script:` recipe.
It copies them unchanged. The shell still processes the body according to its
normal heredoc rules, including parameter and command substitutions when the
delimiter is unquoted. Netsuke interpolates markers in the delimiter word. A
recipe that needs a marker lowered on a body line must close the heredoc first,
so the marker stands in ordinary script text instead.

The delimiter word now follows the shell's token rule. Only an ASCII space,
tab, or newline, or one of `;`, `&`, `|`, `(`, `)`, `<`, and `>`, ends it. A
non-ASCII space, carriage return, vertical tab, or form feed stays part of the
delimiter, so the closing line must spell the complete word. A recipe that
wrote a delimiter such as `EOF` followed by a no-break space and `X` used to
close its body at a line spelling `EOF`; that line is body text now, and the
recipe must either spell the whole delimiter on the closing line or change the
delimiter.

Two rules are unchanged in intent and now stated explicitly. A `<<` inside a
`$(( ))` arithmetic expansion is a left shift, not a heredoc, so arithmetic
expressions pass through unchanged. A `#` inside a `${ }` parameter expansion
is expansion syntax rather than a comment — `${name# #}` is one such pattern
removal — so a heredoc declared later on that line is still tracked.

See the
[users' guide safety boundary](users-guide.md#review-the-safety-boundary) for
the full heredoc contract.

## Update heredoc boundaries Netsuke cannot place

Netsuke starts a queued heredoc body only at the unquoted newline that ends the
command line declaring it, and rejects a boundary it cannot place rather than
guessing. A recipe that relied on one of the rejected forms below now fails at
IR lowering with an `ir.invalid_command` diagnostic naming the reason, for
example `unsupported heredoc boundary: command substitution newline`.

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
- **Escape-bearing ANSI-C string**, such as `$'a\'b'`, wherever command text
  is scanned, whether or not a heredoc declaration is pending, and including
  `$` and the quote split by a backslash-newline continuation. Bash and the
  POSIX quote rules end the string at different quotes, so Netsuke cannot place
  a later boundary or encode a later marker. Rewrite it as an ordinary quoted
  string, for example `'a'\''b'` or `"a'b"`, or drop the escape. An escape-free
  `$'...'` string is accepted, and heredoc bodies and comments are copied
  without this check.
- **End of script.** The end of the input is not a boundary. In a script, a
  body that never reaches its terminator is copied literally and not reported.
  A command recipe additionally runs the rendered command through the `shlex`
  check, so it fails as an invalid command only when that check finds an
  unmatched quote in the text. Keep the terminator inside the recipe.

See the
[users' guide safety boundary](users-guide.md#review-the-safety-boundary) for
the full heredoc contract.

## Remove a backslash before a path marker

Netsuke now rejects a `{{ ins }}` or `{{ outs }}` marker that directly follows
an unpaired backslash in POSIX and Bash `command:` and `script:` text and in a
heredoc delimiter. The backslash would escape the first character of the
substituted path, so a path beginning with `"` could close a double-quoted
string and inject shell syntax.

Choose the fix by what the backslash was for:

- To keep one literal backslash before the path, write `\\{{ outs }}`. Each
  escaped pair renders one backslash.
- To keep the path literal, drop the backslash and place the marker inside
  single quotes, as in `'{{ outs }}'`.
- Where the backslash was a leftover escape, delete it. Netsuke already quotes
  the substituted path for its shell context.

The rejection reads:

<!-- tested-example: migration-backslash-marker-message -->
```text
Invalid command interpolation: escape sequence before a recipe marker.
```

### Before: a marker after a single backslash

<!-- tested-example: migration-backslash-marker-before -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: greeting.txt
    command: printf 'Hello from %s\n' \{{ outs }} > greeting.txt
```

### After: a backslash pair, or single quotes

Write a pair when the recipe needs a literal backslash:

<!-- tested-example: migration-backslash-marker-pair -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: greeting.txt
    command: printf 'Hello from %s\n' \\{{ outs }} > greeting.txt
```

Or place the marker inside single quotes, where backslashes are literal:

<!-- tested-example: migration-backslash-marker-quoted -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: greeting.txt
    command: printf 'Hello from %s\n' '{{ outs }}' > greeting.txt
```

Only a marker whose preceding run of backslashes has odd length needs a
rewrite. These cases need no change:

- A backslash pair, which already decodes to one literal backslash.
- A marker inside single quotes, where a backslash escapes nothing.
- A backslash-newline continuation.
- A marker in a heredoc body or a shell comment is not interpolated by Netsuke.
  Only the heredoc delimiter word is scanned. The shell still processes a
  heredoc body according to its normal expansion rules.
- PowerShell `command:` and `script:` recipes, whose escape character is the
  backtick. They follow the marker rules in
  [Windows legacy recipe interpreter](#windows-legacy-recipe-interpreter).

The decision is recorded in
[ADR-0027](adrs/adr-0027-command-placeholder-contract.md).

## Backtick substitutions restore their owning region

A closing backtick now restores the quote state of the shell region that opened
it, rather than the script-level state. A marker after the substitution is
encoded for that region, so a recipe that used to lower a marker with the wrong
quoting now produces a correctly quoted argument. Most recipes see no
difference: a top-level backtick still restores the script level.

Four shapes that could not be lowered safely now fail closed at IR lowering
with an `ir.invalid_command` diagnostic instead of producing a command whose
quoting disagrees with the shell:

- An unquoted `)` that would close the `$()` region owning an open backtick,
  as in ``printf '%s' $(printf %s `printf x) printf y` {{ ins }}``.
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

## Remove markers from Bash ANSI-C strings

Bash reads `$'…'` as an ANSI-C string, where a backslash escapes the character
after it. A POSIX or Bash `command:` or `script:` recipe that places
`{{ ins }}` or `{{ outs }}` inside one is now rejected. The rule applies to
both the `Posix` and `Bash` recipe shells, because a host's `/bin/sh` may or
may not implement ANSI-C quoting and Netsuke cannot see which interpreter runs
last.

Each apostrophe in the substituted path is rewritten as `'"'"'`, which assumes
those five characters only close and reopen ordinary single quotes. A path that
places a backslash immediately before an apostrophe then escapes the first
rewritten apostrophe, and a later apostrophe closes the ANSI-C string. The rest
of the path is parsed in a different quote state, so the emitted word can
change, the line can fail to parse, or path characters can become executable
shell syntax (CWE-78).

### Before: a marker inside the ANSI-C string

<!-- tested-example: migration-ansi-c-before -->
```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    script: |
      echo $'input: {{ ins }}' > {{ outs }}
defaults: [output.txt]
```

### After: the marker outside the string

<!-- tested-example: migration-ansi-c-after -->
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
readings, so such a recipe must be rewritten rather than merely moved.

PowerShell is unchanged, because `$'` is ordinary text there rather than an
ANSI-C opener. The rejection is reported as

<!-- tested-example: migration-protected-region-message -->
```text
Invalid command interpolation: recipe marker inside a protected shell region.
```

and a string whose body holds a backslash is reported as

<!-- tested-example: migration-ansi-c-escape-message -->
```text
Invalid command interpolation: escape-bearing ANSI-C quote.
```

Both use the existing localized `ir.invalid_command` diagnostic, so no new
error channel appears.

The [users' guide safety boundary](users-guide.md#review-the-safety-boundary)
documents the full marker contract, and
[ADR-0027](adrs/adr-0027-command-placeholder-contract.md) records the decision.

## Windows legacy recipe interpreter

A _legacy recipe_ is a `command:` or `script:` written as shell text. v0.1.0
makes the shell that runs one on Windows explicit: Netsuke starts Windows
PowerShell for every scalar command, ordered list, and script, regardless of
whether `netsuke` was launched from `pwsh`, `cmd.exe`, an IDE, or Git Bash. The
default is Windows PowerShell, not PowerShell Core.

**What to do:** a Windows manifest that contains POSIX-only syntax must either
move to PowerShell syntax or opt into the Bash compatibility route. Moving a
recipe looks like this:

<!-- tested-example: migration-windows-recipe-syntax -->
```yaml
# Before: POSIX syntax
command: "mkdir -p out && cp {{ ins }} {{ outs }}"
# After: PowerShell syntax
command: "New-Item -ItemType Directory -Force out | Out-Null; Copy-Item {{ ins }} {{ outs }}"
```

Netsuke runs the system's Windows PowerShell by absolute path with
`-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass`, so a recipe does
not load a PowerShell profile: aliases, functions, and `PATH` edits made there
are not available.

To keep POSIX recipes, select the Bash route:

<!-- tested-example: migration-windows-bash-route -->
```powershell
choco install git --yes --no-progress
$env:PATH = "C:\Program Files\Git\bin;$env:PATH"
$env:NETSUKE_WINDOWS_SHELL = "bash"
netsuke build
```

MSYS2 is equally suitable when its `bash.exe` is on `PATH`. The executable is
checked before `build` and Ninja-tool commands, so an absent selected Bash
runtime produces an actionable Netsuke error instead of a Ninja command-not-
found failure. `generate` resolves the selected runtime before graph generation
and writes no plan when resolution fails; `help targets` does not run recipes
and does not require the optional runtime.

In the default PowerShell route:

- Write `$name` for a PowerShell variable and `$env:NAME` for an environment
  variable. These are ordinary single dollars, not Ninja-escaped `$$` forms.
  PowerShell parses the braced variable name in `${VAR:-default}`, but does not
  perform POSIX default-value expansion.
- With `command_isolation: shared` (the default), an ordered list shares one
  PowerShell process. Variables, environment assignments, and current-directory
  changes persist between entries.
- With `command_isolation: isolated`, each ordered entry runs in a child
  process starting from the action's initial working directory and environment.
- Both modes are fail-fast. Netsuke checks `$LASTEXITCODE`, or the child's
  exit status, immediately after each list entry, so a non-zero status or
  terminating error stops the list before a later entry can overwrite it.
  Multiple native commands inside one entry are not individually instrumented.
- Each scalar, script, action, and target has a fresh shell process.

In both PowerShell `command:` and `script:` recipes, `{{ ins }}` and
`{{ outs }}` are valid only at unquoted insertion sites. If a marker is inside
an existing quoted string, remove the surrounding quotes and move the marker to
an unquoted site; Netsuke supplies its own standalone single-quoted path
literal. A marker immediately beside any PowerShell single-quote character,
including typographic forms, or another marker is also rejected because
standalone single-quoted literals could merge with adjacent string or argument
text. Markers in single- or double-quoted strings, here-strings, `$()` command
substitutions, immediately after a backtick, or in the raw native command
region after `--%` are rejected. The script scanner has no inert PowerShell
comment regions: markers in ordinary line-comment text remain eligible for
interpolation, while scanner-sensitive syntax after a comment boundary or any
mid-token `#` can make a later marker fail closed. This includes an apostrophe,
quotes, backticks, or substitution syntax. The `$in` and `$out` names remain
PowerShell shell variables, not Netsuke path markers.

Build and default-target paths containing spaces are escaped for Ninja, so
whitespace-containing outputs remain valid; quote any other path or argument
with the selected shell's syntax. Recipes up to 1 MiB are supported; a larger
one is rejected. A recipe too long for the Windows command line is passed
through a temporary `.ps1` response file that removes itself; the
[Windows legacy recipe contract](users-guide.md#windows-legacy-recipe-contract)
describes that transport. On POSIX and Bash routes, `$$` means the process
identifier; in PowerShell, `$$` is the automatic variable containing the last
token received by the session.

In Windows CI, the workflow step's shell does not choose the recipe shell:
whether the step runs under `pwsh`, `cmd`, or `bash`, Netsuke runs recipes
under Windows PowerShell unless `NETSUKE_WINDOWS_SHELL=bash` is set. Do not
treat a workflow-level `shell: bash` setting as evidence of recipe behaviour.
If selecting Bash, install Git with Chocolatey as above, prepend
`C:\Program Files\Git\bin` to that step's `PATH`, and set
`NETSUKE_WINDOWS_SHELL=bash` explicitly.

This is deliberately a v0.1.x shell-string compatibility boundary. The
structured command blocks and argv templates in
[RFC: structured command blocks and argv templates #573](https://github.com/leynos/netsuke/pull/573)
are planned for v0.2.0 to remove shell-dependent quoting, paths, variable
expansion, and exit-status ambiguity. They are not backported through an
implicit change to legacy recipes.

## Review automatic configuration precedence

**What to do:** if a restriction such as `fetch_default_deny`, `env_block_var`,
or `env_allow_var` lives only in a system file such as
`/etc/xdg/netsuke/config.toml`, and a user configuration file also exists, copy
the restriction into the user file. The user file now replaces the system file;
the two are not merged.

Automatic configuration discovery now checks every user location before any
system location. On Unix, with `XDG_CONFIG_HOME` unset, `$HOME/.netsuke.toml`
and `$HOME/.config/netsuke/config.toml` now outrank `/etc/xdg` system
configuration.

The two scopes are not merged. The winning user file and the `extends` parents
it names replace the system file, so every setting that exists only in the
system file stops applying. A system file that sets `fetch_default_deny = true`
no longer restricts a user file that sets only `jobs`, and the same loss
applies to every other system-only setting. Operators who keep both files must
review their fetch and `env_allow_var` policy and move any restriction they
still require into the user file or into another layer they trust, since a
restriction left only in the system file no longer takes effect.

### When the home directory is the project directory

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
configuration, which replaces the system file as the paragraph above describes.
Change the selected project directory, not only the shell's working directory:
`-C/--directory` takes precedence over the working directory, so an invocation
that still passes `-C "$HOME"` keeps `$HOME/.netsuke.toml` selected and must
drop or retarget that argument.

### Unloadable files and relative locations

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

## Review the project fetch-policy boundary

The fetch-policy merge distinguishes operator policy from project requests.
System and user configuration, `NETSUKE_` environment variables, and explicit
CLI options are operator-controlled. Every occurrence in the project
`.netsuke.toml` `extends` chain is untrusted by default. Its
`fetch_allow_scheme` and `fetch_allow_host` entries do not widen the operator's
allowlists unless the operator explicitly trusts project policy. Discovery
folds grants from every project-chain occurrence in dependency-first order and
retains the last present `fetch_default_deny` value. Without operator trust,
the grants are ignored and the folded value tightens the operator policy only
when it is `true`. An earlier project `true` does not survive a later present
`false`, and the project value cannot weaken an operator restriction.

Only system or user configuration, `NETSUKE_TRUST_PROJECT_FETCH_POLICY`, or
`--trust-project-fetch-policy` can enable project grants. Trust settings in the
project chain cannot authorize themselves. Project `fetch_block_host` entries
remain cumulative, and a block wins over an allow. If one file is reached from
both project and operator roots, each occurrence retains the authority of its
own root.

To trust a checkout deliberately, set `trust_project_fetch_policy = true` in
system or user configuration, set `NETSUKE_TRUST_PROJECT_FETCH_POLICY=true`, or
pass `--trust-project-fetch-policy`. With that operator opt-in, project scheme
and host grants from every project-chain occurrence append to the operator
values in dependency-first order. The last present project `fetch_default_deny`
value applies directly; when none is present, the operator value remains in
effect. A project cannot grant itself this opt-in because its
`trust_project_fetch_policy` field is ignored in every project-chain occurrence.

### Revalidate every redirected fetch

Before v0.1.0, the HTTP client followed redirects itself, so only the
caller-supplied URL was checked against the network policy. Every redirect
destination is now resolved and evaluated before a connection is opened. A
manifest that previously fetched through a redirect to a host or scheme the
policy refuses now fails with a localized diagnostic instead of silently
reaching the destination.

The redirect behaviour most callers depend on is retained. Statuses `301`,
`302`, `303`, `307`, and `308` are followed, relative `Location` values resolve
against the current URL, GET remains the method at every hop, and the chain
stops after five redirects. A destination that was already visited is refused
as a loop. Credentials in the URL are removed when a redirect changes origin,
and no redirect diagnostic discloses userinfo.

Caching keeps the same identity: the cache entry is still keyed by the original
caller-supplied URL. A cache miss applies the same policy checks to every hop
before storing a body, while a cache hit opens no connection. See
[Network fetch policy](users-guide.md#network-fetch-policy) for the operator
surface. Most manifests need no change, but a manifest that relies on
redirecting to a host outside the allowlist must now grant that host explicitly.

## Control manifest environment access

The Jinja `env()` helper can read process environment variables while rendering
a manifest. The new policy is optional and keeps existing behaviour when no
list is configured. Use arrays in configuration files:

<!-- tested-example: migration-env-policy-config -->
```toml
env_allow_var = ["CI", "PACKAGE_REGISTRY_TOKEN"]
env_block_var = ["AWS_SECRET_ACCESS_KEY", "GITHUB_TOKEN"]
```

The corresponding `NETSUKE_ENV_ALLOW_VAR` and `NETSUKE_ENV_BLOCK_VAR`
environment values are serialized JSON arrays. The command-line options take
one name and can be repeated:

<!-- tested-example: migration-env-policy-environment -->
```sh
export NETSUKE_ENV_ALLOW_VAR='["CI","PACKAGE_REGISTRY_TOKEN"]'
export NETSUKE_ENV_BLOCK_VAR='["AWS_SECRET_ACCESS_KEY","GITHUB_TOKEN"]'
netsuke --env-allow-var CI --env-block-var AWS_SECRET_ACCESS_KEY
```

An empty allowlist preserves default-allow behaviour. Once at least one
effective `env_allow_var` entry exists, names outside that list are denied.
`env_block_var` entries deny only their exact names when no allowlist is
active, and always override matching allow entries. The policy has no glob or
pattern matching. `env_allow_var` entries from the primary project file and
every file reached through `extends` in an automatically discovered project
chain are quarantined before policy composition. A checkout-controlled ancestor
therefore cannot widen the operator allowlist or activate default-deny.
`env_block_var` entries remain cumulative because they only restrict access.
Operator chains retain their grants. An explicitly selected configuration chain
that does not contain the project `.netsuke.toml` retains operator authority;
when the selected chain does contain it, that file and the `extends` parents it
inherits remain quarantined.

This policy reduces secret ingress into rendered manifest fields. It does not
make rendered manifest contents safe to log: allowed values still require the
existing output and logging discipline.

## Write project blocklists as arrays

A project configuration file, meaning the primary `.netsuke.toml` or any file
it reaches through `extends`, must write `env_block_var` and `fetch_block_host`
as arrays. This release rejects any other shape. A `null`, a scalar, an object,
a non-finite TOML float such as `nan`, `inf`, or `-inf`, and an array holding a
non-string entry or an invalid host pattern all stop loading with a validation
error that names the field. No discovered file layer is merged after such a
failure.

The reset is what this release removes. A non-finite TOML float becomes JSON
`null` on the way to the configuration merge, and the append strategy treats a
`null` collection as a reset, so a project file could clear block entries the
operator had set and invert the promise that a project blocklist only adds
restrictions.

### Before

<!-- tested-example: migration-blocklist-before -->
```toml
# .netsuke.toml: a non-array blocklist. Earlier releases accepted this and the
# merge cleared the operator's block entries; loading is now refused.
env_block_var = nan
fetch_block_host = inf
```

### After: blocklists written as arrays

<!-- tested-example: migration-blocklist-after -->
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

## Opting into serial dependency ordering

Set `dependency_order: serial` on an action or target to run its direct `deps`
in declaration order. Omitting the field, or setting it to `parallel`, keeps
the existing parallel behaviour. Serial ordering stops later direct
dependencies after an earlier one fails, while shared work still executes at
most once in the enclosing Ninja invocation.

Serial lists containing two or more dependencies require Ninja 1.10 or newer.
The `generate` command materializes its supporting dyndep sidecars beneath
`.netsuke/dyndep` in the effective working directory while writing the
generated Ninja manifest. The `build` and `clean` commands materialize the
sidecars before invoking Ninja with the generated Ninja file. User targets must
not use `.netsuke/dyndep` or `.netsuke/serial`: both namespaces are reserved
for Netsuke's generated state. Sidecars are immutable and content-addressed.
Retention keeps the current bundle plus at most 32 obsolete `.dd` files and 1
MiB of obsolete `.dd` bytes; stale `.tmp` files are cleaned while the exclusive
sidecar-directory lease is held. `clean` prunes only after successful
`ninja -t clean`, not after a failure. An old arbitrary `generate --output`
manifest needs regeneration only if retention has removed any of its referenced
sidecars. See [ADR-0012](adrs/adr-0012-bound-dyndep-sidecar-retention.md). The
[users' guide](users-guide.md#run-direct-dependencies-serially) documents the
execution scope and the independent-reachability boundary.

### Refuse an aliased generated-state directory

v0.1.0 also refuses to use `.netsuke` or `.netsuke/dyndep` when either part of
the generated-state directory is a symbolic link, a Windows junction, or not a
directory. `build`, `clean`, and `generate` report a localized error naming the
offending path. Retention resolved both parts through the workspace before this
change, so a project-supplied alias could make unrelated files look like
disposable sidecar entries.

Replace the alias with a real directory before retrying. A command carrying
sidecars refuses before it does any work. A bundle with no sidecars checks the
directory only at retention, and `clean` prunes after `ninja -t clean`, so a
sidecar-free `clean` can remove its declared build outputs before it reports
the alias. See
[Run direct dependencies serially](users-guide.md#run-direct-dependencies-serially)
and [ADR-0012](adrs/adr-0012-bound-dyndep-sidecar-retention.md).

## Expect phony and always work to run

No manifest needs an edit for these two shapes, but they now behave as their
names promised. One reservation is new: a manifest that already declares a
target or output inside `.netsuke/phony` must move it because that spelling now
names generated state. Generation rejects the literal and foldable spellings,
and it ignores ASCII case, because a case-insensitive volume resolves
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
dependency-only `phony` form whether or not it declares the flag. If the
aggregate's only work is its non-empty dependency list, remove a shell no-op
such as `command: ":"`; Netsuke does not launch a recipe for that entry.

A phony recipe may still write a nested output such as `build/report`. The
generated plan creates that directory just before the recipe runs, and only for
a target the build actually reaches.

A recipe that previously wrote a file at its declared name left that file
behind as the edge's declared output. `netsuke clean` no longer removes it, and
will not remove it after the upgrade either, because the generated
`.netsuke/phony` output does not replace the old path. Identify stale build
products from earlier runs and delete only the ones confirmed to have been
created by the recipe. A recipe that still writes its declared name recreates
it whenever the target is reached. Remove that file on every run only when it
is no longer wanted. Do not delete unrelated files that merely share a target's
name.

A target declaring `always: true` re-runs on every invocation that reaches it,
even when its inputs and output are unchanged. For a non-phony target, Ninja
records the output's modification time after the run: an otherwise up-to-date
dependant rebuilds when that recorded time changes and is skipped when it does
not. A recipe that rewrites identical bytes and restores the original
modification time therefore still lets `restat` skip such a dependant, while a
dependant with another changed input can still run. A target that also declares
`phony: true` takes the hidden-output lowering instead, where `restat` is
suppressed and an unchanged same-named file prunes nothing.

Because the generated Ninja text changes shape for these edges, a manifest that
compares `netsuke generate` output against a stored copy must update that copy.
A plan saved before the upgrade and still executed must be regenerated: the
saved file keeps the old edge statements and does not gain these behaviours.
See the [users' guide](users-guide.md#rely-on-phony-and-always-work-running) and
[ADR-0084](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md).

## Discover targets and actions

Target and action `description` values are optional discovery metadata. Adding
them does not change manifest compatibility, Ninja progress text, or build
execution: Ninja progress continues to use the referenced rule's `description`.
Existing manifests without these fields remain valid.

Use the new command to inspect the selected manifest:

<!-- tested-example: migration-help-targets -->
```sh
netsuke help targets
```

The command honours the usual manifest-selection options, including `--file` and
`-C/--directory`. It uses manifest-query rendering: discovery metadata and
structural rule selectors needed for graph validation are rendered, while
`command` and `script` recipe bodies are skipped. Consequently, build-only
helpers in those skipped bodies are not evaluated, and do not make discovery
fail. The command remains side-effect-free: it prints actions and targets
without running recipes or creating build outputs.

Queries allow only the lexical path filters `basename`, `dirname`,
`with_suffix`, and `relative_to`, the collection filters `uniq`, `flatten`,
`compact`, and `group_by`, the quoting filters `shell_quote` and `shell_join`,
and the clock-independent `timedelta` function. Query mode rejects direct
evaluation of all query-disabled, host-dependent, or side-effecting helpers in
this surface, including `env()` and `glob()`, file tests, filesystem metadata
filters such as `size` and `linecount`, `hash`, `digest`, `contents`,
`realpath`, and `expanduser`, executable discovery through `which` and
`command_available`, network and command helpers (`fetch`, `shell`, and
`grep`), and the clock-dependent `now()` function. When a `when` expression
uses a query-disabled helper, its action or target is retained as a conditional
entry instead of failing discovery. A `when` expression that evaluates to
`false` still excludes its entry.

Human-readable output marks a conditional entry with the localized
`[◇ conditional]` marker when emoji output is enabled, or `[? conditional]` in
the ASCII theme. JSON output includes the boolean `conditional` JSON field.
Existing manifests need no changes, but integrations must not treat a
conditional catalogue entry as a confirmed selected entry. Full rendering for
`build`, `generate`, and normal manifest output retains the full standard
library and its existing semantics; these restrictions apply only to
manifest-query rendering. See the detailed
[help targets documentation](users-guide.md#generate-and-inspect-artefacts). Add
`--json` to receive the versioned JSON result document; its `result.command` is
`help-targets`. `description` is part of the manifest format. The
human-readable layout of `netsuke help targets` may change, so a script should
read the `--json` document.

## Configure shell definitions

v0.1.0 lets an operator declare additional structured-command shells with a
`[[shells]]` registry. A definition names the shell, the program that name
would run, and the fixed arguments that program receives. Declare the key only
in system or user operator configuration: a project `.netsuke.toml`, a file
selected with `--config` or `NETSUKE_CONFIG`, and the environment each reject
it with a configuration-key error before any manifest is compiled, so a
checked-in Netsukefile cannot widen the shells a build may run. The definitions
merge by concatenation, and the merged registry may not reuse a built-in name
or declare a name twice.

A configuration that declares no `[[shells]]` key keeps the built-in shells and
needs no change. One that does declare the key must declare it in system or
user operator configuration: if a project `.netsuke.toml`, a file selected with
`--config` or `NETSUKE_CONFIG`, or the environment already carries it, remove
the key there or move those definitions to operator configuration, because
startup now fails the authority check before compiling a manifest. See the
[users' guide](users-guide.md#configure-shell-definitions) for the definition
fields, the merge rules, and the validation diagnostics.

## File-reading filters are bounded and confined to the workspace

The `contents`, `linecount`, `hash`, and `digest` filters now read through a
single bounded stream. One read is limited to 8 MiB by default, and a final
symlink component is rejected unless the manifest opts in; the opened object
must always be a regular file, so FIFOs and devices are rejected outright.

The `netsuke` command always uses the 8 MiB ceiling; it has no flag,
environment variable, or configuration key for it. A per-call `max_bytes`
argument can only narrow that budget: a larger request is clamped to the
ceiling rather than rejected. A manifest that reads a larger file through these
filters must read less, or split the file. Rust embedders set the ceiling with
`StdlibConfig::with_file_max_read_bytes`. Pass `follow_symlinks=true` to any of
the four filters when following a symlink is intended.

The `contents` and `linecount` filters require UTF-8 input and report an error
for other byte sequences; `hash` and `digest` stay byte-oriented and accept any
content. See the [users' guide](users-guide.md#configure-file-reading-limits)
for the full policy and its diagnostics.

v0.1.0 also confines these four filters to the configured workspace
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

## Graph view projection limits

`netsuke graph` measures its dependency/output cross product before expansion
and refuses a graph above fixed ceilings: 100,000 dependency-to-output edges,
200,000 node and default-target references, and 32 MiB of modelled projection
bytes, which charge the repeated paths, the action metadata and a fixed
allowance for each edge and reference. Rendered DOT and HTML artefacts are
limited to 16 MiB, and the `--json` envelope that embeds an artefact is limited
to 32 MiB. A projection refusal names the ceiling and the measured edge,
reference, or modelled-byte requirement; unrepresentable measurements are
reported as `usize::MAX`. A publication refusal names the ceiling and a lower
bound on the bytes the artefact needed, because rendering stops at the ceiling
and the full size of the refused document is never known. The ceilings are
fixed, with no configuration key; a manifest that multiplies its way past one
must split the graph or reduce the independent lists.

Existing public Rust calls need no change: `GraphView::from_build_graph`
remains infallible and unchecked, the `NodeView` metadata fields remain
`Option<String>`, and the renderer trait and `GraphArgs` are unchanged. Library
callers projecting an uncontrolled graph should call
`GraphView::try_from_build_graph`, which applies the same ceilings, counting a
copy of the action identifier and description for every output, and returns
`GraphViewError` instead. The `graph` command uses neither constructor: it has
its own crate-internal borrowed projection, which charges that metadata once
per build edge.

## New diagnostic metrics

No action is needed for the series in this section; they are listed so that an
operator who collects metrics knows what appears.

v0.1.0 also instruments configuration loading itself. The internal phase-level
series are `config_load_total`, labelled `phase=diag_mode|merge` and
`outcome=success|failure`, and `config_load_duration_seconds`, labelled only
`phase=diag_mode|merge`. The operator-facing startup-attempt series are
`netsuke_config_load_total`, labelled only `outcome=success|failure`, and
`netsuke_config_load_duration_seconds`, with no labels. Configuration-load
failures add bounded `operation` and `error_category` fields. Cached discovery
also records `netsuke_cli_config_discovery_total`, labelled
`outcome=success|error`, and `netsuke_cli_config_discovery_duration_seconds`
without labels. Neither exposes configuration paths. See the users' guide's
[bounded configuration metrics](users-guide.md#bounded-configuration-metrics)
and [interpret failures](users-guide.md#interpret-failures) sections.

Manifest schema admission has its own series,
`netsuke_manifest_schema_admissions_total`, labelled only `outcome` with one of
`admitted`, `missing`, `not_string`, `invalid`, `unsupported`, or
`not_canonical`. It counts admission decisions, not load attempts: YAML that
does not parse and manifests refused by the source-size budget return before
the gate and are not counted. Discovery queries such as `help targets` reach
the gate but do not record. See the users' guide's
[manifest schema-admission metrics](users-guide.md#manifest-schema-admission-metrics)
section.

`netsuke graph` adds `netsuke_runner_graph_renders_total`, labelled
`outcome=success` and `format=dot|html`, and
`netsuke_runner_graph_refusals_total`, labelled by a fixed `reason` and
`surface`. Projection, artefact-budget, and encoding refusals record the
refusal counter, and a refused run records no render counter; other failures,
such as an unloadable manifest or an unwritable output, record neither graph
counter. See
[Generate and inspect artefacts](users-guide.md#generate-and-inspect-artefacts)
for the label vocabularies.

## Tolerate the forwarding-failure warning on stdout

Netsuke counts every child-output forwarding failure in
`netsuke_ninja_forward_failures_total`, labelled by `stream` and
`failure_kind`, and emits a warning beside the output it describes. Forwarding
loss does not change the build result: the child's exit status remains
authoritative, so a build whose output a closed pipe truncated is reported as
the build it was.

One case moves a line onto stdout. When stderr is the destination that rejected
a write or a flush — for example under `netsuke build 2>&-` — the closed pipe
cannot carry its own warning, so Netsuke writes a line beginning
`netsuke: warning: failed to forward child stderr` to stdout instead. A script
that parses stdout must tolerate that line where it previously saw only build
output. JSON mode never reaches the fallback, because it drains both child
streams to a sink, so stdout stays one result document.

See
[Bounded output-forwarding metrics](users-guide.md#bounded-output-forwarding-metrics)
for the labels, the fallback condition, and what forwarding loss does and does
not change.

## Read the new Ninja failure diagnostics

A Ninja that cannot be started and a Ninja that ran and reported a failed
recipe now carry separate diagnostics. Automation that matches the previous
summary text must change:

- A missing or non-executable Ninja reports
  `netsuke::runner::ninja_spawn_failed` instead of the previous
  `running ninja with build file …` summary. Its message names the program that
  was attempted, and its help offers both remedies: install Ninja, or set
  `NETSUKE_NINJA`.
- A failed recipe reports `netsuke::runner::ninja_failed`, and its summary
  carries the status Ninja exited with.

Neither summary names the temporary build file. Under `--json`, `code` is now
set for both, where the invocation-context diagnostic left it null. Automation
that expects `code: null`, or that matches the old summary text, must accept
the new values. See
[Read a Ninja failure in human and JSON mode](users-guide.md#read-a-ninja-failure-in-human-and-json-mode)
for the fields and the remedies.

The change also breaks compilation for an exhaustive `match` on the public
`RunnerError`: it is not `#[non_exhaustive]`, so its new variants,
`NinjaSpawnFailed` and `NinjaFailed`, must gain arms, or the match needs a
wildcard arm. See
[Rust callers may need migration changes](#rust-callers-may-need-migration-changes)
for the full list of new variants.

## Human-mode failure causes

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

## Netsuke is a build tool, not a library

Netsuke is intended to be used as a command-line build tool. The only surfaces
it commits to are the Netsukefile manifest format and the graph export.
Everything else — the Rust API described in this part included — is private in
intent and unstable in practice: it may change shape, or vanish, in any release
without a deprecation period. Reliance on it is conditional on tracking those
changes.

Skip this part unless custom Rust code calls the `netsuke` crate. Nothing in it
affects the `netsuke` command or a `Netsukefile`.

### Rust callers may need migration changes

The convenience wrappers `run_ninja` and `run_ninja_tool` keep their
child-process behaviour: the child inherits the calling process's environment,
and Ninja is resolved exactly as before. Their program and build-file path
parameters now use `&Utf8Path`, so callers using `std::path::Path` must convert
those values. A caller that constructs `NinjaBuildRequest` or
`NinjaToolRequest` directly must pass `options: &options` in place of
`cli: &cli`; a caller coming from beta2 must also supply the required
`stderr_mode: StderrMode` field.

Several public types gained fields. Each exposes public fields and none is
`#[non_exhaustive]`, so a struct literal stops compiling until it names them:

- `Target` gains `console` (`false` or `true`). A caller coming from beta2
  must also add `description` (`None` or `Some(...)`).
- `BuildEdge` gains `output_visibility` and `progress_label`. Use
  `EdgeOutputVisibility::Buffered` for ordinary edges and `Immediate` when the
  manifest's `console: true` behaviour is required; use `None` for the default
  progress label.
- `Recipe::Command` gains `isolation`. Add
  `isolation: CommandIsolation::Shared` to a literal, and add the field or `..`
  to a pattern that destructures the variant.

Deserialized manifests remain compatible, because each new field has a default.

Three public error enums gained variants. None is `#[non_exhaustive]`, so an
exhaustive `match` must add an arm for each, or a `_` arm; callers that only
format or propagate the error need no change:

- `NinjaGenError` gains ten: `InvalidActionId`, `HiddenOutputUnavailable`,
  `ConsoleDependencyOnly`, `ConsolePoolConflict`, `DepfileDeclaredAsOutput`,
  `InvalidCommandIsolation`, `InterpreterBindingRequired`,
  `InterpreterResolutionFailed`, `PowerShellParentCommandLineTooLong`, and
  `PowerShellCommandLineTooLong`.
- `IrGenError` gains `AmbiguousSubstitutionBoundary` and
  `RecipeExpansionBudgetExceeded`.
- `RunnerError` gains `NinjaSpawnFailed`, `NinjaFailed`, and
  `HelpTargetsEdgesRequireJson`, plus `LintThresholdExceeded`, `CheckPolicy`,
  and `CheckSourceIndex` in a build with the `lint` feature.

The edge, not the action, now selects the console pool. An `Action::pool` of
`Some("console")` no longer gives a `Buffered` edge console scheduling, because
Netsuke clears the inherited rule-level binding on edges that did not opt in. A
caller that relied on the action pool alone must set
`output_visibility = EdgeOutputVisibility::Immediate` to keep it. `Immediate`
and a custom action pool are mutually exclusive: generation rejects a pool
other than `console` on a console edge, so clear the pool or set it to
`console`. `Action::pool` has no manifest counterpart; a manifest expresses the
same choice with `console: true`.

#### Before: a beta2 request literal

<!-- tested-example: migration-rust-request-before -->
```rust,compile_fail
use netsuke::cli::Cli;
use netsuke::runner::{BuildTargets, CommandEnv, NinjaBuildRequest, StderrMode};
use std::path::Path;

let cli = Cli::default();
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

#### After: the same literal on the beta3 shape

<!-- tested-example: migration-rust-request-after -->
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

Existing callers that construct `VerboseTimingReporter::new` continue to
receive timing summaries on stderr. Callers that need to capture or redirect
those summaries can opt into `VerboseTimingReporter::with_writer`; the
[developers' guide](developers-guide.md#verbose-timing-sink) documents the
owned sink and completion-ordering contract.

#### `Action` gains the hidden-output opt-in

`netsuke::ir::Action` gains `names_hidden_output: bool`. It defaults to `false`
and is omitted from the serialized action **only at that default**, so an
action that does not opt in keeps its digest and its generated text; an action
that sets it serializes the `true`. A caller that constructs `Action` as a
struct literal must now name the field. Manifest lowering always uses the
default, because `Action` has no deserialization path. The
[users' guide](users-guide.md#build-a-graph-directly) describes what opting in
does and when a graph is refused for it.

#### `InvalidCommand` carries a fixed rejection reason

v0.1.0 changes `IrGenError::InvalidCommand`: its `snippet: String` field is
replaced by `reason: &'static str`. A rejection now names the syntax it refused
instead of quoting the rejected command, because a rendered recipe can contain
a value resolved from the environment. A pattern match that binds or
destructures `snippet` must change to bind the new field or ignore it.

Before:

<!-- tested-example: migration-rust-invalid-command-before -->
```rust,compile_fail
use netsuke::ir::IrGenError;

fn describe(err: IrGenError) -> String {
    match err {
        IrGenError::InvalidCommand { snippet, .. } => snippet,
        other => other.to_string(),
    }
}
```

After:

<!-- tested-example: migration-rust-invalid-command-after -->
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

#### Rename an executable action keyed `phony`

v0.1.0 rejects an executable action keyed `phony` with
`NinjaGenError::InvalidActionId`. Ninja registers its built-in `phony` rule
before reading the manifest, so the generated `rule phony` was a duplicate
declaration that Ninja refused. A dependency-only action keyed `phony` remains
valid because it emits no rule and its edges use the built-in one.

Before, with the current field set and the old key:

<!-- tested-example: migration-rust-action-key-before -->
```rust,no_run
use netsuke::ast::{CommandIsolation, Recipe};
use netsuke::ir::{Action, BuildGraph};

let mut graph = BuildGraph::default();
let action = Action {
    recipe: Recipe::Command {
        command: "touch out".into(),
        isolation: CommandIsolation::Shared,
    },
    description: None,
    depfile: None,
    deps_format: None,
    pool: None,
    restat: false,
    names_hidden_output: false,
};

graph.actions.insert("phony".into(), action);
```

After, rename both the action key and every referencing edge:

<!-- tested-example: migration-rust-action-key-after -->
```rust,no_run
use netsuke::ast::{CommandIsolation, Recipe};
use netsuke::ir::{Action, BuildGraph};

let mut graph = BuildGraph::default();
let action = Action {
    recipe: Recipe::Command {
        command: "touch out".into(),
        isolation: CommandIsolation::Shared,
    },
    description: None,
    depfile: None,
    deps_format: None,
    pool: None,
    restat: false,
    names_hidden_output: false,
};

graph.actions.insert("build-phony".into(), action);
// Every BuildEdge that used action_id "phony" now uses "build-phony".
```

Manifest lowering generates SHA-256 action keys, so manifests are unaffected.
See [Build a graph directly](users-guide.md#build-a-graph-directly).

### Policy enum parsing

The public policy enums no longer implement `clap::ValueEnum`. This removes the
Clap parsing dependency from the domain configuration schema. Rust callers that
parse `ColourPolicy`, `ProgressPolicy`, `EmojiPolicy`, or `AccessibilityPolicy`
should use `str::parse` or `FromStr`; accepted spellings remain
case-insensitive and are listed in the users' guide's
[policy values and parsing](users-guide.md#policy-values-and-parsing) section.
Clap-specific validation and help metadata remain an internal CLI concern.

### Rust API: resolve a display plan

Rust callers of the output API must migrate:

- `netsuke::output_prefs::resolve_from_theme` is removed. Use
  `resolve_from_signals` with captured `EnvSignals`, or the existing `resolve`
  and `resolve_with` when the caller holds an environment seam.
  `resolve_from_signals` takes the reduced signals directly so captured facts
  are not turned back into environment strings and reduced a second time.
  `resolve_from_theme_with` remains available for callers that hold a theme
  preference and an environment reader rather than captured signals.
- `netsuke::display_plan` is new. `resolve_display_plan` is a `const fn` over
  `DisplayPolicies` and `TerminalFacts` that returns the whole `DisplayPlan`,
  so a caller can make every presentation decision once instead of re-deriving
  it per adapter.
- `netsuke::output_mode::resolve` is removed, because it read the environment
  itself and so could not take part in the single resolution above. Capture
  `EnvSignals::read` with the caller's own environment seam and pass it to
  `EnvSignals::resolve_output_mode`, or use `resolve_with`, which keeps its
  signature and now delegates to those two steps.
- `netsuke::runner::run` and `run_with_ninja_program` take a `DisplayPlan` in
  place of the `OutputPrefs` they used to accept. Pass the plan the caller has
  already resolved; the runner reads the reporter, progress, and colour
  decisions from it rather than re-deriving them.
- `netsuke::cli::parse_with_localizer_from` takes a third argument, the Clap
  `ColorChoice` for help and version output. `netsuke::cli::ColorChoice` is
  re-exported so a caller need not depend on Clap directly.
- `Cli::display_policies` is new, and `AccessibilityPolicy::explicit_override`,
  `EmojiPolicy::unicode_override` and `ProgressPolicy::is_enabled` expose the
  policy values a caller needs to build `DisplayPolicies` by hand.

### Resolve build-graph outputs through the accessors

The intermediate build graph now owns each logical build edge once, however
many outputs it declares, and indexes every output alias, explicit and
implicit, to a stable `EdgeId`. The public `BuildGraph::targets` map, which
held one cloned edge per output, is gone. Rust callers of this unstable API
should use:

- `BuildGraph::edges` to iterate each logical edge exactly once;
- `BuildGraph::output_paths` to iterate every output alias, explicit and
  implicit;
- `BuildGraph::target_for_output` to fetch an output together with its edge;
- `BuildGraph::edge_id_for_output` to obtain the edge's stable identity.

Code should count logical edges with `edge_count()`. Note that `output_paths()`
and `output_count()` also include implicit outputs, which the old `targets` map
never held. Code that needs only the declared explicit outputs, as the old map
provided, should iterate `edges()` and read each edge's `explicit_outputs`.
Manifests, generated Ninja files, and graph exports are unaffected.

### Bind the interpreter through the Rust API

v0.1.x closes the same search-path hazard for embedders. The library entry
points `generate`, `generate_into`, `generate_with_shell`, and
`generate_bundle` resolve the platform default before rendering. On Windows
they bind `<System>\WindowsPowerShell\v1.0\powershell.exe` for PowerShell
recipes through the known-folder locator; for Bash, and on every other
platform, they bind nothing. Rendering a recipe that needs an unbound
interpreter returns `NinjaGenError::InterpreterBindingRequired`, while a
dependency-only graph still renders because it has no command.

Call `generate_with_interpreter` or `generate_bundle_with_interpreter` to
supply a binding. Construct the `InterpreterExecutable` with
`InterpreterExecutable::from_absolute_path`, which rejects a relative path and
a path containing a NUL byte. Recipe rendering is a pure function of the graph,
shell, and binding, so the trust decision belongs to the embedder: no
Authenticode signature is checked, and a file replaced at the bound path
between resolution and launch is still executed. Ninja launches whatever file
occupies the bound path at execution time, so the embedder must choose a
location it controls.

### Rust API: pass an explicit child environment

This is an opt-in addition. Construct a `CommandEnv`, name the variables to
add, and pass it through the request forms:

- `run_ninja_with` runs a build described by a `NinjaBuildRequest`;
- `run_ninja_tool_with` runs `ninja -t <tool>` described by a
  `NinjaToolRequest`.

Overrides are additive: variables not named are inherited. The injected `PATH`
governs what commands the Ninja child can see. Relative program names remain
valid and resolve through that child `PATH`; supply an absolute or otherwise
resolved `program` only when executable selection must stay isolated from the
injected `PATH`.

Both request types borrow their fields, so one `CommandEnv` and one
`NinjaProcessOptions` can serve several invocations. Direct request callers now
pass `options: &options` in place of `cli: &cli`.
`NinjaProcessOptions::working_dir` is `Option<Utf8PathBuf>`. Non-UTF-8 `--file`
and `--directory` values fail during CLI parsing. Configuration-file and
`NETSUKE_FILE` manifest values fail at their configuration or environment
boundary before runner setup. Worked examples live in the developers' guide's
[Ninja invocation with an explicit environment](developers-guide.md#ninja-invocation-with-an-explicit-environment)
section.

Ninja subprocess spans and warn events carry two bounded fields,
`env_override_count` and `path_overridden`, so environment-caused failures are
diagnosable from logs. Variable names and values are never recorded;
`CommandEnv`'s `Debug` output is redacted to counts in the same way, under the
field name `override_count`.

### Rust API: cached configuration discovery

Callers of the unstable Rust configuration API must update to the cached
configuration discovery flow. `ConfigEnvProvider` is the public environment
seam, and `ConfigStdEnvProvider` supplies process-backed access for production
callers. Deterministic tests and other adapters can implement
`ConfigEnvProvider` without mutating the process environment. This is a
breaking change without a deprecation period or stable compatibility guarantee.

Published beta2 already provides `merge_with_cached_file_layers`, which remains
the entry point. Callers that need the merge events use
`merge_with_cached_file_layers_with_observer` with a `CachedMergeInput`; that
form arrived in beta3.

For the normal flow:

1. Call `resolve_json_and_layers_outcome_with_env` with a
   `ConfigEnvProvider`.
2. Call `emit_diagnostics()` after tracing is configured, then call
   `into_layers()` on the returned `DiscoveryOutcome`.
3. Pass the resulting `DiscoveredLayers` to
   `merge_with_cached_file_layers` with the same environment provider.

`DiscoveryOutcome` owns the deferred diagnostics until `emit_diagnostics()` and
the discovered layers until `into_layers()`.

Reusing the same discovered layers avoids a second configuration-file discovery
and loading pass. `merge_with_config` and `merge_with_config_and_env` remain
standalone alternatives: each discovers and merges configuration in one call,
so neither reuses an earlier discovery.

## For repositories that call Netsuke's release workflows

Skip this part unless the repository's workflows call Netsuke's `release.yml`,
`build-and-package.yml`, or the `upload-declared-assets` action, or publish
Netsuke releases. Nothing in this section affects the `netsuke` command, a
`Netsukefile`, or the Rust API.

A caller has two things to do: pass `publish: true` when a reusable call should
publish, and pass a full lowercase 40-character `commit` when calling the
upload action or `build-and-package.yml` directly. The rest of this part
explains the checks behind those two rules.

### Release packaging validates its candidate offline

The release workflow no longer uploads a packaged crate before checking it. The
`package-crate` job's action validates the retained candidate offline: the
package identity, the single recorded `.crate`, its SHA-256 digest, and the
`Cargo.toml` at the archive's `<package>-<version>` root must all agree with
the run. A pull-request dry run is checked as a rehearsal and must record no
release tag; a publishing run supplies the tag, and the identity must record
exactly that tag. The step never contacts the registry.

Manifests, local builds, and the crate's published contents are unchanged. Only
the release workflow runs this check, and it needs no new input. The users'
guide section
[Choose whether a reusable release call publishes](users-guide.md#choose-whether-a-reusable-release-call-publishes)
states the candidate contract and the recovery path for an interrupted
publication.

### Release uploads only the assets this run declared

The publishing lane now hands the downloaded tree to
`./.github/actions/upload-declared-assets` rather than uploading everything it
found. The action binds every producer record to the candidate commit and the
workflow run, assembles the declaration from the staging configuration and
those records, and refuses before any release asset is transferred when a
record belongs to another commit or run, a configured target is missing or
claimed twice, or a staged file that carries a release suffix is not one of the
declared names. The job does reach the release API earlier than that: the draft
release is checked for, and created when absent, before the download. A refusal
therefore stops a release asset from being sent, not the job's first request.

Release-shaped files are named by suffix, and a suffix describes a file rather
than its origin, so the count and suffix checks narrow what can reach the
upload; they do not prove where those bytes came from. Each package _is_ also
checked against where the download put it: the action records the target
subtree each published package was found in, and a record claiming a package a
sibling's subtree staged is refused. That is an observation of the tree the run
has, not proof of who built the file. The producer records are what bind the
bytes to a commit.

Two consequences matter to anyone re-running a release:

- An attached asset GitHub already reports with the recorded digest is skipped.
  An attached asset with different bytes stops the run, and the uploader never
  replaces an existing asset, so a re-run cannot swap a release's bytes for a
  second build's.
- The declaration and both digest records are retained as a
  `declared-assets-<job>-<attempt>` workflow artefact before the transfer, so a
  refusal later in the run does not cost the operator the evidence of what was
  declared. Two later jobs read them: the `verify-release-inventory` job
  downloads what the release holds and compares it with those records, so a
  release whose downloaded bytes differ from the staged ones stops the run, and
  the finalizer un-drafts the release only when every declared asset already
  holds its recorded digest and the release carries no attachment the record
  never declared. Comparing the downloads with the record witnesses the bytes
  the publisher staged; it does not prove those bytes came from the intended
  build, as the [developers' guide](developers-guide.md) explains. Those checks
  narrow the gap between the verified snapshot and the published release
  without closing it, because an asset can still change between the finalizer's
  own reconciliation and its edit. The finalizer's check governs the un-draft
  it performs: a release that is already public stays public whether or not
  those jobs run, so the guarantee is that the workflow never publishes an
  unverified draft, not that it verifies one it finds already published. Only a
  release the workflow creates is a draft; when the tag already has one, the
  job attaches to that release whether or not it is public. A missing or
  conflicting asset, or an attachment the record never declared, stops the run
  before it publishes the release; a rerun that finds one already public is
  refused rather than recorded as finalized.

Manifests, local builds, and the published contents are unchanged, and no new
release input was added: the dry run and the publishing lane keep using the same
`dry-run` output. The users' guide section
[Choose whether a reusable release call publishes](users-guide.md#choose-whether-a-reusable-release-call-publishes)
describes the upload policy and the
[developers' guide](developers-guide.md#release-publication) records the job
graph and the runbook.

**Breaking for direct callers of the action:** the action's `commit` input now
carries a binding requirement it did not have before. It must be the full,
lowercase 40-character hexadecimal commit the release publishes, matching the
`commit` every producer recorded; an abbreviated SHA, an uppercase spelling, a
tag, or a branch name is refused before any upload. A workflow that calls
`./.github/actions/upload-declared-assets` directly should forward
`release.yml`'s `metadata.candidate_commit` output rather than deriving the
value from the triggering ref, because only the metadata job applies the
spelling rule and publishes the validated name. Pull requests that call
`release.yml` itself are unaffected.

**Breaking for direct callers of `build-and-package.yml`:** the reusable
workflow gained the same required `commit` input. A caller must supply the
full, lowercase 40-character hexadecimal commit the release publishes; the
producer checks out that value, refuses to build when the checkout's `HEAD`
differs, and records it in the producer record the upload action binds against.
A caller that omits it is refused when the workflow is invoked, and one that
passes an abbreviated SHA, an uppercase spelling, a tag, or a branch name is
refused at the checkout check rather than building bytes it cannot attribute to
a commit.

### Reusable release calls must request publication

A reusable call to `release.yml` no longer publishes merely because a push
trigger reached it. The workflow decides publication from the caller's own
inputs: a caller that passes `dry-run: true` never publishes, even beside
`publish: true`, and a caller must pass `publish: true` to authorize the draft
release, its asset uploads, and the finalization that un-drafts it. An
unauthorized run still builds, packages, and stages its artefacts, and the
authorization step records the denial reason in its outputs.

**Required for reusable callers that publish:** add `publish: true` to the
caller job's `with:` block. A caller that relied on an inherited push trigger
to publish now stops at the draft release instead of filling and publishing it.
Callers that already passed `publish: true` need no change, and a direct
`v*.*.*` tag push of `.github/workflows/release.yml` keeps its previous
behaviour.

Callers that only rehearse are unaffected: `publish` defaults to `false`, and
`dry-run: true` still suppresses build diagnostic artefact uploads. Each run's
authorization decision also appears in the job summary and as a
`Release authorization` notice, with fixed fields and a bounded reason
category, so a caller can confirm what the run decided without reading the
step's outputs. The
[users' guide](users-guide.md#choose-whether-a-reusable-release-call-publishes)
states the rules, and
[ADR-0082](adrs/adr-0082-authorize-release-writes-from-the-callers-policy.md)
records the decision.

### Release publication requires packaging and enforced admission

A publishing run now requires the `package-crate` and
`release-admission-canaries` jobs to succeed before any job that writes starts.
The crates.io publisher, the release publisher, inventory verification, and
finalization each declare both, and each also requires the gate's enforcement
to be on, its outcome to be `success`, and its `candidate_commit` output to
name the run's own commit. Enforcement follows the run's mode, so a
pull-request dry run observes rather than enforces and its rehearsal lane keeps
running after a failed package or a refused admission.

The gate refuses with `error_category=missing_evidence` while the run has no
`release-admission-evidence` manifest, or while the manifest lacks a required
result. Attribution is checked after identity and results. A manifest that
passes those checks is refused with `error_category=untrusted_evidence` when
its bytes do not hash to the digest the producer job published. The workflow
enables producer trust and admits fresh, successful evidence that also passes
identity and digest verification. The `release-admission-evidence` job writes
the manifest after the downstream canary jobs conclude, including skipped ones,
and records a canary whose provenance record is missing, or carries no
completion time, as that canary's failure. A produced manifest is therefore not
proof that every canary ran: a canary counts as successful only when its job
succeeded and its provenance record names this candidate and reports a pass.
Each canary result keeps the time its run completed, so a rerun cannot present
an old result as fresh. Both refusals are deliberate: the path that published
without evidence is closed, and a same-run document that the producer did not
write is refused. A caller of the reusable `release.yml` needs no new input,
because the producer runs inside the workflow. Every write job skips when
admission fails. The admission job also runs the gate from this repository's
own workflow commit, so a calling workflow cannot supply an older or modified
gate that reports a more favourable decision. The manifest includes the
`history_scan` result from the candidate's full-history scan and the
`release_candidate` result from candidate packaging and offline validation.
Publication requires a successful enforcing admission for the tagged commit.

See
[Choose whether a reusable release call publishes](users-guide.md#choose-whether-a-reusable-release-call-publishes)
for the caller-visible rules and the conditions the manifest must satisfy.

## What does not need to change

- A manifest that already declares `netsuke_version: "1.0.0"` and uses none of
  the constructs listed in this guide needs no edit.
- `console`, `dependency_order`, `command_isolation`, `description`, the
  `env()` allow and block lists, and `[[shells]]` are all opt-in. Leaving them
  out keeps the earlier behaviour.
- Scalar `command:` recipes and existing command lists keep their meaning.
- `netsuke build`, `clean`, `generate`, and `graph` keep their command lines.
- For Rust callers, the convenience wrappers `run_ninja` and `run_ninja_tool`
  still inherit the calling process's environment, and
  `VerboseTimingReporter::new` still writes timing summaries to stderr.

## Migration checklist

Work through the group that describes the applicable reader category. Each item
links to its section.

### Everyone

- [ ] Declare `netsuke_version: "1.0.0"` in every manifest. See
  [Declare the manifest schema version](#declare-the-manifest-schema-version).
- [ ] Regenerate any stored `netsuke generate` plan that is still executed. See
  [Expect phony and always work to run](#expect-phony-and-always-work-to-run).
- [ ] Run `netsuke build` once and look up any failure under
  [Common errors and fixes](#common-errors-and-fixes).

### Manifest authors

- [ ] In `script:` recipes, replace `$in` and `$out` path substitution with
  `{{ ins }}` and `{{ outs }}`. See
  [Replace script `$in` and `$out` path substitution](#replace-script-in-and-out-path-substitution).
- [ ] Remove any cycle through `sources`, `deps`, or `order_only_deps`. See
  [Remove order-only dependency cycles](#remove-order-only-dependency-cycles).
- [ ] Move markers out of `$'…'` strings and rejected backtick nesting, and
  remove a backslash directly before a marker. Three sections cover these:
  - [Remove markers from Bash ANSI-C strings](#remove-markers-from-bash-ansi-c-strings)
  - [Backtick substitutions restore their owning region](#backtick-substitutions-restore-their-owning-region)
  - [Remove a backslash before a path marker](#remove-a-backslash-before-a-path-marker)
- [ ] Rewrite heredoc delimiters and boundaries Netsuke rejects. See
  [Update heredoc delimiters Netsuke cannot model](#update-heredoc-delimiters-netsuke-cannot-model)
  and
  [Update heredoc boundaries Netsuke cannot place](#update-heredoc-boundaries-netsuke-cannot-place).
- [ ] Separate a `)` that closes a substitution from a following `#`. See
  [Separate a substitution closer and a following `#`](#separate-a-substitution-closer-and-a-following-).
- [ ] Rename files matched by `glob()` whose names contain whitespace, commas,
  or shell punctuation. See
  [Check filenames used by manifest `glob()`](#check-filenames-used-by-manifest-glob).
- [ ] Move any `contents`, `linecount`, `hash`, or `digest` read that leaves the
  workspace into it. See
  [File-reading filters are bounded and confined to the workspace](#file-reading-filters-are-bounded-and-confined-to-the-workspace).
- [ ] Move any declared path out of `.netsuke/phony`, `.netsuke/dyndep`, and
  `.netsuke/serial`. See
  [Expect phony and always work to run](#expect-phony-and-always-work-to-run)
  and
  [Opting into serial dependency ordering](#opting-into-serial-dependency-ordering).
- [ ] If a manifest relies on finding a tool in the workspace when `PATH` is
  empty, set `cwd_mode='workspace-recursive'` on its `which()` or
  `command_available()` call. See
  [Opt into recursive workspace executable discovery](#opt-into-recursive-workspace-executable-discovery).
- [ ] Use UTF-8 manifest and working-directory paths. See
  [Use UTF-8 manifest and working-directory paths](#use-utf-8-manifest-and-working-directory-paths).
- [ ] Before opting into `console`, use Ninja 1.5 or later.

### Windows users

- [ ] Port POSIX recipe syntax to PowerShell, or set
  `NETSUKE_WINDOWS_SHELL=bash`. See
  [Windows legacy recipe interpreter](#windows-legacy-recipe-interpreter).
- [ ] Close every shared PowerShell command-list entry. See
  [Close every shared PowerShell command-list entry](#close-every-shared-powershell-command-list-entry).
- [ ] Remove the old `PATH` entry after upgrading from the beta4 MSI; uninstall
  a beta2 or beta3 MSI by hand first. See
  [Install Windows MSIs under the native program files directory](#install-windows-msis-under-the-native-program-files-directory).

### Operators

- [ ] Copy any restriction that lives only in system configuration into user
  configuration. See
  [Review automatic configuration precedence](#review-automatic-configuration-precedence).
- [ ] Grant redirect destinations explicitly, and trust a project's fetch
  policy only deliberately. See
  [Review the project fetch-policy boundary](#review-the-project-fetch-policy-boundary).
- [ ] Write project `env_block_var` and `fetch_block_host` values as arrays.
  See [Write project blocklists as arrays](#write-project-blocklists-as-arrays).
- [ ] Flatten any `extends` chain longer than 64 files. See
  [Bound `extends` chains](#bound-extends-chains).
- [ ] Replace indexed `NETSUKE_<KEY>__0` list variables with a scalar or a JSON
  array. See
  [Environment and configuration value spellings](#environment-and-configuration-value-spellings).
- [ ] If `[[shells]]` is declared, place it in system or user configuration,
  not a project file. See
  [Configure shell definitions](#configure-shell-definitions).

### Scripts that parse Netsuke output

- [ ] If a script parses `netsuke` stdout, tolerate a line beginning
  `netsuke: warning: failed to forward child stderr`.
- [ ] If automation parses `netsuke` errors, match
  `netsuke::runner::ninja_spawn_failed` and `netsuke::runner::ninja_failed`
  rather than the old summary text.
- [ ] If a script parses human-readable stderr, tolerate the additional cause
  lines.
- [ ] If a script relies on an empty `NO_COLOR` to suppress colour, give it a
  non-empty value.

### Source builds

- [ ] Install the pinned Rust toolchain before building from a checkout.
- [ ] On Linux, install the pinned linker before the first source build.

### Callers of the Rust API

- [ ] Add `console` to `Target` literals, and `description` when coming from
  beta2.
- [ ] Add `output_visibility` and `progress_label` to `BuildEdge` literals.
- [ ] Add `isolation: CommandIsolation::Shared` to `Recipe::Command` literals
  and exhaustive patterns.
- [ ] Move console scheduling that relied on `Action.pool` onto
  `BuildEdge::output_visibility`.
- [ ] Add arms, or a wildcard arm, for the new `NinjaGenError`, `IrGenError`,
  and `RunnerError` variants.
- [ ] Bind `reason` instead of the removed `snippet` field in matches on
  `IrGenError::InvalidCommand`.
- [ ] Read build-graph outputs through the accessors instead of
  `BuildGraph::targets`, and rename any executable action keyed `phony`.
- [ ] Pass `&Utf8Path` to the convenience wrappers, and `options: &options` in
  request literals.
- [ ] Pass a `DisplayPlan` to `runner::run` in place of `OutputPrefs`.

### Release-workflow callers

- [ ] If a reusable call publishes the release, pass `publish: true`; a dry run
  or an omitted `publish` never publishes.
- [ ] If a workflow calls `upload-declared-assets` or `build-and-package.yml`
  directly, pass a full lowercase 40-character `commit`.

## Common errors and fixes

Messages are shown in the default `en-US` locale. Text in angle brackets varies.

- **Error:** `The manifest must declare 'netsuke_version'.`
  - **Fix:** Add `netsuke_version: "1.0.0"` at the top of the manifest. See
    [Declare the manifest schema version](#declare-the-manifest-schema-version).
- **Error:** `<manifest> declares manifest schema <declared>, but this Netsuke
  supports schema 1.0.`
  - **Fix:** Change the declaration to `"1.0.0"`. It names the manifest
    schema, not the Netsuke release.
- **Error:** `Circular dependency detected`
  - **Fix:** Remove the cycle; order-only dependencies now count. See
    [Remove order-only dependency cycles](#remove-order-only-dependency-cycles).
- **Error:** `Invalid command interpolation: escape sequence before a recipe
  marker.`
  - **Fix:** Remove the backslash before `{{ ins }}` or `{{ outs }}`, or
    double it. See
    [Remove a backslash before a path marker](#remove-a-backslash-before-a-path-marker).
- **Error:** `Invalid command interpolation: recipe marker inside a protected
  shell region.` or `Invalid command interpolation: escape-bearing ANSI-C
  quote.`
  - **Fix:** Move the marker outside the `$'…'` string, or rewrite the string
    without a backslash. See
    [Remove markers from Bash ANSI-C strings](#remove-markers-from-bash-ansi-c-strings).
- **Error:** `Invalid command interpolation: unmatched backtick.`
  - **Fix:** Close the backtick substitution, or move the marker out of it. See
    [Backtick substitutions restore their owning region](#backtick-substitutions-restore-their-owning-region).
- **Error:** `Windows legacy recipes selected Bash, but PATH contains no
  bash.exe`
  - **Fix:** Install Git for Windows or MSYS2 and add its Bash directory to
    `PATH`, or unset `NETSUKE_WINDOWS_SHELL` to use PowerShell. See
    [Windows legacy recipe interpreter](#windows-legacy-recipe-interpreter).
- **Error:** `Manifest path '<path>' is not valid UTF-8.` or `Working directory
  path '<path>' is not valid UTF-8.`
  - **Fix:** Rename the file or directory. See
    [Use UTF-8 manifest and working-directory paths](#use-utf-8-manifest-and-working-directory-paths).
- **Error:** `Redirect URL '<url>' is disallowed: <details>.`
  - **Fix:** Allow the redirect destination in operator configuration. See
    [Revalidate every redirected fetch](#revalidate-every-redirected-fetch).
- **Error:** `Redirect limit of 5 exceeded while fetching '<url>'.`
  - **Fix:** Fetch the final URL directly.
- **Error:** `The generated dyndep path <path> is a symbolic link, junction, or
  not a directory; replace it with a real directory.`
  - **Fix:** Replace the link with a real directory. See
    [Refuse an aliased generated-state directory](#refuse-an-aliased-generated-state-directory).
- **Error:** a message beginning `Validation failed for 'env_block_var':` or
  `Validation failed for 'fetch_block_host':`. The rest names the rejected
  shape, for example `invalid type: null, expected a sequence`.
  - **Fix:** Replace the project value with an array. Use `[]` only when the
    project adds no entry; an empty array removes no operator restriction. See
    [Write project blocklists as arrays](#write-project-blocklists-as-arrays).
- **Error:** `Dependency-only entries cannot select the console pool.`
  - **Fix:** Remove `console: true` from any dependency-only target.
- **Error:** `Build edge 'build/stamp' cannot select the console pool because its
  action is dependency-only.`
  - **Fix:** Enable console scheduling only on an executable action or target.
- **Error code:** `netsuke::runner::ninja_spawn_failed`
  - **Fix:** Install Ninja, or set `NETSUKE_NINJA` to its path. See
    [Read the new Ninja failure diagnostics](#read-the-new-ninja-failure-diagnostics).
- **Rust API error (`Action.pool`):**
  `Build edge 'build/stamp' selects the console pool but its action requests
  custom pool 'compile'.`
  - **Fix:** For Rust callers, remove the conflicting `Action.pool` value or
    set it to `console` when that edge should use the console pool.
