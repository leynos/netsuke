<!-- markdownlint-disable MD013 MD033 MD041 -->

<div align="center">

[English](README.md) | [Deutsch](README.de.md) | [Español](README.es.md) |
[Français](README.fr.md) | [日本語](README.ja.md) |
[Português do Brasil](README.pt-BR.md) | [简体中文](README.zh-CN.md)

</div>

<!-- markdownlint-enable MD013 MD033 MD041 -->

# 🧵 Netsuke

[![Ask DeepWiki][dw]][deepwiki] [![Crates.io Version][crates]][package]

[dw]: https://deepwiki.com/badge.svg
[deepwiki]: https://deepwiki.com/leynos/netsuke
[crates]: https://img.shields.io/crates/v/netsuke-build "crates.io package"
[package]: https://crates.io/crates/netsuke-build

*A friendly build-system compiler: YAML and Jinja in, Ninja out.*

Netsuke turns a readable `Netsukefile` into a validated, static Ninja build
graph. It keeps the dynamic work in a higher-level manifest and leaves fast,
incremental execution to [Ninja](https://ninja-build.org/).

Website: <https://df12.studio/netsuke>

______________________________________________________________________

## Why Netsuke?

- **Readable manifests**: Describe rules, targets, dependencies, and defaults
  in YAML instead of a tab-sensitive language.
- **Dynamic planning**: Use Jinja variables, macros, `foreach`, `when`, and
  globbing before Netsuke creates the build graph.
- **Static execution**: Inspect the generated Ninja file or render the graph
  before running any build command.
- **Useful diagnostics**: Get source-aware errors, localized output, progress
  reporting, and canonical `--json` machine-readable command output.
- **No blessed toolchain**: Use the same manifest model for Rust, C, Python,
  web projects, or anything else a command can build.

______________________________________________________________________

## Quick start

### Prerequisites

Netsuke needs [Ninja](https://ninja-build.org/) on `PATH`. The Linux packages
below install it for you.

Building Netsuke from source also needs the dated Rust nightly toolchain pinned
in [`rust-toolchain.toml`](rust-toolchain.toml); `rustup` installs it
automatically in a checkout. Netsuke builds with the Polonius borrow checker,
which stays nightly-only until it stabilizes; see
[ADR-0006](docs/adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md).
A prebuilt binary or package needs no Rust toolchain at all.

### Installation

Netsuke v0.1.0 is available from crates.io. Where
[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) is available,
prefer it: it fetches a prebuilt release binary and avoids the toolchain
requirement below.

<!-- tested-example: readme-binstall-install -->

```sh
cargo binstall netsuke-build
```

Building from the registry instead runs outside a repository checkout, so the
pinned toolchain is not picked up automatically; select it explicitly:

<!-- tested-example: readme-crates-io-install -->

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

Pre-built installers are available from the
[v0.1.0 GitHub release](https://github.com/leynos/netsuke/releases/tag/v0.1.0):

| Platform | Architectures                        | Packages                         |
| -------- | ------------------------------------ | -------------------------------- |
| Linux    | x86-64 (`amd64`) and Arm64 (`arm64`) | Debian (`.deb`) and RPM (`.rpm`) |
| macOS    | Intel x86-64 and Apple silicon Arm64 | Installer package (`.pkg`)       |
| Windows  | x64 and Arm64                        | Windows Installer (`.msi`)       |

The Linux and macOS packages install the `netsuke` manual page and shell
completions for Bash, Zsh, and Fish. The Linux packages also declare
`ninja-build` as a dependency; install Ninja separately when using the macOS or
Windows installer.

The Windows MSI installs to `C:\Program Files\netsuke`, includes PowerShell
help and completion, and does not update `PATH`. It upgrades a v0.1.0-beta4
installation in place and moves it out of `C:\Program Files (x86)\netsuke`;
remove any `PATH` entry that still names the old directory.

Installer packages do not have checksum sidecars; the `cargo binstall` archives
do. See the [users' guide](docs/users-guide.md#install-netsuke) for
platform-specific commands, shell completion setup, and
[Windows setup](docs/users-guide.md#complete-windows-setup).

To install the current source checkout with Cargo:

<!-- tested-example: readme-source-install -->

```sh
git clone https://github.com/leynos/netsuke.git
cd netsuke
cargo install --path .
```

On Linux, a checkout build links with [`mold`](https://github.com/rui314/mold),
so install it first: `make install-build-tools` unpacks the pinned release into
`~/.local/bin`, which must then be on `PATH`. macOS and Windows need nothing
extra. The [users' guide](docs/users-guide.md#build-from-a-source-checkout)
explains the build standard and how to opt out of it.

### Your first build

Create a new directory and add a file named `Netsukefile`:

<!-- tested-example: readme-first-build-manifest -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

Run Netsuke, then inspect the result:

<!-- tested-example: readme-first-build-commands -->

```sh
netsuke
cat hello.txt
```

The second command prints `Hello from Netsuke!`. See the
[quick-start guide](docs/quickstart.md) for variables, templates, and
`foreach`, then use the
[template standard-library guide](docs/stdlib-yaml-and-jinja-guide.md) for
every path, collection, filesystem, time, command, environment, glob, and
network helper.

______________________________________________________________________

## Real-world Netsukefiles

Netsuke's release-admission canaries are three maintained downstream
repositories whose own `Netsukefile` manifests run real quality gates. They
show Netsuke orchestrating existing Rust, Python, documentation, and
cross-platform workflows, not just small synthetic manifests.

| Downstream example | Pinned manifest                                                                                                        | What it demonstrates                                                                                                                         |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Repovec Appliance  | [`Netsukefile`](https://github.com/leynos/repovec-appliance/blob/e8f9d709a53f504344230ef52298aeb20b5b7721/Netsukefile) | Serial `all` aggregate; workspace-wide formatting, linting and tests; package creation for `repovec-core` without Cargo's verification build |
| MXD                | [`Netsukefile`](https://github.com/leynos/mxd/blob/737048017901868a885ae23dcd4c0473242eb765/Netsukefile)               | `MXD_BACKEND`-selected PostgreSQL, SQLite and wireframe-only lanes, without feature-lane interference                                        |
| OrthoConfig        | [`Netsukefile`](https://github.com/leynos/ortho-config/blob/2e5c291a53720057d539fb4773efdbf25232f59f/Netsukefile)      | Mixed Rust, Python, Markdown and generated configuration gates, including native Windows/PowerShell validation                               |

The links pin each manifest to the revision its canary runs, not to the
repository's current default branch. The
[release-admission migration canaries](docs/release-admission-canaries.md)
document explains the pinned revisions, how to run the canaries, their
deliberate migration boundaries, and their relationship to release admission
([#598](https://github.com/leynos/netsuke/issues/598), [PR #780](https://github.com/leynos/netsuke/pull/780)).

On pull requests the same canaries run only when the pull request is marked
ready for review or reopened. They are advisory checks that never block a
merge, so an individual canary job can fail while the aggregate workflow
reports success. Publication is fail-closed: a release is admitted only when
every canary passed on the release commit. Treat these manifests as maintained
illustrations of real orchestration rather than as evidence that a particular
run is green; the
[CI investigation](https://github.com/leynos/netsuke/issues/1248) covers the
advisory-check behaviour.

______________________________________________________________________

## Features

Netsuke v0.1.0 provides:

- YAML 1.2 manifest parsing with duplicate-key and schema validation;
- Jinja variables, macros, `foreach`, `when`, globbing, environment helpers,
  executable discovery, and opt-in network helpers;
- reusable rules, targets, actions, defaults, and explicit, implicit, and
  order-only dependencies, including dependency-only aggregates that need no
  recipe;
- target and action discovery through `netsuke help targets`, including
  conditional entries without recipe rendering;
- a deterministic intermediate build graph with duplicate-output, missing-rule,
  and cycle checks;
- Windows legacy-recipe execution through Windows PowerShell by default, with
  an explicit Git Bash or MSYS2 compatibility route;
- Ninja generation and execution, plus `clean` and standalone manifest
  generation;
- opt-in `console: true` targets that stream long-running output as it
  happens, and `dependency_order: serial` for steps that must run in order;
- reproducible dependency graphs as Graphviz DOT or self-contained,
  accessible HTML;
- layered configuration, localized output, accessibility preferences,
  progress reporting, stage timings, and versioned JSON results or diagnostics;
- shell completions, a manual page, and PowerShell help in the release
  packages;
- bounded manifest evaluation, operator-controlled network and `env()` access
  policies, and bounded file-reading filters;
- read-only `netsuke check` semantic analysis for likely manifest errors,
  portability problems, and cache or determinism hazards, opt-in behind the
  `lint` Cargo feature until v0.2.0 and absent from v0.1.0 release binaries;
  see the
  [users' guide](docs/users-guide.md#lint-a-manifest-with-netsuke-check) for
  rules, policy, suppressions, and JSON output;
- unit, behavioural, integration, property, snapshot, and initial Kani
  verification coverage.

Deterministic emission is a published guarantee: for a fixed manifest,
environment, platform, recipe-shell selection, and Netsuke version,
`netsuke generate` produces byte-identical output, including every dyndep
sidecar. Byte stability across Netsuke versions, across platforms, or across
shell selections is **not** promised. The
[determinism contract](docs/adrs/adr-0030-ninja-emission-determinism-contract.md)
states the guarantee, its preconditions, and what it excludes.

______________________________________________________________________

## Security and command interpolation

A `Netsukefile` executes commands and can use impure template helpers. Treat it
with the same care as a `Makefile`: review untrusted manifests before running
them. Netsuke reduces some quoting mistakes; it is not a sandbox. On POSIX
shell routes, a backtick pair you wrote is executed by the shell when used as
command substitution.

**What Netsuke does not protect you from.** Handwritten backticks and `$( … )`
can execute commands. On Unix, Ninja passes command text to `sh -c`; Netsuke
does not sanitize that text.

**Values you template in are not quoted.** Arbitrary Jinja values, `raw`
blocks, and handwritten shell fragments become ordinary recipe text. Do not
interpolate untrusted values into shell commands: path-placeholder quoting does
not protect those values.

**What Netsuke rewrites.** Only `{{ ins }}` and `{{ outs }}` are Netsuke
markers. The set is identical in `command:` and `script:` recipes. All the
dollar forms below, and `$PATH`, remain shell variables in both recipe kinds.
Netsuke doubles their dollars for Ninja so the selected shell receives them
unchanged; it does not expose Ninja's own `$in` and `$out` rule variables.

Table 1: Forms rewritten to input or output paths (`yes` means rewritten in
active recipe text; see the note below).

| Form                                                | `command:`  | `script:`   |
| --------------------------------------------------- | ----------- | ----------- |
| `{{ ins }}`                                         | yes[^inert] | yes[^inert] |
| `{{ outs }}`                                        | yes[^inert] | yes[^inert] |
| `$in`, `$out`, `$ins`, `$outs`, `$input`, `$output` | no          | no          |

[^inert]: On POSIX and Bash routes, markers in comments and heredoc bodies
    remain internal tokens instead of becoming paths; markers in heredoc
    delimiters are expanded. See the
    [users' guide safety boundary](docs/users-guide.md#review-the-safety-boundary)
    for the heredoc delimiter and body rules, including the forms Netsuke
    rejects. Both PowerShell `command:` and
    `script:` recipes reject markers in single-quoted strings, double-quoted
    strings, here-strings,
    `$()` and immediately after a backtick. A marker touching any PowerShell
    single-quote character, including typographic forms, or another marker is
    also rejected: standalone
    single-quoted literals could merge with adjacent string or argument text.
    PowerShell scripts have no inert comment region: plain line-comment text
    leaves later unquoted markers
    eligible for interpolation, but scanner-sensitive syntax after a comment
    boundary or any mid-token `#` can make later markers fail closed. This
    includes block-comment openers, quotes, backticks and substitution syntax.
    An apostrophe in a comment can make a later marker fail closed too. Typographic
    PowerShell quote characters also make later markers fail closed. An unquoted
    `--%` stop-parsing token rejects markers in its raw native-command region
    through the next newline or pipeline; scanning resumes after that boundary
    (a semicolon does not end the region). Keep
    markers out of POSIX and Bash comments and heredoc bodies:
    internal tokens there can remain in the generated recipe.

For example, with an existing `input.txt`, this POSIX manifest copies its
contents to `output.txt` and checks that the shell's `PATH` is non-empty:

<!-- tested-example: readme-safe-placeholder-manifest -->

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'cat {{ ins }} > {{ outs }} && test -n "$PATH"'
defaults: [output.txt]
```

**What Netsuke quotes.** Only its own path substitutions receive automatic
shell quoting. POSIX and Bash use `shell-quote` and context-aware encoding;
PowerShell uses a single-quoted path literal only at unquoted insertion sites.
That literal is not safe inside an existing PowerShell string, so PowerShell
`command:` and `script:` recipes reject quoted markers. With an existing
`input file.txt`, this POSIX example passes the input path as one argument,
producing `output.txt`:

<!-- tested-example: readme-quoted-path-manifest -->

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input file.txt
    command: 'cat {{ ins }} > {{ outs }}'
defaults: [output.txt]
```

**Backticks and command substitution.** Netsuke rejects markers inside backtick
command substitutions on POSIX and Bash, and inside `$( … )` on all shell
routes, in both recipe kinds. In PowerShell, a marker immediately after a
backtick is rejected because the backtick escapes the next character; markers
inside `$( … )` are also rejected in both recipe kinds. This marker boundary is
a promised invariant.

Separately, POSIX and Bash `command:` recipes currently reject an odd total
count of backticks after substitution. This conservative count includes
backticks inside single quotes; it is not a shell parser. `script:` recipes and
PowerShell skip the count. A future release may accept more without a breaking
change. Balanced author-written command substitutions remain live.

This POSIX manifest is rejected before Ninja runs, because its markers sit
inside a backtick command substitution. Run `netsuke --locale en-GB generate`
to see the cause: the default human output names
`Invalid command interpolation:` followed by
`recipe marker inside a protected shell region`. The diagnostic never repeats
the recipe, whose rendered text may already contain a value resolved from the
environment.

<!-- tested-example: readme-backtick-rejection-manifest -->

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'echo `cat {{ ins }}` > {{ outs }}'
defaults: [output.txt]
```

**The `shlex` guard.** POSIX and Bash `command:` recipes must pass
`shlex::split` after substitution or receive the same localized diagnostic
during lowering. `script:` recipes and PowerShell bypass this guard. Netsuke
does not execute the returned tokens. `shlex` performs no expansion and treats
backticks as ordinary characters: passing the guard does not make a command
safe. Do not use it as an injection check.

Rejection is part of the observable contract, but the precise accepted set is
not a stability commitment: it depends on the `shlex` version resolved when
Netsuke was built. A future version accepting previously rejected text is not a
breaking change; rejecting previously accepted text is a defect to record in
the changelog, not a policy change.

**Stability and further reading.** Netsuke is pre-1.0; interfaces may still
change. The scoped guarantees above do not make arbitrary recipes safe. See the
[users' guide safety boundary](docs/users-guide.md#review-the-safety-boundary)
for shell-route mechanics and
[ADR-0027](docs/adrs/adr-0027-command-placeholder-contract.md) for these
decisions.

______________________________________________________________________

## Release and development status

Netsuke v0.1.0 is the first full release, and it is useful for everyday local
builds. It is not a declaration that Netsuke is finished or that every
interface is stable: the compiler pipeline and ordinary local-build workflow
are substantial, while the command-line interface, configuration vocabulary,
and advanced recipe model remain pre-stable.

Pin the Netsuke version in automation and expect some command names, flags,
diagnostic schemas, and manifest details to change before 1.0.

Known limitations in v0.1.0:

- recipes remain shell strings: Unix scripts use `/bin/sh -e`, Windows legacy
  recipes use Windows PowerShell by default, and the Windows Bash compatibility
  route is an explicit opt-in; structured executable arguments and recipe
  environment mappings are not implemented yet;
- compiler-generated dependency imports such as GCC depfiles are planned but
  not yet part of the manifest model;
- `--json` emits exactly one versioned result or diagnostic document for each
  command, but the schema may still change before 1.0;
- accessibility still needs assistive-technology verification.

Upgrading from a v0.1.0 beta? The
[migration guide](docs/v0-1-0-migration-guide.md) lists what to change, sorted
by the beta you are coming from. The change most manifests meet is that `$in`
and `$out` are now ordinary shell variables in every recipe: use `{{ ins }}` and
`{{ outs }}` for Netsuke's path substitution.

Review
[Security and command interpolation](#security-and-command-interpolation) and
the
[users' guide safety boundary](docs/users-guide.md#review-the-safety-boundary)
before running untrusted manifests.

______________________________________________________________________

## The road ahead

Work after v0.1.0 is organized around three priorities:

1. **Stabilize the command-line contract**: harden the canonical command and
   flag names, non-interactive safeguards, stable exit codes, bounded output,
   and versioned `--json` documents.
2. **Make recipes safer and clearer**: add structured executable arguments,
   environment mappings, compiler dependency imports, and better
   conditional-action feedback.
3. **Strengthen confidence**: expand Kani and property-test coverage, verify
   accessibility with assistive technology and add regression coverage for
   terminal rendering.

Longer-term work explores machine-readable context, profiles, run history,
artefact delivery, and local-first feedback for human and agent workflows. The
[roadmap](docs/roadmap.md) tracks the detailed sequence and current progress.

______________________________________________________________________

## Learn more

- [Quick-start guide](docs/quickstart.md) — build something in five minutes.
- [Users' guide](docs/users-guide.md) — manifest and command reference.
- [Template standard-library guide](docs/stdlib-yaml-and-jinja-guide.md) —
  every Jinja helper, with examples.
- [Migration guide](docs/v0-1-0-migration-guide.md) — upgrading from a v0.1.0
  beta.
- [Design document](docs/netsuke-design.md) — architecture and design
  rationale.
- [Developers' guide](docs/developers-guide.md) — development workflow and
  quality gates.
- [Roadmap](docs/roadmap.md) — completed foundations and planned work.

______________________________________________________________________

## Licence

ISC — see [LICENSE](LICENSE) for details.

______________________________________________________________________

## Contributing

Contributions are welcome. Start with the
[developers' guide](docs/developers-guide.md); automated contributors should
also follow [AGENTS.md](AGENTS.md).
