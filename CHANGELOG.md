# Changelog

## Unreleased

- **Breaking:** reject a manifest macro whose `signature` or `body` closes its
  own declaration, and charge macro registration, including for unused macros,
  to the manifest fuel and rendered-byte budgets. See the
  [migration guide](docs/v0-2-0-migration-guide.md#2-keep-macro-fields-inside-their-declaration)
  ([#1005](https://github.com/leynos/netsuke/issues/1005)).

## [0.1.0]

### Added

- Add `netsuke check`, a semantic linter for Netsukefiles, behind the
  off-by-default `lint` Cargo feature. Default release binaries do not include
  it; it is planned to become standard in v0.2.0. The linter analyses the
  authored source, expanded manifest, and lowered build graph. Its rules cover
  stale escaping workarounds, non-portable shell constructs, dependency shapes
  that defeat change detection, unused declarations, and lint directives.
  Configure severity with `--fail-on` and `--rule`, inspect guidance with
  `--explain`, and suppress findings only with rule-naming comments that give a
  reason ([#592](https://github.com/leynos/netsuke/issues/592)).
- Add opt-in console scheduling for action and target edges with
  `console: true`. Existing manifests retain buffered output unless they select
  the console pool. Add `dependency_order: serial` for fail-fast ordering of
  direct dependencies, and `command_isolation: isolated` to run each
  command-list entry from the action's initial state. See the
  [migration guide](docs/v0-1-0-migration-guide.md) for compatibility details.
- Export dependency edges and raw recipes with
  `netsuke --json help targets --edges`, a versioned graph representation
  described in the
  [users' guide](docs/users-guide.md#export-dependency-edges-and-raw-recipes).
- Ship the generated PowerShell module, MAML help, about topic, and native
  completion with both x64 and Arm64 MSIs. Debian, RPM, and macOS packages
  install Bash, Zsh, and Fish completions alongside the binary and manual page.
  Standalone archives include completion scripts for Bash, Elvish, Fish,
  PowerShell, and Zsh; `cargo binstall` installs the binary, with the archive
  available for users who also need completion scripts. See the
  [installation guide](docs/users-guide.md#install-netsuke).

- Allow operators to declare additional structured-command shells in system or
  user configuration with a `[[shells]]` registry whose `name`, `executable`,
  and fixed `args` are validated as they are read, and whose layers concatenate
  in merge order without replacing entries. A project file, a file selected with
  `--config` or `NETSUKE_CONFIG`, and the environment each reject the key
  before a manifest is compiled. See the
  [users' guide](docs/users-guide.md#configure-shell-definitions)
  ([#593](https://github.com/leynos/netsuke/issues/593))
- Add the public `InterpreterExecutable` binding, its
  `InterpreterExecutableError` rejection, `generate_with_interpreter`, and
  `generate_bundle_with_interpreter`, so embedders can render Windows recipes
  against a trusted absolute interpreter. `NinjaGenError` gains
  `InterpreterBindingRequired` and `PowerShellParentCommandLineTooLong`
  ([#980](https://github.com/leynos/netsuke/issues/980))

### Changed

- Allow dependency-only actions and targets to omit a shell no-op recipe. They
  lower to a native Ninja `phony` node and preserve their dependency behaviour.
- Add the `cwd_mode` label to the `which` resolver counters, allowing telemetry
  consumers to distinguish the selected executable-search mode.
- Reject an executable action whose key is `phony` with a localized
  `NinjaGenError::InvalidActionId` instead of emitting `rule phony`, which
  Ninja 1.11.1 rejects as a duplicate of the built-in rule that
  `State::State()` registers. A dependency-only action keyed `phony` stays
  accepted because it emits no rule and its edges use the built-in one
  ([#1252](https://github.com/leynos/netsuke/issues/1252))
- Localize all 19 bounded interpolation and POSIX heredoc rejection causes
  through Fluent. The active locale now controls the displayed cause in human
  and JSON diagnostics, while `IrGenError::InvalidCommand.reason` retains its
  static English description and the rejected command remains absent from the
  message ([#1178](https://github.com/leynos/netsuke/issues/1178)).
- Render the cause of graph, interpolation, and Ninja-generation failures in
  default human-readable output. A failure with no selected `miette` diagnostic
  now prints its ordinary `anyhow` causes beneath the context line,
  deduplicated against that line and against consecutive repeats, so the
  default output discloses the same messages JSON mode reports in `causes`.
  Interpolation rejections name the failed syntax, such as
  `unmatched backtick`, instead of quoting the recipe, whose rendered text may
  already contain a value resolved from the environment. Diagnostic selection,
  context-line suppression, circular-dependency rendering, and JSON output are
  unchanged ([#1145](https://github.com/leynos/netsuke/issues/1145)).
- **Breaking:** `IrGenError::InvalidCommand` replaces its `snippet` field with a
  bounded `reason`, so a rejection can name the failed syntax without quoting a
  command that may contain a permitted `env()` value
  ([#1145](https://github.com/leynos/netsuke/issues/1145)).
- **Breaking:** `generate` now resolves the Windows Bash compatibility runtime
  and writes its absolute path. When no `bash.exe` is available it fails with a
  missing-runtime diagnostic and writes no plan, instead of emitting the bare
  name for later `PATH` resolution. Library callers rendering Bash commands on
  any platform, or PowerShell commands on non-Windows platforms, must supply a
  binding or receive `NinjaGenError::InterpreterBindingRequired`; on Windows
  the library `generate` entry points resolve the trusted PowerShell binding
  themselves ([#980](https://github.com/leynos/netsuke/issues/980)).
- **Breaking:** confine the `contents`, `linecount`, `hash`, and `digest`
  filters to the configured workspace. Relative paths now resolve beneath the
  workspace root instead of the process working directory, absolute paths are
  accepted only when they lie inside it, a `..` path escape or a link in an
  intermediate component that leads outside is refused before the file is
  opened, and an intermediate link is followed only when its target is written
  as a relative path
  ([#968](https://github.com/leynos/netsuke/issues/968), [#648](https://github.com/leynos/netsuke/issues/648))
- Bump `ortho_config` from 0.9.0 to 0.10.0 in the library, build-dependency,
  and build-slice fixture manifests, and `cargo-orthohelp` from 0.9.1 to 0.10.0
  in the release workflow. Release help now emits OrthoConfig documentation IR
  2.0, and the metadata adapter keeps publishing the switch spelling Netsuke's
  parser actually accepts
  ([#951](https://github.com/leynos/netsuke/issues/951), [#779](https://github.com/leynos/netsuke/issues/779))
- Bump `ortho_config` from 0.10.0 to 0.12.0 in the library, build-dependency,
  and build-slice fixture manifests, and `cargo-orthohelp` from 0.10.0 to
  0.12.0 in the release workflow. The release-help metadata adapter names the
  new optional `renderer`, `output` and `profile_field` documentation fields as
  undeclared, so generated release help is unchanged. Configuration precedence,
  file discovery, localization and exit-status contracts are unaffected:
  Netsuke composes its own layers, owns explicit configuration selection, and
  builds its environment layer without `CsvEnv`, so the v0.11.0 and v0.12.0
  behavioural corrections do not apply and are pinned by regression tests. One
  upstream bound is user-visible: a single `extends` chain may now name at most
  64 files, counting the file that starts it, and a longer chain fails with a
  diagnostic naming the limit instead of loading unboundedly. An explicitly
  selected chain, or a project or user configuration chain, fails the load. A
  chain reached only through automatic discovery is not fatal by itself: when
  no candidate loads, discovery reports the first retained failure, which may
  belong to a different candidate. The v0.11.0 and v0.12.0 migration guides are
  vendored under `docs/`
  ([#1238](https://github.com/leynos/netsuke/issues/1238))
- **Breaking:** reject dependency cycles through `sources`, `deps`, or
  `order_only_deps` during whole-manifest IR validation, including cycles in
  targets not requested by Ninja. The crate-private `missing_dependencies`
  report also includes unresolved order-only paths
  ([ADR-0068](docs/adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md)).
- **Breaking:** reject a `{{ ins }}` or `{{ outs }}` marker that directly
  follows an unpaired backslash in POSIX and Bash `command:`, `script:`, and
  heredoc-delimiter text. The retained backslash would escape the first
  character of the substituted path, so a path beginning with `"` could close a
  double-quoted string and inject shell syntax. Write `\\{{ outs }}` for a
  literal backslash, or place the marker inside single quotes
  ([#984](https://github.com/leynos/netsuke/issues/984))
- **Breaking:** reject POSIX and Bash heredoc delimiters or boundaries whose
  shell structure Netsuke cannot safely model. A heredoc body begins after the
  unquoted newline that ends its declaring command line. Quote delimiter text
  where necessary. The scanner also rejects ambiguous backtick nesting,
  misplaced `case` patterns, markers in Bash ANSI-C strings, and a substitution
  closer followed by a comment marker written as `)#`. See the
  [v0.1.0 migration guide](docs/v0-1-0-migration-guide.md) for affected forms
  and remedies.
- **Breaking:** require `netsuke_version` to declare a manifest schema this
  reader supports. The current reader accepts only `1.0.0`, and reports an
  actionable diagnostic before any template evaluation when the declaration is
  missing, malformed, or outside that range
  ([ADR-0075](docs/adrs/adr-0075-manifest-schema-versions-and-admission.md)).
- Accept `1` and `0` as well as `true` and `false` for the `NETSUKE_VERBOSE`,
  `NETSUKE_JSON`, `NETSUKE_FETCH_DEFAULT_DENY`,
  `NETSUKE_TRUST_PROJECT_FETCH_POLICY`, and `NETSUKE_NO_INPUT` environment
  variables, and accept display-policy values in any ASCII casing from
  configuration files and the environment. The early `NETSUKE_JSON` resolver
  and the full merge now accept the same set. `NETSUKE_NO_INPUT=0` parses as
  `false` and is then rejected by the no-input policy, so only `true` and `1`
  are usable. Indexed `__N` list variables remain unsupported
  ([#1147](https://github.com/leynos/netsuke/issues/1147), [ADR-0083](docs/adrs/adr-0083-accept-environment-boolean-digits-and-case-insensitive-policies.md)).
- Raise the `cap-std` and `cap-primitives` floor from 3.4.4 to 3.4.6, including
  the build-dependency copy of `cap-std`, and add `cap-fs-ext` 3.4.6 for its
  `OpenOptionsFollowExt` surface. The floor takes the manual-resolver sandbox
  fix for RUSTSEC-2026-0482
  ([#1009](https://github.com/leynos/netsuke/issues/1009)).
- **Breaking:** automatic configuration discovery now checks every user
  location before any system location. On Unix, with `XDG_CONFIG_HOME` unset,
  `$HOME/.netsuke.toml` and `$HOME/.config/netsuke/config.toml` now override
  `/etc/xdg` system configuration, so operators with both files must review
  their fetch and `env_allow_var` policy. A user file that exists but cannot be
  loaded, including a symbolic link whose target is missing, stops discovery
  instead of falling back to a system file. An empty or relative user location
  value is ignored rather than resolved against the working directory, as is a
  Windows drive-relative rooted value such as `\config`
  ([#986](https://github.com/leynos/netsuke/issues/986))
- Select the pinned `mold` through a repository-owned Cargo `linker` wrapper,
  so development builds keep the linker even when a caller exports its own
  `RUSTFLAGS`, as the mutation worker does. Release, packaging, coverage, and
  Kani opt out with `NETSUKE_PLATFORM_LINKER=1` and keep the platform linker
  ([#875](https://github.com/leynos/netsuke/issues/875))

### Security

- Preserve `script` bytes byte for byte through the `printf %b` transport, so a
  literal backslash sequence supplied through a placeholder, `env()`, or
  `shell_quote` cannot be reconstructed as shell syntax
  ([#967](https://github.com/leynos/netsuke/issues/967))
- Bind Windows recipe interpreters to a trusted absolute path. PowerShell
  recipes now invoke `<System>\WindowsPowerShell\v1.0\powershell.exe` resolved
  through the Known Folder API, in both the inline and response-file
  transports, so a workspace-controlled `powershell.exe` in the current
  directory or first on `PATH` is no longer selected and cannot run with the
  build process's authority (CWE-427)
  ([#980](https://github.com/leynos/netsuke/issues/980))
- Reject a comma in a filename matched by the Jinja `glob()` helper. PowerShell
  cmdlet argument parsing treats a bare comma as an array separator, so an
  accepted filename could introduce another argument into a trusted recipe; the
  portable unquoted-path allowlist now excludes the comma (CWE-88)
  ([#1017](https://github.com/leynos/netsuke/issues/1017))
- Refuse a symlink in the final component for the `contents`, `linecount`,
  `hash`, and `digest` filters on every host. The Unix open already passed
  `O_NOFOLLOW`, but `cap-std`'s component-at-a-time resolver decides from its
  logical `FollowSymlinks` policy, whose default is `Yes`, so on macOS and on
  Linux hosts without `openat2` the target was dereferenced and read despite
  `follow_symlinks: false`. Both the policy and the platform flag now refuse
  the link (CWE-59) ([#1009](https://github.com/leynos/netsuke/issues/1009))
- Validate a shared PowerShell command list as the single script PowerShell
  parses. An entry that leaves a quoted string, here-string, block comment, or
  `$()` substitution open, or that ends in a backtick escape, is now rejected
  instead of letting the next entry's path literal be reclassified as
  executable syntax. Comment openers are recognized only at an unescaped token
  boundary, so a backtick-escaped separator cannot turn a later `<#` into a
  comment that hides a marker; compact comments after static member access such
  as `[string]::Empty#` are tracked, and a completed block comment counts as
  whitespace (CWE-78) ([#993](https://github.com/leynos/netsuke/issues/993))
- **Breaking:** keep a `case` construct's pattern terminator from passing for
  the closer of a command substitution. The scanner now recognizes `case`
  behind a `time` option, a `coproc` name, or the opening `{` of a brace group,
  and fails closed on a `case` it cannot place while a later path marker
  depends on the substitution's quote context. A misplaced closer previously
  lowered a marker in the case arm for the enclosing context, which could place
  executable shell syntax inside the substitution body (CWE-78). The optional
  `(` Bash accepts before a pattern list is read as pattern syntax and starts
  the list, so a list whose first pattern is spelled `esac`, such as
  `case esac in (esac) …`, keeps its arm inside the substitution instead of
  ending it at the pattern. The raw-text check also rejects argument data that
  reads as a `case ... in` header, such as `grep case in file`, when a later
  marker follows the substitution; place the marker before that substitution,
  or pass the word through a variable so the substitution no longer contains
  the header ([#999](https://github.com/leynos/netsuke/issues/999))
- Bound the structural hashing `uniq` and `group_by` perform on
  manifest-authored values. A value that shares descendants can describe an
  exponential number of visits from a compact graph, so each call now validates
  its candidate keys with a walk that counts every occurrence, string and byte
  payload, and level of nesting, and refuses beyond 100,000 occurrences, depth
  128, or 8 MiB with a localized error naming the filter. Admitted keys keep
  `MiniJinja`'s equality and order, values the engine marks invalid are refused
  rather than hashed, and a `group_by` lookup is checked under the same limits
  (CWE-407) ([#983](https://github.com/leynos/netsuke/issues/983))

<!-- markdownlint-disable-next-line MD024 -->
### Fixed

- Classify named-rule delegation for `directory-dep-not-order-only` in one
  iterative pass, so a compact acyclic manifest whose rule branches share a
  subgraph no longer costs time exponential in its delegation depth. Completed
  rule classifications are reused, cycles terminate without recursion, and a
  work budget derived from the rule section reports and logs exhaustion while
  keeping the partial answer conservative
  ([#1023](https://github.com/leynos/netsuke/issues/1023))
- Run every action, and every target declaring `phony: true`, every time it is
  reached, even when a file or directory of the same name exists, and stop
  `netsuke clean` from removing that path. A phony executable edge now
  publishes its name as a native Ninja `phony` alias over a hidden output under
  `.netsuke/phony`; a non-phony `always: true` edge gains a shared, permanently
  dirty prerequisite, so its recipe re-runs while an output whose modification
  time is unchanged still prunes downstream work. An edge that sets both flags
  takes the phony lowering instead, where `restat` is suppressed and no
  downstream pruning follows. `netsuke build` clears a stray path left at that
  prerequisite's reserved name, so it cannot silently turn forcing off, and
  creates the parent directories of a phony edge's declared outputs, which
  Ninja no longer sees on the hidden statement
  ([#1144](https://github.com/leynos/netsuke/issues/1144), [ADR-0084](docs/adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md))
- Bound `flatten`'s recursive expansion: one manifest load shares a budget of
  1,000,000 item visits including containers and 100,000 retained leaves, and
  rejects nesting deeper than 128 levels, reporting a localized error that
  names the ceiling. The visit and leaf ceilings are shared by every call, so a
  template loop cannot multiply the work, and they apply to manifest discovery
  and full rendering alike, so a compact template graph with shared descendants
  cannot force an exponential expansion
  ([#973](https://github.com/leynos/netsuke/issues/973))
- Keep manifest entries in authoring key order when expansion removes `when` or
  `foreach`, so an unknown-field error in an entry with two or more unknown
  fields after the control key names the first unknown field as written rather
  than a later one ([#1055](https://github.com/leynos/netsuke/pull/1055))
- Bound `shell_join`'s intermediate allocation: the filter appends into one
  buffer under a fixed 1 MiB ceiling and rejects an over-limit join with
  `netsuke::jinja::shell::join_limit`, instead of materializing an encoded copy
  of every member and then the joined string
  ([#970](https://github.com/leynos/netsuke/issues/970))
- Install the x64 and Arm64 Windows MSIs under `C:\Program Files\netsuke`
  rather than `C:\Program Files (x86)\netsuke`, and migrate a v0.1.0-beta4
  installation out of the 32-bit directory on upgrade
  ([#1143](https://github.com/leynos/netsuke/issues/1143))
- Reject a `rule` selector naming several rules without first cloning and
  sorting the whole selector. The rejection now reports the eight lexically
  smallest supplied names, in ascending order, plus the number it omitted, so a
  reverse-ordered selector no longer costs a quadratic number of comparisons
  before the diagnostic is built
  ([#976](https://github.com/leynos/netsuke/issues/976))

## [0.1.0-beta4] - 2026-09-26

_If you are upgrading: see the
[v0.1.0 migration guide](docs/v0-1-0-migration-guide.md)._

<!-- markdownlint-disable-next-line MD024 -->
### Changed

- **Breaking:** make `which` and `command_available` search only `PATH` by
  default; manifests that intentionally resolve checkout executables must use
  `cwd_mode='workspace-recursive'`
  ([#646](https://github.com/leynos/netsuke/issues/646))
- **Breaking:** treat `$in` and `$out` in `script:` recipes as shell variables,
  as `command:` recipes already do; use `{{ ins }}` and `{{ outs }}` for
  Netsuke path substitution
  ([#737](https://github.com/leynos/netsuke/issues/737))
- **Breaking:** stop the primary project `.netsuke.toml` from widening the
  operator's fetch allowlists; `trust_project_fetch_policy` opts a checkout
  back in ([#644](https://github.com/leynos/netsuke/issues/644))
- **Breaking:** evaluate every fetch redirect destination against the network
  policy before requesting it, stop after five redirects, refuse redirect
  loops, and drop URL credentials when the origin changes
  ([#647](https://github.com/leynos/netsuke/issues/647))
- **Breaking:** read the `contents`, `linecount`, `hash`, and `digest` filters
  under an 8 MiB default budget, reject a symlink final component unless
  `follow_symlinks=true`, and reject FIFOs and devices
  ([#648](https://github.com/leynos/netsuke/issues/648))
- **Breaking:** store each logical build edge once, indexed by output alias to
  an `EdgeId`; `BuildGraph::targets` is no longer public, so Rust callers must
  resolve outputs through the graph accessors
  ([#652](https://github.com/leynos/netsuke/issues/652))
- **Breaking:** link checkout builds on Linux with `mold` through the committed
  `.cargo/config.toml`; install it with `make install-build-tools`, which
  replaces `install-dev-fast`, as `check-build-tools` replaces `dev-fast-check`
  ([#733](https://github.com/leynos/netsuke/issues/733))
- Move the unstable Rust API documentation and its code examples from the
  users' guide to the developers' guide, so the users' guide covers only the
  Netsukefile manifest and the command line
  ([#804](https://github.com/leynos/netsuke/pull/804))
- Stop logging rendered manifest values and the manifest syntax tree in verbose
  output; log bounded structural counts instead
  ([#649](https://github.com/leynos/netsuke/issues/649), [#657](https://github.com/leynos/netsuke/issues/657))
- Bump `serde-saphyr` from 0.0.6 to 1.2.0 and `ureq` from 2.12.1 to 3.4.0
  ([#450](https://github.com/leynos/netsuke/issues/450), [#438](https://github.com/leynos/netsuke/issues/438))
- Raise the declared MiniJinja baseline to 2.24.0, retaining the `fuel` and
  `loader` features. Its 100 MB string-repetition guard is independent of
  Netsuke's output budgets and does not resolve internal macro/capture buffering
  ([#719](https://github.com/leynos/netsuke/issues/719))
- Size the coverage timeout tiers against the doctest pass: a coverage step
  passing `doctests: 'true'` arms the cargo watchdog twice, so the watchdog's
  requirement gains a report-phase term and both coverage job ceilings rise
  from sixty to ninety minutes, while `[profile.ci]`'s `global-timeout` falls
  from fifteen to thirteen minutes
  ([#715](https://github.com/leynos/netsuke/issues/715))
- Record that runtime annotation introspection is unsupported for the workflow
  contract tests, and correct the `lint-workflow-scripts` comment, which
  claimed that loading a module catches an annotation naming a
  `TYPE_CHECKING`-only import; the claim held under 3.12, and under the 3.14
  baseline PEP 649 defers evaluation, so only resolving the annotation catches
  it
  ([#730](https://github.com/leynos/netsuke/issues/730), [ADR-0038](docs/adrs/adr-0038-runtime-annotation-introspection-in-workflow-contracts.md))
- Add the `shell_quote` and `shell_join` recipe-text filters, and the `compact`
  collection filter. `shell_quote` encodes one string as one shell word and
  `shell_join` encodes a sequence as a command line, each for a `dialect` of
  `sh` or `powershell` that defaults to the dialect implied by the active
  recipe shell. The documented `shell_escape` name is superseded rather than
  implemented, because it would quote for the wrong interpreter on Windows
  ([#593](https://github.com/leynos/netsuke/issues/593), [ADR-0041](docs/adrs/adr-0041-canonical-recipe-shell-quoting-surface.md))
- Add the `default=` keyword argument to the `env()` template function, leaving
  the existing missing-variable and invalid-UTF-8 diagnostics unchanged
  ([#593](https://github.com/leynos/netsuke/issues/593))
- Count `shell_quote` and `shell_join` dialect resolutions in the bounded
  `netsuke_manifest_shell_quote_dialect_total` counter, labelled by `dialect`
  and by whether the call site named the dialect or accepted the default, so
  the manifests whose generated text is not pinned to an encoding are measurable
  ([ADR-0041](docs/adrs/adr-0041-canonical-recipe-shell-quoting-surface.md))

<!-- markdownlint-disable-next-line MD024 -->
### Added

- Bound manifest evaluation with configurable instruction, rendered-output,
  template-source, `foreach`, and expansion budgets
  ([#651](https://github.com/leynos/netsuke/issues/651))
- Add optional exact-name allow and block lists for the manifest `env()` helper
  ([#666](https://github.com/leynos/netsuke/issues/666))
- Record bounded metrics for the release-admission canary
  ([#627](https://github.com/leynos/netsuke/issues/627))
- Report each Linux release binary's glibc floor in the release job summary
  ([#775](https://github.com/leynos/netsuke/issues/775))
- Document the command placeholder contract in the README
  ([#699](https://github.com/leynos/netsuke/issues/699))

<!-- markdownlint-disable-next-line MD024 -->
### Fixed

- Require an explicit recursive-workspace opt-in before an empty or unset
  `PATH` can resolve a checkout-controlled executable
  ([#646](https://github.com/leynos/netsuke/issues/646))
- Support beta-to-beta and beta-to-final Windows MSI replacement through WiX
  major-upgrade metadata ([#656](https://github.com/leynos/netsuke/issues/656))
- Terminate Ninja options before build targets, so a target name beginning
  with `-` cannot be read as a Ninja option
  ([#645](https://github.com/leynos/netsuke/issues/645))
- Bound Ninja status-line buffering, so a child stream without newlines cannot
  exhaust memory ([#650](https://github.com/leynos/netsuke/issues/650))
- Judge a Windows final path component from the handle that is read, closing
  a reparse-point race in the file filters
  ([#703](https://github.com/leynos/netsuke/issues/703))
- Keep annotated source excerpts out of JSON diagnostic `causes`
  ([#754](https://github.com/leynos/netsuke/issues/754))

## [0.1.0-beta3] - 2026-09-02

- Add injectable Ninja child environments, named Ninja request types, and
  target/action discovery through `description` and `netsuke help targets`.
- Add cached configuration discovery and opt-in serial dependency ordering.

- Use Windows PowerShell by default for legacy recipes, with an explicit Bash
  compatibility route, and require UTF-8 Ninja paths at their input boundary.
- Scope manifest-relative glob expansion to the pattern's literal directory
  prefix and distinguish Netsuke path markers from ordinary shell dollars.

## [0.1.0-beta2] - 2026-08-19

<!-- markdownlint-disable-next-line MD024 -->
### Added

- Add [docs/v0-1-0-migration-guide.md](docs/v0-1-0-migration-guide.md)
  signposting the child-environment API additions, and recording that every
  Rust API surface outside the Netsukefile format and the graph export is
  private in intent and unstable.
- Export `runner::CommandEnv` together with the `runner::NinjaBuildRequest` and
  `runner::NinjaToolRequest` bundles and the `runner::run_ninja_with` and
  `runner::run_ninja_tool_with` entry points, so an embedder can set the
  environment of the spawned Ninja process — `PATH` included — without mutating
  its own. Overrides are additive and `CommandEnv::inherit()` reproduces the
  existing behaviour, so `run_ninja` and `run_ninja_tool` keep their signatures
  and no embedder needs to change
  ([#490](https://github.com/leynos/netsuke/issues/490))
- Accept a non-empty ordered list of commands for a rule or target `command`
  recipe, executed as a single fail-fast `&&` shell chain, so the build stops
  at the first non-zero exit; an empty command list is rejected at parse time,
  and entries with multiple background jobs or unsupported `exec` structures
  are rejected during Ninja generation as `MultipleBackgroundJobs` or
  `UnsupportedCommandListExec`
  ([#550](https://github.com/leynos/netsuke/issues/550))

<!-- markdownlint-disable-next-line MD024 -->
### Changed

- Require UTF-8 build-file and working-directory paths for Ninja invocation,
  reporting a clear diagnostic when either path is not valid UTF-8
  ([#525](https://github.com/leynos/netsuke/issues/525))
- Move the `StringOrList` conversion helpers out of
  `src/ir/from_manifest_support.rs` and onto the type itself as `map_each`,
  `to_string_vec` and `as_single`, so the behaviour lives with the data it
  converts; `to_paths` stays at the manifest-to-IR boundary, since only
  lowering treats these manifest strings as filesystem paths
  ([#73](https://github.com/leynos/netsuke/issues/73))
- Reject manifest `vars` keys named `env` or `glob` at parse time, since
  MiniJinja shares one namespace for template functions and global variables
  and such a key would otherwise silently shadow the built-in helper; manifests
  that previously used either name as a variable now fail to parse
  ([#79](https://github.com/leynos/netsuke/issues/79))
- Open the capability used for glob metadata checks at the pattern's longest
  literal directory prefix rather than at the filesystem root or the working
  directory, so glob expansion holds only the authority its pattern can reach;
  a pattern whose literal prefix is missing or names something other than a
  directory now expands to no matches, and a match reached through a symbolic
  link — the match itself or an intermediate directory — that resolves outside
  that prefix or dangles is skipped rather than failing the expansion, though a
  cyclic symbolic link still fails the expansion; opening a symbolic-link
  prefix now fails, and glob tracing redacts caller-controlled path fields as
  `<redacted>` ([#173](https://github.com/leynos/netsuke/issues/173))

### Removed

- Remove `runner::BuildTargets::is_empty`, which had no callers anywhere in
  the workspace. Library consumers who need the same answer can call
  `BuildTargets::as_slice().is_empty()`
  ([#75](https://github.com/leynos/netsuke/issues/75))

<!-- markdownlint-disable-next-line MD024 -->
### Fixed

- Expand parent-relative glob patterns such as `glob('../shared/*.h')`; their
  matches previously reached the working-directory capability as `../…` and
  were rejected as sandbox escapes
  ([#173](https://github.com/leynos/netsuke/issues/173))

## [0.1.0-beta1] - 2026-08-05

<!-- markdownlint-disable-next-line MD024 -->
### Added

- Ship 33 further locale catalogues, so `--locale` now selects any of `ar`,
  `cs`, `cy`, `da`, `de`, `el`, `en-GB`, `en-US`, `es-419`, `es-ES`, `fa`, `fi`,
  `fr`, `gd`, `he`, `hi`, `hu`, `id`, `it`, `ja`, `ko`, `nb`, `nl`, `pl`,
  `pt-BR`, `pt-PT`, `ro`, `ru`, `sv`, `th`, `tr`, `uk`, `vi`, `zh-Hans` or
  `zh-Hant`, with `en-US` remaining the source and fallback locale
  ([#466](https://github.com/leynos/netsuke/issues/466))

<!-- markdownlint-disable-next-line MD024 -->
### Changed

- Select catalogues by exact locale tag with deliberate per-language fallback
  rules, so `es-419` and `es-ES`, `pt-BR` and `pt-PT`, and `zh-Hans` and
  `zh-Hant` stay distinct instead of collapsing onto one catalogue per language
  ([#466](https://github.com/leynos/netsuke/issues/466))
- Make `src/locale_catalogues.rs` the authoritative locale registry, read by
  the embedded catalogues, the build-time audit, the `rerun-if-changed`
  directives, packaging, and the tests; the build now fails if `Cargo.toml`'s
  `ortho_config` locale metadata drifts from it
  ([#466](https://github.com/leynos/netsuke/issues/466))
- Extend the build-time localization audit to every declared locale and to
  interpolation variables, so a message that drops or invents a `{ $variable }`
  fails the build ([#466](https://github.com/leynos/netsuke/issues/466))
- Route graph-view node registration through a borrow-returning
  `NodePathRegistry` accessor that looks paths up once on hits and clones a
  path only on insertion ([#465](https://github.com/leynos/netsuke/issues/465))
- Build with the Polonius borrow checker (`-Zpolonius=next`) on the pinned
  `nightly-2026-06-25` toolchain; checkout builds pick this up automatically via
  `rustup`, while registry installs must pass the toolchain and flag explicitly
  (`RUSTFLAGS=-Zpolonius=next cargo +nightly-2026-06-25 install netsuke-build`)
  ([#465](https://github.com/leynos/netsuke/issues/465))
- Remove the `rust-version = "1.89.0"` minimum-supported-Rust-version
  declaration from `Cargo.toml`; `rust-toolchain.toml` is now the single source
  of truth for the compiler contract
  ([#465](https://github.com/leynos/netsuke/issues/465))

<!-- markdownlint-disable-next-line MD024 -->
### Fixed

- Correct the v0.1.0-beta1 installation record: the release published no
  prebuilt binaries or installer packages, so `cargo binstall` and the `.deb`,
  `.rpm`, `.pkg`, and `.msi` instructions in the guide tagged with that release
  do not apply; compiling `netsuke-build` from crates.io with the pinned
  command in the
  [beta1 installation notice](docs/v0-1-0-migration-guide.md#published-beta1-installation)
  is the only available path.

[0.1.0]: https://github.com/leynos/netsuke/releases/tag/v0.1.0
[0.1.0-beta4]: https://github.com/leynos/netsuke/releases/tag/v0.1.0-beta4
[0.1.0-beta3]: https://github.com/leynos/netsuke/releases/tag/v0.1.0-beta3
[0.1.0-beta2]: https://github.com/leynos/netsuke/releases/tag/v0.1.0-beta2
[0.1.0-beta1]: https://github.com/leynos/netsuke/releases/tag/v0.1.0-beta1
