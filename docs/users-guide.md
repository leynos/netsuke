# Netsuke user's guide

This guide documents Netsuke v0.1.0: installing it, writing a `Netsukefile`,
running builds, configuring the tool, and reading its diagnostics.

## Where to start

Choose a route for the current task:

- **New to Netsuke?** [Install Netsuke](#install-netsuke), then
  [run the first build](#run-the-first-build). The
  [quick-start guide](quickstart.md) is a longer, gentler walkthrough.
- **Writing a manifest?** Read
  [Understand the build model](#understand-the-build-model) once, then keep
  [Author a manifest](#author-a-manifest) and
  [Use Jinja safely](#use-jinja-safely) open. The
  [template standard-library guide](stdlib-yaml-and-jinja-guide.md) lists every
  helper.
- **Running or automating builds?** Three chapters cover it:
  - [Use the command-line interface](#use-the-command-line-interface)
  - [Configure Netsuke](#configure-netsuke)
  - [Control output and accessibility](#control-output-and-accessibility)
- **Something failed?** Go to [Interpret failures](#interpret-failures).
- **Running someone else's manifest?** Read
  [Review the safety boundary](#review-the-safety-boundary) first: a
  `Netsukefile` runs commands on the local machine.
- **Upgrading from a v0.1.0 beta?** Follow the
  [migration guide](v0-1-0-migration-guide.md).

Netsuke v0.1.0 is the first full release, and it is still pre-1.0. The compiler
pipeline is useful for everyday builds, but command names, flags, diagnostic
schemas, and some manifest details may change before 1.0. Pin the Netsuke
version in automated workflows.

## Install Netsuke

Choose one route. Each ends with a `netsuke` executable on `PATH`:

| Route                                              | Needs a Rust toolchain?                      | Best for                                           |
| -------------------------------------------------- | -------------------------------------------- | -------------------------------------------------- |
| [A package](#install-a-package)                    | No                                           | Linux, macOS, and Windows machines                 |
| `cargo binstall`                                   | Only Cargo, to run the installer             | Rust users who want a prebuilt binary              |
| `cargo install`                                    | Yes: the pinned nightly                      | Platforms without a prebuilt binary                |
| [A source checkout](#build-from-a-source-checkout) | Yes: the pinned nightly, and `mold` on Linux | Contributors and people testing unreleased changes |

_Table 1: Installation routes for Netsuke v0.1.0._

Netsuke runs [Ninja](https://ninja-build.org/) to execute a build, so Ninja
must be on `PATH`. The Linux packages install it as a dependency; every other
route needs Ninja installed separately, for example with the system package
manager.

Netsuke v0.1.0 is available from crates.io. Where
[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) is available,
prefer it: it fetches a prebuilt release binary and avoids the toolchain
requirement below.

<!-- tested-example: guide-binstall-install -->

```sh
cargo binstall netsuke-build
```

`cargo install` compiles Netsuke instead. Netsuke builds with the Polonius
borrow checker, which only nightly Rust enables, so the build needs the dated
nightly toolchain the release was built with. A registry install runs outside a
repository checkout, so the pinned toolchain is not picked up automatically;
select it explicitly:

<!-- tested-example: guide-crates-io-install -->

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

Installing v0.1.0-beta1 instead? It has no prebuilt artefacts and needs a
different toolchain; follow
[Published beta1 installation](v0-1-0-migration-guide.md#published-beta1-installation).

### Install a package

Pre-built installers are available from the
[v0.1.0 GitHub release](https://github.com/leynos/netsuke/releases/tag/v0.1.0):

| Platform | Architectures                        | Packages                         |
| -------- | ------------------------------------ | -------------------------------- |
| Linux    | x86-64 (`amd64`) and Arm64 (`arm64`) | Debian (`.deb`) and RPM (`.rpm`) |
| macOS    | Intel x86-64 and Apple silicon Arm64 | Installer package (`.pkg`)       |
| Windows  | x64 and Arm64                        | Windows Installer (`.msi`)       |

_Table 2: Installer packages published with each release._

Download the package for the host architecture, then install it with the
platform tool. Replace `PACKAGE` with the downloaded filename:

- Debian or Ubuntu: `sudo apt install ./PACKAGE.deb`
- Fedora, Rocky Linux, or another RPM-based distribution:
  `sudo dnf install ./PACKAGE.rpm`
- macOS: `sudo installer -pkg ./PACKAGE.pkg -target /`
- Windows: `msiexec.exe /i PACKAGE.msi`

Each package installs the following:

- **Debian and RPM**: the binary under `/usr/bin`, the `netsuke.1` manual
  page, and shell completions. Both declare `ninja-build` as a dependency.
- **macOS**: the binary under `/usr/local/bin`, along with the manual page,
  the licence, and shell completions. Install Ninja separately.
- **Windows**: the MSI installs to `C:\Program Files\netsuke` and includes
  the PowerShell help module and completion script. Install Ninja separately.
  The Windows MSI does not update `PATH`; finish with
  [Complete Windows setup](#complete-windows-setup).

Installer packages do not have checksum sidecars. Only the `.tar.gz` archives
that `cargo binstall` downloads have a `.sha256` file beside them.

### Enable shell completions

For v0.1.0, Debian and RPM packages install Bash and Fish scripts under
`/usr/share` in `bash-completion/completions/netsuke` and
`fish/vendor_completions.d/netsuke.fish`. Debian installs
`zsh/vendor-completions/_netsuke` under that prefix. RPM packages use
`zsh/site-functions/_netsuke`. The macOS package uses the RPM layout under
`/usr/local/share`. Start a new shell with its completion system enabled.
Discovery depends on the shell searching the package prefix.

The Linux distribution's own Bash (with the `bash-completion` package), Zsh,
and Fish search those directories. On macOS, the release checks use Homebrew
Bash with `bash-completion@2` enabled, the system Zsh with `compinit`, and Fish
with its default vendor directories. Other shell configurations may omit the
package prefix. In that case, source the installed Bash or Fish script in the
corresponding shell's start-up file. For Zsh, add the directory containing
`_netsuke` to `fpath` before running `compinit`. The Windows MSI installs a
PowerShell completer. See [Complete Windows setup](#complete-windows-setup). No
package installs an Elvish script.

`cargo binstall` and `cargo install` place only the executable, so completions
are a separate step for those routes. Download the matching target's `.tar.gz`
release archive and verify its `.sha256` sidecar before extracting it. Keep the
extracted `completions/` directory under `netsuke/` in the home directory. Add
the following commands to the relevant shell start-up file so completion also
works when the shell starts in another directory.

- Bash: `source "$HOME/netsuke/completions/bash/netsuke"`.
- Zsh: to load `completions/zsh/_netsuke`, add
  `fpath=("$HOME/netsuke/completions/zsh" $fpath)` before running
  `autoload -Uz compinit && compinit`.
- Fish: `source "$HOME/netsuke/completions/fish/netsuke.fish"`.
- PowerShell: `. "$HOME/netsuke/completions/powershell/_netsuke.ps1"`.
- Elvish: `eval (slurp < $E:HOME/netsuke/completions/elvish/netsuke.elv)`.
  The completion uses the interactive `edit:` namespace, which is unavailable
  with `elvish -c`.

### Build from a source checkout

Install the current source checkout with Cargo. Inside a checkout, `rustup`
selects the pinned nightly toolchain from `rust-toolchain.toml` automatically,
so it is not given here — unlike the registry install above, which runs outside
a checkout:

<!-- tested-example: guide-source-install -->

```sh
git clone https://github.com/leynos/netsuke.git
cd netsuke
cargo install --path .
```

That command runs inside the checkout, so it inherits the repository's build
standard: the parallel `rustc` frontend, and on Linux the `mold` linker. A
`cargo install --path .` therefore needs the same two prerequisites as
`make build`:

- the pinned nightly from `rust-toolchain.toml`, which `rustup` provisions
  automatically because the file is present;
- `mold`, on Linux only, reachable through `PATH` or gcc's own search
  directories. `make install-build-tools` installs the pinned release; a
  distribution `mold` also works for a local install, though the development
  gates additionally check the version against `tools/mold/VERSION`. The
  installer unpacks into `$(BUILD_TOOLS_PREFIX)/bin`, `~/.local/bin` by
  default, and does not edit any shell profile; the make targets add that
  directory to `PATH` for the recipes they run, so a shell the make targets do
  not drive needs that directory added before installing.

The linker is named explicitly rather than left to gcc's default, so a Linux
host without `mold` fails the link rather than quietly falling back. The
platform default linker is used instead on macOS and Windows — where the
configuration names no linker — or when `.cargo/config.toml` has been removed
before installing. A registry install — `cargo install netsuke-build` — builds
from packaged source, where neither `.cargo/config.toml` nor
`rust-toolchain.toml` is present, so no linker flag applies and `mold` is not
needed on any platform. The pinned nightly is still required, and with no
`rust-toolchain.toml` to supply it the command selects it explicitly: see the
crates.io commands earlier in this section.

### Complete Windows setup

The MSI does not add its installation directory to `PATH`. Run the script below
once in PowerShell after installing. It stops before changing `PATH` when
`netsuke.exe` is not installed where the MSI places it, so a missing or
half-finished installation fails immediately instead of adding a directory the
installer never populated. The script writes the user `PATH` through its
registry key and preserves the value's type, so an expandable `PATH` holding
`%VAR%` entries keeps expanding. Windows reads the stored value at the next
sign-in; the script also extends this session's `PATH` so `netsuke` works
straight away.

<!-- tested-example: guide-windows-path -->

```powershell
$programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
$netsukeDirectory = Join-Path $programFiles 'netsuke'
$netsukeExecutable = Join-Path $netsukeDirectory 'netsuke.exe'
if (-not (Test-Path -LiteralPath $netsukeExecutable -PathType Leaf)) {
    throw "Netsuke is not installed at $netsukeExecutable."
}
$environmentKey = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
if ($null -eq $environmentKey) {
    throw 'User environment registry key not found.'
}
$userPathKind = if ($environmentKey.GetValueNames() -contains 'Path') {
    $environmentKey.GetValueKind('Path')
} else {
    [Microsoft.Win32.RegistryValueKind]::ExpandString
}
$userPath = [string]$environmentKey.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
$userEntries = @($userPath -split ';' | Where-Object { $_ })
if ($userEntries -notcontains $netsukeDirectory) {
    $newUserPath = (($userEntries + $netsukeDirectory) -join ';')
    $environmentKey.SetValue('Path', $newUserPath, $userPathKind)
}
$environmentKey.Dispose()
if (($env:Path -split ';') -notcontains $netsukeDirectory) {
    $env:Path = "$env:Path;$netsukeDirectory"
}
$resolved = Get-Command netsuke -CommandType Application -ErrorAction SilentlyContinue |
    Select-Object -First 1
if ($null -eq $resolved -or $resolved.Source -ne $netsukeExecutable) {
    $competing = if ($null -eq $resolved) { 'nothing' } else { $resolved.Source }
    throw "netsuke resolves to $competing, not $netsukeExecutable."
}
netsuke --version
```

The v0.1.0 MSI includes the PowerShell help module and native completion script
for both architectures. In PowerShell 7, import the installed module once per
session, or add these lines to the PowerShell profile. Set `ORTHOHELP_BIN_DIR`
before importing: the module's generated `netsuke` wrapper uses it to find
`netsuke.exe`, which the MSI installs beside the module directory rather than
where the wrapper looks by default.

<!-- tested-example: guide-windows-help-install -->

```powershell
$programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
$env:ORTHOHELP_BIN_DIR = Join-Path $programFiles 'netsuke'
Import-Module (Join-Path $env:ORTHOHELP_BIN_DIR 'Netsuke\Netsuke.psd1') -Force
```

The import registers completion and loads the external help. Type `netsuke bu`
and press Tab to complete `build`. Run `Get-Help about_Netsuke` for the
overview and the following command for full command help.

<!-- tested-example: guide-windows-help -->

```powershell
Get-Help Netsuke -Full
```

#### Upgrade from an earlier MSI

Installing the v0.1.0 MSI over a v0.1.0-beta4 installation upgrades it in
place, with one manual step: the v0.1.0-beta4 MSI placed its payload in the
32-bit program files directory, so remove the old
`C:\Program Files (x86)\netsuke` entry from `PATH` by hand, then run the script
above. The
[migration guide](v0-1-0-migration-guide.md#install-windows-msis-under-the-native-program-files-directory)
has the full procedure, and the rest of this subsection explains what the
installer does.

The MSI installer supports pre-release SemVer versions such as `0.1.0-beta4`:
the pre-release suffix cannot be represented in an MSI product version, so the
installer carries the numeric release triple (`0.1.0`) while the full version
remains in the package and release names. Because successive beta and final
releases share that numeric version, an MSI replaces an existing installation
only when the two share the matching upgrade identity. Within one upgrade
identity, installing a later beta or final MSI replaces the existing
installation for that version series rather than installing alongside it.

Upgrading a v0.1.0-beta4 installation also moves the payload from
`C:\Program Files (x86)\netsuke` to `C:\Program Files\netsuke`. Windows
Installer removes the components it owns, so the old directory disappears only
when nothing else remains in it; files another program placed there are left
behind. The MSI does not edit `PATH`, so remove any entry that still names the
old directory. The beta2 and beta3 MSIs were built from generated authoring
with a different upgrade identity, so this release does not replace them;
uninstall those versions from Installed apps by hand.

## Run the first build

Create an empty project directory and add a file named `Netsukefile` with the
following complete manifest:

<!-- tested-example: guide-first-build-manifest -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

Run Netsuke without a subcommand to build the manifest's `defaults`, then read
the generated file:

<!-- tested-example: guide-first-build-commands -->

```sh
netsuke
cat hello.txt
```

The second command prints `Hello from Netsuke!`.

If Netsuke cannot find `Netsukefile`, it reports the missing file and suggests
`--file`. A different path can be selected with
`netsuke --file path/to/manifest.yml build`.

Manifest and `--directory` paths must be valid UTF-8. Netsuke rejects an
invalid path while parsing the command line and identifies the affected option.
A manifest path supplied by a configuration file must decode as UTF-8, while a
`NETSUKE_FILE` value is checked while the environment layer extracts it. Both
fail before manifest discovery or runner setup begins.

Human configuration errors keep the loader's layout, including the source
excerpt and caret of a TOML syntax error, and display controls from project
text as visible escapes. For example, a newline in an inherited configuration
path appears as `\n`, so it cannot add a line to the report, and a tab in an
excerpted source line appears as `\t`. A localized validation message may also
show the direction marks around an inserted value as `\u{2068}` and `\u{2069}`.
This affects presentation only. JSON errors retain their original values after
decoding.

The [quick-start guide](quickstart.md) provides a longer walkthrough.

## Understand the build model

Netsuke is a build-system compiler. A build moves through six stages:

1. Read the manifest.
2. Parse YAML 1.2.
3. Expand manifest-time `foreach` and `when` expressions.
4. Deserialize the typed manifest and render string fields.
5. Build and validate a static intermediate representation (IR).
6. Generate Ninja and, for `build` or `clean`, run Ninja.

All manifest-time decisions finish before Ninja starts. The generated graph is
therefore static and inspectable.

A `Netsukefile` is executable build configuration, not passive data. Commands,
scripts, and impure template helpers can access the host. Review an untrusted
manifest with the same care as an untrusted `Makefile`.

Before Ninja starts, Netsuke checks the complete graph for cycles across all
prerequisite fields; see
[Dependency and build-graph semantics](#dependency-and-build-graph-semantics).

## Author a manifest

`Netsukefile` is a YAML mapping. Unknown fields and duplicate mapping keys are
errors. `netsuke_version` and `targets` are required; all other top-level
collections are optional.

The following complete example shows every top-level section:

<!-- tested-example: guide-complete-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  greeting: Hello

macros:
  - signature: "message(name)"
    body: "{{ greeting }}, {{ name }}!"

rules:
  - name: write_message
    command: "echo '{{ message('Netsuke') }}' > {{ outs }}"
    description: "Writing greeting"

actions:
  - name: greet
    command: "echo '{{ message('builder') }}'"

targets:
  - name: greeting.txt
    rule: write_message

defaults:
  - greeting.txt
```

The top-level fields are:

- `netsuke_version`: required semantic version for the manifest schema.
- `vars`: global strings, numbers, booleans, or lists available to Jinja.
- `macros`: named Jinja macro definitions registered before other fields
  render.
- `rules`: reusable recipes referenced by targets or actions.
- `actions`: operations such as `test` or `lint` that are implicitly
  [phony](#rely-on-phony-and-always-work-running). Their name is not a file, so
  the recipe runs whenever the action is reached in the selected target graph,
  even when a file or directory of that name exists.
- `targets`: required list of file-producing or logical build nodes. An empty
  list is valid for an action-only manifest.
- `defaults`: target or action names used when `build` receives no explicit
  targets.

`defaults` entries are literal names; Jinja expressions are not rendered in
this field.

`vars` keys named `env` or `glob` are rejected because those names identify
built-in template helpers (see
[Discover files with `glob`](#discover-files-with-glob) and
[Select optional tools](#select-optional-tools)). Rather than silently
shadowing the helper, the manifest fails to parse and the error names the
offending key.

### Declare the schema version

Set `netsuke_version` to the schema version the manifest uses. The current
reader accepts exactly `1.0.0`; it rejects missing, malformed, and unsupported
versions before evaluating Jinja. When a manifest declares an unsupported
version, update it to a version supported by the installed Netsuke release
after checking that the manifest uses only that schema's features.

An unsupported-version rejection names the schema the manifest declares and the
schema the installed Netsuke supports, each as `MAJOR.MINOR` (for example
`1.0`). Every schema-version rejection reports the
`netsuke::manifest::schema_version` diagnostic code. In human output the
diagnostic header shows that code, so a failure can be recognized without
reading the message text. In `--json` output the top-level `code` is
`netsuke::manifest::parse`; the schema-specific code appears as text within an
entry in the `causes` array, so match that text to identify a schema failure.

### Rules and recipes

A recipe says how a step does its work. It is one of:

- `command`: one shell command, or an ordered list of commands.
- `script`: a multi-line script interpreted by the selected recipe shell.
- `rule`: exactly one rule, named as a scalar or a one-element list.

Rules must provide exactly one executable recipe. Actions and targets that
perform work must also provide exactly one recipe, but may omit it when a
non-empty `deps` list is their complete operation. Prefer that dependency-only
aggregate form over a no-op command such as `command: ":"`.

`rule` selects one existing rule; it does not chain recipes. An empty selector,
written `rule: []`, and a selector naming two or more rules are both rejected.
A multi-name rejection reports at most the eight lexically smallest supplied
names, in ascending order, together with the number of names it left out, so
the diagnostic stays readable however long the selector was. This is a separate
contract from two nearby ones: a target still supplies exactly one recipe field
in total, so giving both `rule` and `command` is rejected as a field conflict
rather than as a selector problem, and `netsuke check --rule` (available in
`lint` builds; see
[Lint a manifest with `netsuke check`](#lint-a-manifest-with-netsuke-check))
sets lint severities rather than choosing a build recipe.

A rule selected from an action or target must itself provide a `command` or a
`script`. A rule whose own recipe is `rule:` cannot be built: selecting it is
rejected, and a rule that nothing selects may exist without breaking the
manifest. Give several rules different names. If a manifest nevertheless
declares one name twice, the last declaration is the rule, both its recipe and
its description, so prefer unique names rather than relying on that order.

Rules may also provide `description`, text used for Ninja's progress display.

Targets and actions may also provide `description`, but with a different
purpose: a target or action description is discovery metadata surfaced by
`netsuke help targets` (see
[Generate and inspect artefacts](#generate-and-inspect-artefacts)). It does not
affect Ninja progress output. Inline `command` and `script` recipes receive a
localized progress label based on their first declared output; command lists
also show their entry count. A named rule's `description` remains authoritative
for its progress output. To supply custom progress wording, put a `description`
on a named rule and reference that rule from the target or action.

### Run several commands in order

A `command` list runs its entries in declaration order and stops at the first
non-zero exit, so entries share the fail-fast behaviour of a handwritten `&&`
chain. The `command` field accepts either one string or a list of strings: a
string remains one shell command, while a list is rendered and run one entry at
a time. This applies equally to rules, direct targets, and actions. Each entry
sees the same Jinja context, including `{{ ins }}` and `{{ outs }}`; those two
placeholders are resolved later to the concrete target's shell-quoted input and
output paths. An empty command list is rejected when the manifest is parsed.

For example, this rule runs three checks in turn:

<!-- tested-example: guide-command-list -->

```yaml
netsuke_version: "1.0.0"

rules:
  - name: comprehensive-check
    description: Run the required checks sequentially
    command:
      - echo "check-fmt"
      - echo "lint"
      - echo "test"

targets:
  - name: done
    rule: comprehensive-check
```

The same list form can be attached directly to a target. Jinja rendering and
`{{ outs }}` interpolation apply independently to each entry:

<!-- tested-example: guide-direct-command-list -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: report.txt
    vars:
      heading: Report
    command:
      - "printf '{{ heading }}\\n' > {{ outs }}"
      - "printf 'complete\\n' >> {{ outs }}"
```

Prefer a `command` list for a short, ordered sequence of distinct commands.
Prefer `script` when the logic needs multi-line structure or shell constructs
such as loops, conditionals, or variable assignment.

Set `command_isolation: isolated` alongside a command list to start every entry
from the action's working directory and environment. The default is `shared`;
omitting the key or writing `command_isolation: shared` preserves the
shared-state behaviour. The key is literal schema data, not a Jinja expression.
It belongs beside `command`, including on a reusable rule whose mode is then
inherited by targets that reference the rule. The key is rejected without a
recipe or beside `script` or `rule`, and `isolated` is rejected for scalar
commands. A scalar may use the explicit `shared` value.

On Unix and in the explicit Windows Bash route, entries use the existing
brace-group and `eval` wrapper. In `shared` mode the groups run in the current
shell, so `cd`, environment assignments, and shell variables carry forward. In
`isolated` mode each group runs in a subshell; a successful `exit` or direct
`exec` ends only that entry, and the next entry runs. In either mode entries
remain ordered and fail fast on a non-zero status.

### Windows legacy recipe contract

A _legacy recipe_ is a `command` or `script` given as shell text, which is the
only recipe form in v0.1.x. On Windows, v0.1.x interprets every legacy
`command` string, `command` list, and `script` with **Windows PowerShell**
(`powershell.exe`) by default, not with the shell that launched `netsuke`.
Setting `NETSUKE_WINDOWS_SHELL=bash` selects the Bash compatibility route
instead; see [Use Bash on Windows](#use-bash-on-windows). On the default route,
Netsuke invokes Windows PowerShell explicitly, non-interactively and without a
profile, before Ninja executes a recipe, so a build started from PowerShell,
`cmd.exe`, an IDE, or Git Bash uses the same recipe interpreter. A recipe that
fits the Windows command line is passed as an encoded command; a larger recipe
is passed as a response file with `-File`, as described below. The Bash route
does not use either invocation. The default is a Windows PowerShell contract,
not a PowerShell Core (`pwsh`) contract.

Each generated Windows PowerShell command names the interpreter by an absolute
path beneath the Windows system directory,
`<System>\WindowsPowerShell\v1.0\powershell.exe`, resolved through the Known
Folder API. The path is quoted with Windows argument rules, so a system
directory containing spaces still reaches `CreateProcess` as one executable
token. Netsuke never reads `PATH`, the current directory, `SystemRoot`,
`WINDIR`, or `PSHOME` to find the parent interpreter, never substitutes
`pwsh.exe`, and never launches the interpreter as a probe. Binding the location
does not authenticate the file: Netsuke does not verify an Authenticode
signature, and the usual resolution-to-launch race remains.

Scalar commands and scripts each receive a fresh PowerShell process. A `shared`
command list receives one PowerShell process: entries run in declaration order,
and each generated entry is followed immediately by a `$LASTEXITCODE` check;
shared lists retain the existing PowerShell error policy. Later entries see
PowerShell variables, `$env:` assignments, and locations left by earlier
entries. With `command_isolation: isolated`, Netsuke starts a fresh
`powershell.exe` for each entry from the action's unchanged working-directory
and environment baseline. The parent, which is the bound absolute interpreter,
launches each child from its own `$PSHOME` directory, so the child is the same
Windows PowerShell installation. Each child passes through native stderr from
successful commands and applies a default `ErrorAction` of `Stop` to cmdlets.
An immediate `$LASTEXITCODE` check stops on a non-zero native status, and a
successful `exit` ends only that child. Cmdlet errors also fail the recipe. In
both modes, an entry remains opaque recipe text, so multiple native commands
separated by semicolons inside one entry are not checked individually. State
does not cross action or target boundaries.

A `shared` list is parsed by PowerShell as one script, so every entry must end
at a neutral lexical boundary. Netsuke rejects an entry that leaves a single-
or double-quoted string, here-string, block comment, or `$()` substitution
open, or that ends in a backtick escape that would consume text from the next
entry. The diagnostic names the entry and the region. Close the region inside
its entry and keep the marker at an unquoted site: merging the entries alone
does not help when the merged text still places `{{ ins }}` or `{{ outs }}`
inside the region. This boundary check does not apply to `isolated` lists,
whose entries are separate scripts, but isolation does not repair an incomplete
entry: each isolated entry must be syntactically complete on its own.
PowerShell starts a block comment only where a token can begin, so a `<#`
inside an argument is literal text. A backtick-escaped separator does not end
the argument token either, so a `<#` after one is not a comment opener; an
entry that contains one is accepted, but a marker that follows it in the list
is refused rather than guessed at. A `#` after an escaped separator is not a
line-comment boundary for the same reason, so the text after it stays ordinary
argument text and an open quote there is reported by the unfinished-region rule
above. A `<` that a backtick escapes is argument text too. The check is not a
complete PowerShell parser.

Use PowerShell syntax in the default route. `$name` is a PowerShell variable and
`$env:NAME` reads an environment variable. PowerShell parses the braced
variable name in `${VAR:-default}`, but does not perform POSIX default-value
expansion. Recipe text is protected from Ninja dollar expansion, so write
ordinary PowerShell dollars rather than `$$`. The rendered `{{ ins }}` and
`{{ outs }}` paths use literal, single-quoted PowerShell arguments; an
apostrophe is doubled, so `O'Brien.txt` becomes `'O''Brien.txt'`. Netsuke also
rejects a marker immediately beside any PowerShell single-quote character,
including typographic forms, or another marker: standalone single-quoted
literals could merge with adjacent string or argument text. Build and
default-target paths containing spaces are escaped for Ninja before recipe
generation, so `{{ outs }}` can name a whitespace-containing output. Quote
every other path and argument with PowerShell syntax; arbitrary rendered Jinja
text is not shell-quoted.

Recipes that fit within Windows' 32,766-character command-line safety limit use
the encoded `powershell.exe` invocation described above. Larger scalar
commands, scripts, and command lists up to 1 MiB use Ninja's `rspfile` and
`rspfile_content` bindings, so recipe text is not truncated by the Windows
command-line limit. Larger recipes are rejected before Netsuke allocates their
UTF-16LE and Base64 payload. Each Ninja edge derives a unique response-file
name from `$out`; Ninja creates a unique `.ps1` file in the edge's working
directory containing an ASCII PowerShell bootstrap and the Base64 UTF-16LE
recipe payload. The command invokes the same bound absolute interpreter with
`-File "$rspfile"`, so the large-recipe transport does not reintroduce a search
for `powershell.exe`. The bootstrap removes its own `$PSCommandPath` in a
`finally` block, including when the recipe succeeds or fails. Query-only
generation emits these bindings but does not create files. Response-file setup
failures are reported by Ninja as execution errors.

An isolated PowerShell list also encodes each entry for its child process.
Ninja generation rejects child command lines that already exceed 32,766
characters, and the parent checks the expanded `$PSHOME` executable path before
launching each child. If that path takes the final command line over the limit,
the parent reports the entry and measured length, then stops. The 1 MiB limit
applies to the complete parent script, including its encoded child payloads. On
Unix and the Windows Bash route, isolated entries use subshells instead of
PowerShell child processes.

Ninja turns a failed recipe into its own non-zero result, and `netsuke` returns
failure after forwarding Ninja's output. The CLI contract distinguishes success
from failure; it does not promise to return the recipe's exact child value. A
Ninja program that cannot be started is a separate fault, reported before any
recipe runs; see [Interpret failures](#interpret-failures).

### What a static reader may rely on

- Isolated entries start with the action's working directory and environment on
  every route.
- In shared mode, state changed by `cd`, `Set-Location`, assignments, or shell
  variables reaches later entries in that action.
- State never crosses action or target boundaries.
- Recipe text remains dialect-specific, and POSIX `${VAR:-default}` expansion
  is unavailable on the default Windows PowerShell route.

Quality gates that need an entry's command and directory to be independently
auditable should use `command_isolation: isolated` and avoid shell-specific
defaults in recipes that may run on different routes. Structured commands with
literal per-unit `cwd` fields are proposed in
[RFC 0009](rfcs/rfc-0009-structured-command-working-directories.md); they are
not shipped behaviour.

### Use Bash on Windows

To retain POSIX interpretation on Windows, explicitly select a Git
Bash-compatible runtime:

<!-- tested-example: guide-windows-bash-compatibility -->

```powershell
choco install git --yes --no-progress
$env:PATH = "C:\Program Files\Git\bin;$env:PATH"
$env:NETSUKE_WINDOWS_SHELL = "bash"
netsuke build
```

MSYS2 Bash is also supported when `bash.exe` is on `PATH`. Before `build` or
Ninja-tool execution, Netsuke checks this selection. If `bash.exe --version`
cannot run, it stops with the selected path, probe status, and bounded output.
Netsuke searches `PATH` from left to right and uses that same absolute
executable for the probe and generated build commands. It does not fall back to
an executable outside `PATH` when the selected runtime fails. This is an
explicit trust decision: the first `bash.exe` on `PATH` is selected even if a
working directory or an earlier `PATH` entry places an untrusted file there, so
control `PATH` for the whole `netsuke` invocation. `generate` performs the same
lookup and writes the absolute path into the saved plan; without a resolvable
`bash.exe` it fails with a missing-runtime diagnostic and writes no unbound
plan. `help targets` does not require Bash. In CI, install Git explicitly,
prepend its `bin` directory to `PATH`, set `NETSUKE_WINDOWS_SHELL=bash`, and
launch Netsuke normally from a `pwsh` step; do not rely on a workflow-wide
`shell: bash` setting.

### How command lists run on Unix and Bash

For the Unix default and the explicit Bash route, each list entry is evaluated
inside its own brace group and the groups are joined with `&&`. The entry is
passed to `eval` as a shell-quoted payload, so an inline `#` comment or a
trailing control operator such as `&` cannot consume the generated group's
closing boundary. In `shared` mode, brace groups run in the current shell
rather than a subshell, so a changed working directory, environment assignment,
or shell variable can be used by later entries. In `isolated` mode, each
brace/eval wrapper runs inside a subshell and its state changes do not reach
later entries. A failed entry stops the chain, and the diagnostic identifies
the generated action and one-based list-entry positions. When the runner
resolves one output target, its name follows the entry index:

<!-- tested-example: guide-command-list-failure-unique-diagnostic -->

```text
netsuke command-list failure: action HASH, entry 2 (target "check-fmt")
```

When identical actions belong to more than one target, the diagnostic lists
sorted candidates:

<!-- tested-example: guide-command-list-failure-ambiguous-diagnostic -->

```text
netsuke command-list failure: action HASH, entry 2 (targets "check-fmt", "lint")
```

Target names are escaped for readable diagnostics and capped at 64 UTF-8 bytes,
including their quotes and the visible `…` marker when shortened. Ambiguous
diagnostics show at most three sorted candidates, then `and N more` when
additional matches exist. If no target resolves, including when the invocation
has no index, the diagnostic keeps the marker-only form:
`netsuke command-list failure: action HASH, entry 2`. The brace-group and
`eval` wrapping, and the background-job and `exec` limits listed under
[Review the safety boundary](#review-the-safety-boundary), apply only to the
Unix renderer and the explicit Windows Bash compatibility route; the Windows
PowerShell route uses its native-command and error checks instead. PowerShell
command-list recipes emit no attribution marker.

### Write scripts

On Unix and the explicit Windows Bash route, a `script` reaches its interpreter
byte for byte, including literal backslash sequences. The transport preserves
bytes; it neither adds nor removes shell quoting. Text the script already
protects therefore stays protected: a single-quoted literal such as
`'\047;>injected;#'`, a path inserted through `{{ ins }}` or `{{ outs }}`,
which Netsuke quotes, and a value encoded with `shell_quote` all reach the
interpreter unchanged, so none of them becomes a quote, an escape, or a
redirect. Raw `env()` output and other Jinja values outside shell quotes are
ordinary script text: a semicolon or redirect operator in such a value is shell
syntax, so encode it with `shell_quote` when it must stay inert. Two byte
values cannot cross the transport, so Netsuke rejects a carriage return or NUL
in script text before writing Ninja. The wrapper's final interpreter is
`/bin/sh -e`, even when the Windows Bash compatibility route supplies the outer
`bash.exe`; write POSIX script text on both routes. Values encoded with
`shell_quote` still belong in unquoted argv position, as described in
[Quote values in recipe text](#quote-values-in-recipe-text).

Legacy recipes remain shell strings in v0.1.x. The structured command blocks
and argv templates proposed in
[RFC 0001](rfcs/rfc-0001-structured-command-blocks-and-argv-templates.md) for
v0.2.0 are intended to remove this shell-selection, quoting, path, variable,
and exit-semantics ambiguity. They do not change the v0.1.x contract described
here.

### Targets, inputs, and dependencies

A target supports these fields:

- `name`: one output path or a list of output paths.
- `rule`, `command`, or `script`: exactly one recipe for work that has its own
  execution step. An action or target with a non-empty `deps` list may omit a
  recipe to form a dependency-only aggregate; this is preferred over a no-op
  `command: ":"`.
- `sources`: explicit inputs. They affect freshness and become `{{ ins }}`.
- `deps`: implicit dependencies. They affect freshness but do not become
  recipe arguments. Declare them on each target; reusable rules reject `deps`.
  The planned rule-level `deps_from` contract is not implemented in v0.1.0.
- `dependency_order`: scheduling policy for the `deps` list. `parallel` is the
  default; `serial` runs a list with more than one dependency in declaration
  order.
- `order_only_deps`: ordering dependencies. Their changes do not rebuild the
  dependent target.
- `vars`: values that override global variables for this target. The `env`
  and `glob` restriction above applies here too.
- `phony`: marks a logical target that does not represent a file. The recipe
  runs whenever the target is requested, and a file or directory with the same
  name neither suppresses it nor is removed by `netsuke clean`.
- `always`: forces the recipe to run whenever the target is requested, even
  when its inputs and output are unchanged. The edge compares the output's
  modification time afterwards, so a recipe that leaves that time unchanged
  still prunes downstream work that depends only on this output; a dependant
  with another changed input can still run.
- `console`: selects Ninja's serial console pool for this executable action or
  target. It defaults to `false` and is unavailable to dependency-only
  aggregates.
- `description`: an optional human-readable summary of the public operation
  the target performs. It is discovery metadata shown by
  `netsuke help targets`; it never replaces a referenced rule's `description`
  in Ninja progress output.
- `command_isolation`: `shared` (the default) or `isolated`, beside a `command`
  list; see [Run several commands in order](#run-several-commands-in-order).
- `foreach` and `when`: manifest-time generation and filtering; see
  [Generate targets with `foreach` and `when`](#generate-targets-with-foreach-and-when).

`name`, `sources`, `deps`, and `order_only_deps` accept either one string or a
list of strings. Entries in `actions` take the same fields.

See
[Dependency and build-graph semantics](#dependency-and-build-graph-semantics)
for how these fields participate in cycle detection.

### Quote values in recipe text

Netsuke quotes paths inserted through `{{ ins }}` and `{{ outs }}`. Other Jinja
values render as ordinary command text and are not automatically shell-quoted.
Use the `shell_quote` filter to encode one value as a single shell word, and
`shell_join` to encode a list as a command line. Both take a `dialect` of `sh`
or `powershell` and otherwise use the dialect implied by the recipe's shell, so
the default differs between Unix and Windows; pin `dialect` when the generated
text must be byte-stable. Both are correct only in unquoted argv position. See
[Build shell recipe text](stdlib-yaml-and-jinja-guide.md#build-shell-recipe-text)
for the full contract, and
[Windows legacy recipe contract](#windows-legacy-recipe-contract) for why the
default differs.

`shell_join` stops at a fixed 1 MiB ceiling on the encoded command line it
builds. A join that would exceed the ceiling fails with the
`netsuke::jinja::shell::join_limit` diagnostic, which names the ceiling and the
member that could not fit without repeating that member's content. The ceiling
is part of the filter rather than of the configurable manifest budgets, so it
applies equally to `help targets` and to build rendering.

### Rely on phony and always work running

An executable `actions` entry and a target with `phony: true` declare that the
name is not a file. Netsuke publishes that name to Ninja as a native `phony`
alias over a generated output beneath `.netsuke/phony`, so:

- the recipe runs every time the target is reached, including after a
  successful run;
- a file or directory with the same name cannot make the target look up to
  date, and the recipe may itself write a path with that name;
- `netsuke clean` leaves a user path of that name in place and removes the
  generated output instead;
- a recipe may write a nested output such as `build/report`. Ninja creates the
  parent directories of the outputs it sees on an edge, and Netsuke's
  translation to Ninja moves the recipe onto a hidden output, so the generated
  plan creates the declared outputs' parent directories just before that recipe
  runs. Preparation belongs to the edge, so a target the build does not reach
  creates nothing, and a prerequisite that creates the same directory still
  runs first.

A dependency-only aggregate — an entry whose `deps` are its whole operation —
is already a native `phony` node and gets no generated output, so the bullets
above describe executable actions and targets only.

A target with `always: true` and no `phony` flag keeps its declared output, so
it may produce a real file. Netsuke makes its edge permanently dirty, so the
recipe runs every time the target is reached, even when its inputs and output
are unchanged. Afterwards the edge compares the output's modification time.
When the recipe leaves that time unchanged, Ninja's `restat` setting, which
re-checks an output after its recipe runs, stops the unchanged output from
forcing its dependant; a dependant with another changed input can still run.
Rewriting the file normally updates its time and rebuilds the dependants; a
recipe that restores the original modification time still lets `restat` skip
them. A target that sets both `always: true` and `phony: true` takes the phony
lowering instead: its recipe runs under a hidden output, `restat` is not
rendered, and no downstream pruning follows from an unchanged same-named file.

Both lowerings depend on a shared force node, `.netsuke/phony/force`, whose
dirtiness is its absence from disk. `netsuke build` removes any file,
directory, or symbolic link left at that path before it invokes Ninja, and
warns when it does, so a stray path cannot quietly stop forced work. Removal
happens only through a real directory: if `.netsuke` or `.netsuke/phony` is a
symbolic link or another kind of entry, the build refuses instead of following
it. The build also refuses the removal when a declared path resolves to that
node or its namespace — an absolute path, a `..` path that returns to the
working directory, or a symbolic-link alias — because removing the entry would
destroy the output the manifest named.

**Running a generated file by hand.** `netsuke generate` leaves
`.netsuke/phony/force` alone: writing the plan never removes the node, so
running the generated file by hand requires that path to be absent. Before
removing it manually, confirm that `.netsuke` and `.netsuke/phony` are real
directories: a symbolic link there would send the removal somewhere else, and
the build refuses rather than following one. `.netsuke/phony` is reserved
generated state, and `.netsuke/phony/force` may hold entries the selected
`--file` manifest never names — inspect them and preserve anything not created
by the current task before removing the path. Then check the selected `--file`
manifest and every declared path the manifest names — outputs, inputs, implicit
dependencies, and order-only dependencies — against the node the way the build
does. An absolute spelling, a `..` path that returns to the working directory,
and a symbolic-link alias all resolve to the same node; if any of them names
the force path or a directory above it, do not remove it, because the removal
destroys that file or manifest rather than generated state.

The flags are independent. An entry in `actions` is implicitly phony and not
always; it may also set `always: true`, though the phony lowering already runs
it every time it is reached. A dependency-only aggregate — an entry whose
`deps` are its whole operation — is phony whatever its own `phony` flag says.

See
[ADR-0084](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md)
for the generated statement shapes and the rejected alternatives.

### Stream long-running output with the console pool

Set `console: true` on a long-running or interactive action or target, such as
`lint` or `test`, when its output should appear as it runs:

<!-- tested-example: guide-console-target -->

```yaml
netsuke_version: "1.0.0"
targets:
  - name: lint
    command: cargo clippy --all-targets
    console: true
```

Ninja's console pool is available from Ninja 1.5. It runs console-pool edges
one at a time in one invocation. While one such edge runs, Ninja buffers
progress and output from other edges, so enabling the field can reduce parallel
build throughput.

Ninja inherits rule bindings by edge, so a rule that sets `pool = console`
would otherwise put every edge generated from it in the console pool. Netsuke
generates the console binding per edge and clears an inherited rule-level
binding on edges that did not opt in, so a shared rule does not widen console
scheduling: only the edges the manifest selected with `console: true` run in
the console pool.

Outside JSON mode, Netsuke forwards Ninja output as it reads it. Netsuke does
not provide a pseudo-terminal: the recipe sees a pipe, and visibility still
depends on the recipe flushing its own output. JSON mode suppresses subprocess
output so that diagnostics remain parseable.

### Run direct dependencies serially

Actions and targets both accept `dependency_order`. Omit it, or set it to
`parallel`, to retain Ninja's ordinary concurrent scheduling. Set it to
`serial` when the direct `deps` list is an ordered workflow:

<!-- tested-example: guide-serial-dependency-order-manifest -->

```yaml
netsuke_version: "1.0.0"

actions:
  - name: check-fmt
    command: "echo checking format"
  - name: lint
    command: "echo linting"
  - name: test
    command: "echo testing"
  - name: all
    dependency_order: serial
    deps:
      - check-fmt
      - lint
      - test

targets:
  - name: release-notes
    command: "echo preparing release notes"
  - name: release
    command: "./package-release"
    dependency_order: serial
    deps:
      - check-fmt
      - test
      - release-notes
```

The `all` action has no recipe because its dependencies are the complete
workflow. Netsuke lowers it to a native Ninja `phony` node, so it has no shell
no-op of its own.

For a serial list, Netsuke starts each direct dependency only after the
preceding one succeeds. If an earlier dependency fails, later dependencies in
that list do not start through the serial path. Repeated or shared dependencies
are still owned by the one Ninja invocation and execute at most once.

Serial ordering applies only to the direct `deps` list. It does not serialize
`sources`, `order_only_deps`, or unrelated work. An independently requested or
otherwise reachable later dependency can still start through that separate
path; use a dedicated aggregate action when the whole workflow must share the
same ordered entry point.

A _dyndep_ file is a small side file Ninja reads during the build to learn
extra dependencies; Netsuke calls the ones it generates _sidecars_. Netsuke
uses Ninja's `dyndep` support for serial lists with two or more dependencies,
and generated builds containing staged serial ordering require Ninja 1.10 or
newer. Each staged dependency appears in the generated file as a relay phony
that carries the real dependency, alongside the gate phony and the
sidecar-producing phony. The indirection is deliberate: it keeps the generated
build clear of an upstream Ninja scheduler crash that revealing a real
dependency directly can trigger, depending on graph shape rather than Ninja
version. Relay paths are generated state beneath `.netsuke/serial`, like the
gates; manifest authors need not name them.

`netsuke generate`, `build`, and `clean` materialize the generated sidecars
under `.netsuke/dyndep` in the effective working directory before writing or
invoking the generated Ninja file. The sidecars are immutable and
content-addressed. Each sidecar-capable command retains the current bundle,
then at most 32 obsolete `.dd` files and 1 MiB of obsolete `.dd` bytes. Stale
`.tmp` files are removed while the exclusive sidecar-directory lease is held.
Retention errors show control characters in file names as visible escapes. For
example, a newline appears as `\n`. `build` and `generate` prune after
materialization; `clean` prunes only after successful `ninja -t clean`, and
does not prune when clean fails.

For its dyndep state, Netsuke refuses to use `.netsuke` or `.netsuke/dyndep`
when either is a symbolic link, a Windows junction, or not a directory.
Retention never deletes through such an alias, and the command fails with an
error naming the offending path. The other contents of `.netsuke` — the fetch
cache, command tempfiles, and the serial gates Ninja writes — are not checked,
so the refusal covers the sidecar directory rather than the whole namespace.
`build` and `generate` check the directory before they run Ninja or write
output, and `clean` publishes its sidecars before invoking `ninja -t clean`, so
a command carrying sidecars refuses before doing any work. A bundle with no
sidecars checks the directory only at retention: `build` and `generate` still
check before their own work, but `clean` prunes after `ninja -t clean`, so a
sidecar-free `clean` may already have removed its declared build outputs when
it reports the alias. Replace the alias with a real directory before retrying.
This protects unrelated files that a project-supplied alias could otherwise
make look like disposable cache entries. The `--directory` root itself may be a
symbolic link; only the generated-state components beneath it are checked.

An older arbitrary manifest written with `generate --output` may lose its
referenced sidecars after a later command. Regenerate that manifest before
using it if retention has removed any of its sidecars.

Do not use `.netsuke/serial`, `.netsuke/dyndep`, or `.netsuke/phony` in any
manifest path. Those paths must not occur in any user graph path, including
outputs, inputs, implicit dependencies, order-only dependencies, and default
targets; they are reserved for Netsuke-generated gates, sidecars, and the
hidden outputs and force node of phony work. A spelling that folds into one of
those namespaces, such as `./.netsuke/phony/force`, is rejected during
generation. The comparison ignores ASCII case, so `.NETSUKE/PHONY/force` is
refused too: a case-sensitive volume would treat it as an ordinary path while a
case-insensitive one resolves it to the reserved tree. Before it publishes
dyndep sidecars, prunes obsolete ones, or clears the force node,
`netsuke build` also resolves every path it owns — the declared paths and the
selected `--file` manifest — against the working directory, so an absolute
path, a `..` path that re-enters the workspace, a symbolic-link alias, or a
dangling alias is refused rather than deleted. `netsuke generate` and the Ninja
tools such as `netsuke clean` run the same refusal before they publish sidecars
or remove anything, so every command that writes generated state or deletes
build outputs holds the same guarantee.

When migrating an existing manifest, see the
[v0.1.0 migration guide](v0-1-0-migration-guide.md#opting-into-serial-dependency-ordering)
for the opt-in syntax, Ninja version requirement, and generated-state
reservation.

### Dependency and build-graph semantics

A dependency cycle exists when a build step must wait, directly or through
other steps, for itself. `sources`, `deps`, and `order_only_deps` all
participate in cycle detection: each names work that must be ready before a
target can run. Order-only dependencies do not trigger a rebuild when they
change, but they still have to be built first.

Netsuke checks the whole manifest before generating Ninja, including targets
that are not requested as defaults. A cycle in an unrequested part of the
manifest is rejected even if a particular Ninja invocation would never reach
it. This keeps `generate` from emitting a build file with a latent cycle.

Every path in a multi-output `name` identifies the same build step. A
dependency on any of those paths therefore reaches that step for cycle
detection. A dependency path that no target produces is treated as an existing
file; it does not add a graph edge and cannot close a cycle. The internal Rust
IR follows the same rule for both explicit and implicit outputs. A target or
action's `dependency_order: serial` controls how its direct `deps` list is
scheduled; it does not add a dependency edge.

The following manifest is rejected during IR generation because its order-only
edge closes a cycle:

<!-- tested-example: guide-order-only-cycle-manifest -->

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

Running `netsuke generate` reports
`Circular dependency detected: ["headers.stamp", "tool", "headers.stamp"].`
before it emits Ninja text. The same diagnostic structure is available in JSON
mode. See
[ADR-0068](adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md) for
the decision and its compatibility notes.

### Build a graph directly

Skip this section when writing a `Netsukefile`: nothing here is reachable from
a manifest. It records how the manifest contracts above appear to Rust callers
that construct the build graph themselves, an unstable interface described in
the [developers' guide](developers-guide.md).

Library callers that generate plans directly use the same Windows interpreter
contract. A bound interpreter is an `InterpreterExecutable`; passing one to
`generate_with_interpreter` or `generate_bundle_with_interpreter` renders the
trusted absolute path in place of the logical name. Generating Bash commands on
any platform, or PowerShell commands on a non-Windows platform, requires one of
those bindings and otherwise fails with
`NinjaGenError::InterpreterBindingRequired`. See the
[v0.1.0 migration guide](v0-1-0-migration-guide.md#bind-the-interpreter-through-the-rust-api)
for the call shape.

A `BuildGraph` built directly must also key every action and every
`BuildEdge.action_id` with a non-empty `[a-zA-Z0-9_.-]+` identifier. Generation
rejects any other value with `NinjaGenError::InvalidActionId` before writing
output. An executable action keyed `phony` is rejected the same way because
Ninja already defines that built-in rule; a dependency-only action keyed
`phony` is accepted, since it emits no rule and its edges use the built-in one.
A programmatic caller migrating an affected graph must rename the
`BuildGraph.actions` key and every `BuildEdge.action_id` that references it
together. Manifest lowering already generates conforming lowercase SHA-256
keys, so manifests are unaffected.

`HtmlRenderer` lays out at most 100,000 edges and 200,000 node and
default-target references. Rendering a larger `GraphView` directly fails with
`GraphRenderError::Io`, whose source has the kind
`io::ErrorKind::InvalidInput`, before anything is written. Path and description
text is not limited, so check its size before rendering a view from an
untrusted source.

A `depfile` on an executable phony action is a rule binding, so the hidden
statement inherits it. The recipe can only name its declared output:
`{{ outs }}` is lowered from the declared names during graph construction, and
`$out` is a literal shell variable, as for every other recipe. The hidden
statement names a path the recipe cannot write, so Makefile-style loading would
refuse a depfile whose target is the public name. When the action binds no
`deps` of its own, Netsuke adds `deps = gcc` to the hidden statement, so Ninja
records the depfile's inputs against the hidden output in its dependency log
and they order later builds. An action that binds `deps = gcc` itself keeps
that binding and records the depfile the same way; `deps = msvc` reads
`/showIncludes` output instead and does not read a depfile. The first build has
no recorded inputs yet, so discovery starts with the run that writes the
depfile. The manifest loader never sets `Action.depfile` or
`Action.deps_format` in this release, so this description applies only to
programmatic IR construction.

A Rust caller that builds the IR directly can also let the recipe name the
hidden path. Set `Action::names_hidden_output` to `true` and read the reserved
`NETSUKE_PHONY_OUT` environment variable: `"$NETSUKE_PHONY_OUT"` on POSIX and
Bash, `$env:NETSUKE_PHONY_OUT` on PowerShell. Netsuke renders that action's
recipe again with a generated prelude that assigns and exports the variable for
the edge, and writes the result as an edge-level `command`, so the rule itself
stays shared with every other edge of the action. A recipe such as
`printf '%s: generated.h\n' "$NETSUKE_PHONY_OUT" > deps.d` then writes a
depfile whose primary target is the path Ninja compares against, which matters
when the tool that writes the depfile derives its target from the output path
it was given. The translation above already records such a depfile, so the
reference is not what orders the producer; it makes the recorded target correct.

The opt-in fails closed. Generation refuses an opted-in action attached to an
edge that cannot carry a hidden output — a non-phony edge, a dependency-only
action, or an edge with no **explicit** output — with
`NinjaGenError::HiddenOutputUnavailable`, which names the action and the edge's
outputs. An executable phony edge whose outputs are all implicit is refused
too: its public alias would begin with an empty output list, which Ninja's
parser rejects.

The `depfile` path itself stays literal: a `depfile` of `$out.d` names the file
`$out.d`, not a path relative to the output, so every edge that writes one
needs a path unique to it. A typed hidden-output-relative depfile binding is
follow-up work.

Callers that build the IR directly select the same scheduling through
`BuildEdge::output_visibility`: `EdgeOutputVisibility::Immediate` behaves as
`console: true` for that edge, and `EdgeOutputVisibility::Buffered` behaves as
omitting the field. The edge decides, not the action: setting `Action::pool` to
`console` on its own no longer selects the pool, because a `Buffered` edge
clears the inherited binding. A caller that relied on the action pool must set
`output_visibility` to `Immediate` to keep console scheduling. `Action::pool`
is a separate IR field with no manifest counterpart; a custom pool on an action
whose edge selects the console pool is rejected at generation time, so clear
the pool or set it to `console`. Rust callers see those rejections as
`NinjaGenError::ConsolePoolConflict` for the conflicting pool and
`NinjaGenError::ConsoleDependencyOnly` for a dependency-only edge that asked
for console scheduling; both name the offending edge's first explicit output.

A caller that projects a `BuildGraph` for display uses
`netsuke::graph_view::GraphView`. Its two constructors differ in what they do
with a graph that is too large. `GraphView::try_from_build_graph` measures the
graph first and returns a `GraphViewError` if it exceeds 100,000
dependency-to-output edges, 200,000 node and default-target references, or 32
MiB of modelled projection bytes. The byte measurement charges every path for
each node and edge that repeats it, a fixed 64 bytes for each edge and for each
node or default-target reference, and the action identifiers and descriptions.
It counts a copy of the identifier and description for every output, because
each node owns its strings, so a graph that `netsuke graph` accepts can still
be refused here. The error's variants are `TooManyEdges`, `ReferenceOverflow`
and `ProjectionTooLarge`; each carries the `required` size, the `limit` it
exceeded and a localized `message`. `GraphView::from_build_graph` applies no
limit and never fails; use it only for graphs whose size the caller already
controls. See the
[v0.1.0 migration guide](v0-1-0-migration-guide.md#graph-view-projection-limits)
for the comparison with the `graph` command.

## Use Jinja safely

Jinja expressions are allowed in renderable string fields, including variables,
target fields, and rule recipes. Structural Jinja blocks cannot reshape the
YAML document. Use the dedicated `foreach` and `when` keys for manifest-time
expansion.

### Generate targets with `foreach` and `when`

The next complete manifest creates two targets and excludes the disabled item:

<!-- tested-example: guide-foreach-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  reports:
    - daily
    - weekly
    - disabled

targets:
  - foreach: reports
    when: item != 'disabled'
    name: "{{ item }}.txt"
    command: "echo {{ index }} > {{ outs }}"

defaults:
  - daily.txt
  - weekly.txt
```

Each expansion receives `item` and a zero-based `index`. Target-local variables
take precedence over global variables, and iteration values take precedence
over both.

`when` is evaluated while Netsuke loads the manifest. It does not create a
runtime branch. Runtime decisions belong in a command or script.

Top-level actions support the same `foreach` and `when` keys.

Expansion keeps each entry's fields in the order they were written, so a
manifest that also contains an unknown field reports the first unknown field in
authoring order.

### Diagnose manifest expansion

Pass `--verbose` to a normal manifest-loading command to inspect manifest-time
filtering. Netsuke emits a debug event with the exact number of filtered
targets and actions, including entries whose metadata is not retained. It also
emits at most 64 per-entry events for each expansion. The aggregate event's
`omitted_filtered_entries` field reports how many additional filtered entries
were excluded from those bounded records.

Normal manifest loading also records these aggregate counters:

- `netsuke_manifest_filtered_targets_total`
- `netsuke_manifest_filtered_actions_total`
- `netsuke_manifest_omitted_filtered_entries_total`

The counters have no labels and never contain raw manifest values.

Each retained event contains only the entry's `section`, an eight-character
`entry_name_hash`, an optional zero-based `iteration_index`, and the byte
length of its `when_expression` in `when_expression_len`. Raw entry names,
`foreach` item values, and `when` expressions are never emitted. Manifest query
loading, including `netsuke help targets`, remains side-effect-free and emits
neither these expansion events nor expansion metrics.

### Discover files with `glob`

`glob(pattern)` expands a shell-style pattern to the sorted list of matching
files while Netsuke loads the manifest, so the results become part of the
static build graph. It pairs naturally with `foreach` to generate one target
per matched file; a target list such as `foreach: glob('src/*.c')` produces one
expansion per matching source.

Matching is case-sensitive. `*` and `?` do not cross directory separators; use
`**` to descend into subdirectories. Directories are excluded, so only files
are returned. Relative patterns resolve against the directory containing the
manifest — the workspace root — independent of the directory Netsuke is invoked
from, so `glob('src/*.c')` in a `Netsukefile` at the project root matches
`<project>/src/*.c`. The [quick-start guide](quickstart.md) shows a complete
runnable example.

Patterns may be absolute or relative to the manifest directory, including
parent-relative patterns such as `glob('../shared/*.h')`. Relative results
retain their pattern-relative spelling after Netsuke removes the workspace
base; absolute patterns remain absolute. Expansion is scoped to the pattern's
longest literal directory prefix — the text up to the first `*`, `?`, `[` or
`{`, trimmed back to the last separator, so `src/` for `src/**/*.c`. If that
prefix does not exist, or names something that is not a directory, the call
returns an empty list rather than failing. A symbolic-link literal prefix, such
as `src/link/*.c`, cannot establish the capability and causes expansion to
fail. A match is skipped rather than reported as an error when the metadata
lookup cannot resolve a symbolic link — the match itself or a directory reached
on the way to it — because it is unreadable within the prefix, dangling, or
resolves outside that prefix. A cyclic symbolic link is reported as an error
rather than skipped, since it describes a broken tree rather than a missing
file.

Patterns with unmatched braces are rejected during validation. When an opening
brace remains unclosed, the diagnostic points to the outermost unmatched
opening brace; an unmatched closing brace is reported at that closing brace.

The Jinja helper rejects a matched path unless it can be inserted as one
portable unquoted shell word. ASCII letters, digits, `/`, `:`, full stop,
underscore, and hyphen are accepted; whitespace, control characters, and shell
punctuation are rejected. This prevents an untrusted checkout filename from
becoming shell syntax when `item` is interpolated into a `command` or `script`.
A comma is rejected because PowerShell cmdlet argument parsing treats a bare
comma as an array separator, so an accepted filename could introduce another
argument into a trusted recipe. `glob()` fails the whole expansion when any
match contains a comma, and the `shell_quote` and `shell_join` helpers cannot
rescue a path that `glob()` has already rejected; rename such files instead. On
Unix, a matched filename that contains a literal backslash makes `glob()` fail
with this shell-quoting error; the backslash is preserved rather than rewritten
into a directory separator.

### Define reusable macros

Macros return rendered text and can accept default arguments:

<!-- tested-example: guide-macro-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  greeting: Hello

macros:
  - signature: "say(name, punctuation='!')"
    body: "{{ greeting }}, {{ name }}{{ punctuation }}"

targets:
  - name: greeting.txt
    command: "echo '{{ say('Netsuke') }}' > {{ outs }}"

defaults:
  - greeting.txt
```

#### Call another macro from a macro

A macro body can call another manifest macro. Pass a call block when the callee
needs the caller's rendered body:

<!-- tested-example: guide-macro-call-block-manifest -->

```yaml
netsuke_version: "1.0.0"

macros:
  - signature: "decorate()"
    body: "[{{ caller() }}]"
  - signature: "shout()"
    body: "{% call decorate() %}X{% endcall %}"

targets:
  - name: greeting.txt
    command: "echo '{{ shout() }}' > {{ outs }}"

defaults:
  - greeting.txt
```

A call block reaches the callee only when the callee is defined **before** the
macro that calls it. Imports run in manifest order, and `MiniJinja` captures a
macro's free names when it builds the caller. An earlier callee is captured in
the caller's render state, so the call block works. A later callee resolves to
the global fallback instead. The fallback starts a fresh render state, which
cannot carry the call block, so loading the manifest fails with
`invalid operation: cannot call this macro. template state went away.`

Netsuke adds a hint naming the remedy. When the failure is a definition-order
fallback, move the callee's entry above the caller's entry. A plain call
without a call block works in either order. A macro that calls itself keeps its
own name bound, so recursion works and is bounded by the engine's recursion
limit and the manifest resource budget.

Expression-form `when` clauses are evaluated without the import prelude, so a
macro invoked from `when` always uses the global fallback. Reordering does not
help there: avoid a call block in a macro reached that way, whichever order the
definitions use. A call block a macro makes to itself stays inside one fallback
state and still renders.

### Select optional tools

`which(name, **kwargs)` returns an executable path and fails when the command
is absent. The same helper is also available as a filter.

On Windows, a name without an extension is matched against the effective
`PATHEXT`, the same list the shell uses — so `which('cargo')` finds `cargo.exe`
provided `.exe` is among those entries. A custom `PATHEXT` may legitimately
omit it, in which case it is not a candidate.

`PATHEXT` falls back to the built-in list only when it is unset or when no
entry survives normalization — that is, every entry is empty or whitespace. Any
other value is used as given, however unusual. The built-in list, in order:

`.com`, `.exe`, `.bat`, `.cmd`, `.vbs`, `.vbe`, `.js`, `.jse`, `.wsf`, `.wsh`,
`.msc`

The fallback exists because an empty effective list would match nothing and
report every command missing. Entries are matched case-insensitively and tried
in the order the list gives them. A name that already carries an extension is
used as written.

`command_available(name, **kwargs)` returns a boolean and is better for
complementary branches:

<!-- tested-example: guide-command-available-manifest -->

```yaml
netsuke_version: "1.0.0"

actions:
  - name: test-fast
    command: "cargo nextest run"
    deps:
      - config/test-profile.toml
    when: command_available("cargo-nextest")

  - name: test-fast
    command: "cargo test"
    deps:
      - config/test-profile.toml
    when: not command_available("cargo-nextest")

targets: []

defaults:
  - test-fast
```

Netsuke evaluates both guards while loading the manifest, without running
either recipe, so exactly one `test-fast` action enters the build graph. The
selected action's `deps` become Ninja implicit dependencies: changes to
`config/test-profile.toml` make the action stale, but the path is not appended
to `cargo nextest run` or `cargo test` as a recipe argument.

Both helpers accept:

- `all=true`: return all `which` matches. It does not change the boolean result
  from `command_available`.
- `canonical=true`: canonicalize matching paths.
- `fresh=true`: bypass the resolver cache for this lookup.
- `cwd_mode="auto"|"always"|"never"|"workspace-recursive"`: choose the
  executable search domain. `auto` searches only `PATH` entries, including
  empty components in a non-empty `PATH`; it reports the command missing when
  `PATH` is empty or unset. `always` prepends the workspace root/current
  directory, `never` excludes it, and `workspace-recursive` explicitly scans
  the workspace tree after the normal `PATH` pass. Recursive search can resolve
  a checkout-controlled executable, so use it only when that trust boundary is
  intended.

### Read environment variables with `env`

The `env(name)` function reads one environment variable, and
`env(name, default='...')` supplies the value to use when it is absent. A
present variable always takes precedence over the default. An empty string is a
present value, so it yields `''` rather than the default. The default is
consulted only for a missing variable: a non-Unicode value is still an error,
and a variable refused by the
[access policy](#control-manifest-environment-access) is still refused. The
default must be a string; a number, boolean, list, or map is rejected rather
than stringified. Omitting the default, passing `default=none`, or passing an
undefined default supplies no fallback at all: each behaves exactly as if the
argument had not been written.

#### `which` resolver observability

For operators: manifest authors can skip this subsection.

`which` and `command_available` record two bounded counters, both emitted in
the drained `metrics snapshot` described in
[Diagnose configuration selection](#diagnose-configuration-selection):

- `netsuke_stdlib_which_cache_total` — a counter that records cache outcomes
  with the `cwd_mode` and `outcome` labels. `outcome` is `hit`, `miss`, or
  `bypass`, where `bypass` is a `fresh=true` lookup.
- `netsuke_stdlib_which_resolution_total` — a counter with two label shapes
  that counts resolution outcomes. A success series carries `cwd_mode` and
  `outcome=found`. A failure series carries `cwd_mode`, an `outcome` of
  `not_found` or `error`, and a bounded `category`. The `category` label occurs
  only on failure series, so a query matching on it selects exactly the
  failures.

The `cwd_mode` label is drawn from a closed vocabulary of `auto`, `always`,
`never`, and `workspace_recursive`. It records how the current directory was
asked to contribute to the search: Netsuke reads it from the options before the
cache probe and before the lookup, so it does not indicate whether recursive
workspace lookup ran or which search produced the result.

The label's spelling is not the template's. A manifest writes
`cwd_mode="workspace-recursive"`, with the hyphen. The underscore spelling
`workspace_recursive` is the label's value and is not a value a template may
supply.

The `category` label is the resolver's bounded failure taxonomy: `not_found`,
`direct_not_found`, `args`, `canonicalize`, `is_executable`,
`canonicalize_non_utf8`, `workspace_non_utf8`, `walkdir`, `cwd_resolve`, or
`cwd_non_utf8`. Every label on both counters is drawn from a closed set fixed
by the resolver rather than by manifest content. The `cwd_mode` label does
record which search policy a manifest requested — that is the fact the
vocabulary exists to carry — but it names it as one of the fixed spellings
rather than quoting the template. Nothing else is recorded: command names,
filesystem paths, workspace names, and `PATH` or `PATHEXT` values never reach a
label.

## Use the template standard library

Netsuke registers focused path, collection, command, network, and time helpers
alongside MiniJinja's built-ins. The library covers path and collection
filters, file tests, clocks and durations, host commands, executable discovery,
environment variables, globbing, and policy-controlled network retrieval.

See the [template standard-library guide](stdlib-yaml-and-jinja-guide.md) for
every helper's signature, defaults, purity, platform caveats, and executable
examples. Host-observing helpers belong only in trusted manifests: Netsuke
bounds command and network output, but does not sandbox template evaluation.

### Network fetch policy

`fetch()` applies the configured `NetworkPolicy` to the caller-supplied URL and
to every redirect destination before opening a connection. The default policy
allows only HTTPS; `--fetch-allow-scheme`, `--fetch-allow-host`,
`--fetch-default-deny`, and `--fetch-block-host` adjust the scheme and host
rules. A redirect from HTTPS to HTTP therefore succeeds only when `http` is
explicitly allowed and the destination host also passes the policy.

Supported redirects (`301`, `302`, `303`, `307`, and `308`) retain GET
semantics, resolve relative `Location` values against the current URL, and stop
after five redirects. Repeated destinations, missing or invalid `Location`
values, and policy-rejected destinations fail with distinct localized
diagnostics. Credentials in the URL are removed when a redirect changes origin,
and redirect and response-processing diagnostics omit URL userinfo, query
parameters, and fragments. URL paths remain visible.

Read and cache-write failures also quote the underlying transport or
operating-system error. With the HTTP client release that Netsuke locks, that
text describes the fault and does not contain the request URL. A diagnostic for
an invalid URL, or for a URL that the policy rejects before any request, quotes
the URL as supplied, including any credentials.

When `cache=true`, the cache entry is identified by the original URL. A cache
miss applies the same policy checks to every redirect before storing the body;
a cache hit performs no network request.

The response limit counts bytes and is inclusive: an empty body and a body
exactly at the limit are accepted, while one byte more is refused. Every
positive `u64` limit, including `u64::MAX`, is valid. A refusal returns no
content at all, never a truncated prefix, and a cache read applies the same
contract. Cache reads are not snapshots: an entry that grows after its checked
size is still refused when the read observes the growth.

### Booleans, clock offsets, and home directories

When a Boolean is interpolated into a string field, Netsuke renders it as
lowercase `true` or `false`. For example, this writes `true` to `status.txt`:

<!-- tested-example: guide-boolean-string-interpolation -->

```yaml
netsuke_version: "1.0.0"

vars:
  enabled: true

targets:
  - name: status.txt
    command: "printf '%s\\n' '{{ enabled }}' > {{ outs }}"
```

The `now(offset=...)` helper accepts `Z` or `z` for UTC and signed ISO 8601
offsets whose absolute hour component is below 24. Offsets such as `+24:00`,
`-24:00`, and larger absolute hour values are rejected as invalid.

One helper deserves a note here because its result depends on the host's
environment. `path | expanduser` expands a leading `~` against the home
directory, resolved from `HOME` then `USERPROFILE` on POSIX hosts, and from
`HOME`, `USERPROFILE`, the `HOMEDRIVE`/`HOMEPATH` pair, then `HOMESHARE` on
Windows. The Windows pair counts only when both halves are non-empty; an
incomplete pair falls through to `HOMESHARE`. Named-user forms such as `~alice`
are unsupported, and when no home directory resolves at all, the filter fails
rather than passing the `~` through silently.

### Collection filter limits

`compact` accepts a `Seq` or `Iterable` subject and removes `none`, undefined,
and empty-string members while preserving order. It removes nothing else: `0`,
`false`, whitespace-only strings, empty lists, and empty maps are retained.
Example: `{{ ['a', none, '', 'b'] | compact | join(',') }}` produces `a,b`.

`flatten` expands every occurrence of a nested sequence. One manifest load has
one flatten budget: every call draws from the same 1,000,000 visits (containers
included) and 100,000 retained leaves, and an item nested deeper than 128
levels is rejected. A breach raises an error naming the limit. The bounds are
fixed and shared by every call in the load, so a template loop cannot multiply
the work, and they are the same during discovery and normal build rendering. The
[template standard-library guide](stdlib-yaml-and-jinja-guide.md) gives the
full filter reference.

`compact` charges 100,000 members per call and 1,000,000 members per manifest.
Both ceilings are fixed rather than configurable, and they count members
examined, not members kept, so an all-blank subject is bounded exactly like a
fully retained one. When the per-call ceiling binds, a call that would need
more than 100,000 members fails with
`Manifest resource budget exhausted during collection` when it pulls the
100,001st member; when the manifest allowance runs out first, the call fails
earlier at the `collection_aggregate` stage, however small its input. No call
retains more than 100,000 members. This matters because `MiniJinja` repetition
is lazy: `[none] * n` costs a few source bytes and names `n` members, so a
manifest could otherwise request an arbitrarily large scan from a short
expression. The bound covers members the filter examines, not work `MiniJinja`
does inside its own iterator before a member exists: a repetition of an empty
sequence scans its count, a slice with a very large start index skips the
preceding members, and a reverse slice `values[::-1]` is materialized. Those
engine-level costs are tracked in
[#1228](https://github.com/leynos/netsuke/issues/1228).

## Use the command-line interface

The top-level command shape is:

<!-- tested-example: guide-cli-usage -->

```plaintext
netsuke [OPTIONS] [COMMAND]
netsuke [OPTIONS] build [TARGETS]...
```

Global options must appear before the subcommand. For example,
`netsuke --color always build` is valid; `netsuke build --color always` is not.

The commands are:

- `build [TARGETS]...`: generate Ninja and build the named targets. With no
  targets, use configured defaults and then manifest defaults.
- `clean`: generate a temporary Ninja file and run `ninja -t clean`.
- `graph`: render the build graph as DOT or self-contained HTML without
  invoking Ninja.
- `generate`: write Ninja without invoking it. Outside JSON mode, the generated
  Ninja manifest is the only content written to stdout; use `--output <FILE>`
  to write it to a file instead. In JSON mode (`--json`) the manifest is
  carried in the result document's `result.content` field instead.
- `help [TOPIC]`: print the top-level help, or the help for a named topic.
  With no topic, it matches `--help`. `help targets` prints the target and
  action catalogue for the selected manifest (see
  [Generate and inspect artefacts](#generate-and-inspect-artefacts)).
- `check`: lint the selected manifest. Present only in builds compiled with
  the `lint` Cargo feature, which the v0.1.0 release binaries are not; see
  [Lint a manifest with `netsuke check`](#lint-a-manifest-with-netsuke-check).

Running `netsuke` without a subcommand is the same as `netsuke build` with no
explicit targets. A bare target such as `netsuke hello` is not accepted; use
`netsuke build hello`.

Netsuke passes selected targets to Ninja after a `--` terminator, so a target
whose name begins with `-`, such as `-f` or `-C`, is built as a target rather
than read as a Ninja option. Configured `default_targets` follow the same rule.

Important global options include:

- `-f, --file <FILE>`
- `-C, --directory <DIR>`
- `--config <FILE>`
- `-j, --jobs <N>` (accepts 1 to 64)
- `-v, --verbose`
- `--locale <LOCALE>`
- `--no-input` (always in effect: Netsuke never prompts)
- `--json`
- `--color <auto|always|never>`
- `--emoji <auto|always|never>`
- `--progress <auto|always|never>`
- `--accessibility <auto|on|off>`
- `--default-target <TARGET>`

Run `netsuke --help` or `netsuke <command> --help` for the complete current
surface.

### Choose a language with `--locale`

Netsuke's help text, validation errors, progress labels, and runtime
diagnostics are translated. The locale is chosen by the first source that
yields a valid BCP 47 tag, and which sources are available depends on when the
message is rendered.

Help, usage, and command-line validation errors are produced before any
configuration file is read, so they use the `--locale` flag, then
`NETSUKE_LOCALE`, then the system default, then `en-US`. Diagnostics, progress,
and status output are rendered after the configuration merge, so they consult
the configuration file's `locale` setting as well, between `NETSUKE_LOCALE` and
the system default.

An unexpected value attached to a switch is reported in the selected language,
with the switch and value identified in the diagnostic.

A rejected option value renders as `Validation failed for <option>: <value>`,
for example `Validation failed for --color <POLICY>: loud`. The option span is
the argument's documented display form, including its value name.

An empty value, such as `--locale=`, is reported by the option's own diagnostic
instead, for example `Locale must not be empty.`, because the generic template
has no value to show.

System values are normalized first, so `en_GB.UTF-8` is understood as `en-GB`.

Table 1: Locales Netsuke ships

| Tag      | Language                 | Tag       | Language              |
| -------- | ------------------------ | --------- | --------------------- |
| `ar`     | Arabic                   | `it`      | Italian               |
| `cs`     | Czech                    | `ja`      | Japanese              |
| `cy`     | Welsh                    | `ko`      | Korean                |
| `da`     | Danish                   | `nb`      | Norwegian Bokmål      |
| `de`     | German                   | `nl`      | Dutch                 |
| `el`     | Greek                    | `pl`      | Polish                |
| `en-GB`  | English (United Kingdom) | `pt-BR`   | Portuguese (Brazil)   |
| `en-US`  | English (United States)  | `pt-PT`   | Portuguese (Portugal) |
| `es-419` | Spanish (Latin America)  | `ro`      | Romanian              |
| `es-ES`  | Spanish (Spain)          | `ru`      | Russian               |
| `fa`     | Persian                  | `sv`      | Swedish               |
| `fi`     | Finnish                  | `th`      | Thai                  |
| `fr`     | French                   | `tr`      | Turkish               |
| `gd`     | Scottish Gaelic          | `uk`      | Ukrainian             |
| `he`     | Hebrew                   | `vi`      | Vietnamese            |
| `hi`     | Hindi                    | `zh-Hans` | Chinese (Simplified)  |
| `hu`     | Hungarian                | `zh-Hant` | Chinese (Traditional) |
| `id`     | Indonesian               |           |                       |

`en-US` is the source locale. Any message a translation has not yet covered
falls back to the English text rather than disappearing.

A requested tag resolves by these rules, in order:

1. The exact tag, if a catalogue carries it.
2. A script or region rule for that language. Bare `es` and `es-ES` use
   `es-ES`, and every other Spanish region uses `es-419`; bare `pt` and every
   Portuguese region except Brazil use `pt-PT`; Chinese resolves by script, with
   `zh-CN`, `zh-SG`, and `zh-MY` taking Simplified and `zh-TW`, `zh-HK`, and
   `zh-MO` taking Traditional, while bare `zh` and any other Chinese region use
   Simplified; bare `en` uses `en-US` and English outside the United States uses
   `en-GB`; and `no` resolves to `nb`.
3. The only catalogue for that language, so `fr-CA` uses `fr` and `de-AT`
   uses `de`.
4. `en-US`, for anything still unmatched.

Regional and script variants that differ in substance are never merged: asking
for `pt-BR` never yields European Portuguese, and asking for `zh-TW` never
yields Simplified Chinese.

Manual pages and PowerShell help shipped in releases are generated in `en-US`
only. Translated copy reaches users through the running binary, which embeds
every catalogue. The generated help describes the complete public CLI, including
`-C/--directory`, `--config`, and the documented command tree.

Generated help uses the same readable value placeholders as `--help`.
Configuration-derived options show `-f, --file <FILE>`, `-j, --jobs <N>`,
`--locale <LOCALE>`, the list options' `<SCHEME>`, `<VAR>`, `<HOST>`, and
`<TARGET>` names, and the manifest budget options' `<FUEL>`, `<BYTES>`, and
`<COUNT>` names, rather than internal configuration type names. Parser-only
selectors such as `-C/--directory` and `--config` show the placeholders the
command parser declares.

### Anchor a project with `--directory`

`--directory` changes manifest lookup, project configuration discovery and
relative output paths:

<!-- tested-example: guide-project-anchor -->

```sh
netsuke --directory /path/to/project build
```

`--directory` affects manifest lookup, automatic project-configuration
discovery, and relative output paths. It does not rebase an explicit `--config`
path or `NETSUKE_CONFIG` value: a relative selector resolves from the process
working directory, while an absolute selector remains unchanged. Pass an
absolute path when the selector must not depend on the invoking directory.

### Generate and inspect artefacts

These commands cover the non-default utility workflows:

<!-- tested-example: guide-utility-commands -->

```sh
netsuke clean
netsuke graph --output build.dot
netsuke graph --html --output graph.html
netsuke generate
netsuke generate --output build.ninja
```

`graph` is rendered in-process and does not require Ninja. DOT and HTML both go
to stdout unless `--output <FILE>` is supplied; `--output -` names stdout
explicitly. HTML output contains a server-rendered SVG, a textual outline and a
`<noscript>` DOT representation.

The projection is bounded before it expands. Output names and dependencies are
independent lists, so their product is measured against fixed ceilings of
100,000 dependency-to-output edges, 200,000 node and default-target references,
and 32 MiB of modelled projection bytes, which charge the repeated paths, the
action metadata and a fixed allowance for each edge and reference; a graph that
would exceed any of them is refused with a diagnostic naming the ceiling and
the size it required. Publication is bounded separately: DOT and HTML artefacts
are limited to 16 MiB, and the `--json` document that embeds an artefact is
limited to 32 MiB. A publication refusal names the ceiling and a lower bound on
the bytes the artefact needed, because rendering stops at the ceiling and the
exact size of the refused document is never known. These ceilings keep a
compact manifest from expanding into an unbounded graph; they are fixed safety
bounds, not configuration keys.

A successful `netsuke graph` publication records one bounded render metric
series, and a recorded refusal records one bounded refusal series. Both appear
in the `--verbose` `metrics snapshot`, which is displayed only in
human-readable output: `--json` disables tracing, so the snapshot is not shown
there. The series are:

- `netsuke_runner_graph_renders_total` — a counter incremented once after an
  artefact is published successfully, labelled with `outcome` (`success`) and
  `format` (`dot` or `html`).
- `netsuke_runner_graph_refusals_total` — a counter incremented once per
  recorded refusal, labelled with a fixed `reason` (`projection_edge_budget`,
  `projection_reference_budget`, `projection_byte_budget`,
  `artefact_byte_budget`, or `artefact_encoding`) and `surface` (`projection`,
  `dot_html`, or `json_result`).

A refused run records only the refusal counter: the render counter increments
on the success path alone, after publication returns. Other failures, such as a
manifest that cannot be loaded or output that cannot be written, record neither
series. The `metrics snapshot` is a `--verbose` diagnostic emitted at exit in
human-readable output, not output from every run and not shown with `--json`,
and it lists only the series recorded before the snapshot is drained. The label
vocabularies are fixed, so a path, description, or size never appears in a
metric label.

`netsuke graph` uses the full manifest loader, including normal template
rendering, and is not a hermetic manifest query. For a side-effect-free JSON
catalogue with authored dependency edges and raw recipe bodies, use
`netsuke --json help targets --edges` below.

`generate` writes Ninja without running it. With no `--output`, stdout contains
only the generated Ninja manifest. With `--output <FILE>`, Netsuke writes the
manifest to that file and leaves stdout empty. For a serial dependency list,
both forms also materialize the referenced sidecars under `.netsuke/dyndep` in
the effective Ninja working directory, so the emitted manifest is executable at
that point. Retention is bounded: a later Netsuke command may remove sidecars
referenced by an older arbitrary output file. Regenerate the file when that
happens.

`clean` removes file outputs tracked by Ninja. Phony targets and actions do not
represent files and are not removed.

`help targets` prints the target and action catalogue for the selected manifest
— actions first, then targets — with a localized default marker such as
`[★ default]` (or `[* default]` when emoji output is not allowed, for example
under `--emoji never`) on manifest defaults, and entries without a
`description` are listed without a description column. Descriptions align to
the widest name in each section, measured in display columns after control
characters are escaped. A name wider than 40 display columns still renders in
full but does not widen the column: it is followed directly by the two-space
description separator, and shorter rows keep their alignment against the widest
name at or below the cap. A row with no description and no marker ends
immediately after its name, so catalogue rows never carry trailing padding
spaces:

<!-- tested-example: guide-help-targets -->

```sh
netsuke help targets
```

The command loads, expands, renders, and validates the manifest through the
same structural stages as a build, but performs no recipes and creates no build
outputs. Rendering uses a restricted, side-effect-free Jinja surface. Of
Netsuke's own helpers, queries allow only the lexical path filters `basename`,
`dirname`, `with_suffix`, and `relative_to`; the collection filters `uniq`,
`flatten`, `compact`, and `group_by`; the shell-quoting filters `shell_quote`
and `shell_join`; and the clock-independent `timedelta` function. Query
rendering skips command and script recipe bodies, so build-only helpers in
those recipes are not evaluated and do not make discovery fail. Metadata such as
`vars`, names, dependencies, and descriptions is still rendered; structural
rule selectors are rendered as needed for graph validation.

The catalogue is written out as each row is rendered. A description shared by
many target names is therefore repeated in the output without being accumulated
in memory, so a catalogue can be much larger than the manifest that defines it.

Queries reject direct use of `env()` and `glob()`, file tests, filesystem
metadata filters such as `size` and `linecount`, `hash`, `digest`, `contents`,
`realpath`, and `expanduser`, executable discovery through `which` and
`command_available`, network and command helpers (`fetch`, `shell`, and
`grep`), and the clock-dependent `now()` function. A helper from this disabled
set in a `when` expression cannot be evaluated safely during discovery, so its
entry is retained and marked conditional, but that unresolved alternative is
excluded from graph validation. An ordinary false `when` expression still
filters its entry out. Normal build manifest rendering retains the full
standard library and its existing `when` semantics; these restrictions apply
only to query rendering.

The allowed collection filters keep their normal resource limits during a
query; see [Collection filter limits](#collection-filter-limits).

In human-readable output, a conditional entry carries `[◇ conditional]` when
emoji output is allowed, or `[? conditional]` when it is not. JSON output
always includes a boolean `conditional` field: `true` means that discovery
could not resolve the entry's `when` expression, while `false` means no such
uncertainty was recorded. Integrations should therefore preserve conditional
entries rather than treating them as confirmed selections. The alignment and
padding rules above apply only to the human-readable text forms; `--json` emits
names and descriptions verbatim and unchanged, and is likewise written as it is
serialized. The command honours the usual manifest-selection options (`--file`,
`-C/--directory`) and the normal colour, accessibility, locale, and JSON-output
conventions; with `--json` the catalogue is emitted as a versioned JSON
document whose `result.command` is `help-targets`.

The standard-library reference describes the full helper set available while
rendering a normal build manifest. The query allowlist above is the deliberate
exception for `netsuke help targets`.

#### Export dependency edges and raw recipes

Add `--edges` to the JSON help-targets command to include a separate v1 `graph`
object alongside the existing action and target catalogue. The root-level
`--json` option is required before `help`, as in
`netsuke --json help targets --edges`:

<!-- tested-example: guide-help-targets-edges-json -->

```json
{
  "schema_version": 1,
  "generator": {
    "name": "netsuke",
    "version": "0.1.0"
  },
  "result": {
    "command": "help-targets",
    "actions": [],
    "targets": [
      {
        "name": "hello.txt",
        "description": "Build hello.txt",
        "default": true,
        "conditional": false
      }
    ],
    "graph": {
      "defaults": ["hello.txt"],
      "rules": [],
      "nodes": [
        {
          "kind": "target",
          "names": [{"name": "hello.txt", "default": true}],
          "description": "Build hello.txt",
          "conditional": false,
          "phony": false,
          "always": false,
          "dependency_order": "parallel",
          "edges": {
            "sources": [],
            "deps": [],
            "order_only_deps": []
          },
          "recipe": {
            "kind": "command",
            "form": "string",
            "commands": ["touch hello.txt"],
            "isolation": "shared"
          }
        }
      ]
    }
  }
}
```

Run the example with `netsuke --json help targets --edges`. The `graph` object
contains `defaults` in authored order (including duplicates), `rules` in
declaration order, and declaration-level `nodes`, with actions before targets.
Each node contains its expanded `names`, optional `description` (JSON `null`
when absent), `conditional`, `phony`, `always`, `dependency_order`, authored
`edges`, and a tagged `recipe`. The edge object has `sources`, `deps`, and
`order_only_deps` arrays. A node name's `default` flag is true exactly when
that name appears in `defaults`.

The exported `order_only_deps` edges participate in cycle detection under the
same whole-manifest rule described in
[Dependency and build-graph semantics](#dependency-and-build-graph-semantics).

Recipe kinds are closed in schema v1: `command` carries `form` (`string` or
`list`), raw `commands`, and `isolation` (`shared` or `isolated`); `script`
carries raw script text; `rule` carries rendered selector names; and
`dependency_only` represents an empty-command aggregate. Command isolation is
explicit even when it has the default `shared` value, so a static reader can
distinguish command lists that run in a shared shell from lists whose entries
start from the original process state. The query renders names, edges,
descriptions, and rule selectors through its restricted Jinja surface. It never
renders command or script recipe bodies, executes them, or invokes helpers
inside them. Defaults retain their authored values. Manifest-query rendering
does not resolve a recipe shell. For shell filters in query-rendered metadata,
an omitted `dialect` uses the fixed `sh` dialect on every host; an explicit
dialect is honoured as written. This keeps exported metadata independent of the
build shell and avoids resolving shell configuration during a read-only query.
Calls inside recipe bodies are not evaluated during the export. When a build
later renders those bodies, the selected recipe shell's dialect applies, or the
host default when no shell is selected; pin a dialect when rendered command
text must be host-independent. The export records no `cwd`, shell, argv,
variable, or macro fields. Structured-command recipes and a literal `cwd` field
are not part of schema version 1; they are planned for a later release (see the
[roadmap](roadmap.md)).

The export inherits query validation: unresolved conditional nodes remain in
the catalogue but are excluded from graph validation; lowering errors fail the
export; and `foreach` that requires a query-disabled, host-dependent helper
fails. Names, edges, descriptions, and rule selectors that call disabled
helpers also fail. These limits preserve the existing `help targets` validation
order and rules.

### Lint a manifest with `netsuke check`

This command is available only in builds compiled with the `lint` Cargo
feature; the v0.1.0 release binaries, including the GitHub release archives,
`cargo binstall`, and the Windows MSI, do not include it. Build it from source
with `cargo install netsuke-build --features lint`, or, in a checkout, with
`cargo build --features lint`. It is planned to become part of every build in
v0.2.0. Running `netsuke check` in an unsupported build reports it as an
unknown subcommand.

`netsuke check` analyses the selected manifest for constructs that parse and
lower cleanly but are likely erroneous, unsafe, non-portable, or hostile to
caching. It loads, expands, renders, and lowers the manifest through the same
stages as a build, with impure template helpers disabled; no recipe runs and no
build output is created.

<!-- tested-example: guide-check-command -->

```sh
netsuke check
```

Every rule, what it detects, and how to fix it are documented in the
[lint rule reference](netsuke-linter-rules.md). List them from the command
line, or read one rule in full:

<!-- tested-example: guide-check-explain -->

```sh
netsuke check --explain
netsuke check --explain directory-dep-not-order-only
```

Each finding carries a severity: `error`, `warning`, or `advice`.
`--fail-on <SEVERITY>` sets the severity at which findings fail the command,
defaulting to `error`; `never` makes findings purely informational.
`--rule <NAME>=<SEVERITY>` sets the severity of one rule or of a whole
category, where `SEVERITY` is `off`, `advice`, `warning`, or `error`. Selectors
apply in order, so a category selector followed by a rule selector narrows it:

<!-- tested-example: guide-check-policy -->

```sh
netsuke check --rule clarity=off --rule literal-recipe-path=error --fail-on warning
```

Two rules encode a project convention rather than a defect and are therefore
off unless a selector enables them: `unreachable-target` and
`rule-without-description`. Both flags layer through the normal configuration
precedence, so a project can fix its policy once:

<!-- tested-example: guide-check-config -->

```toml
[cmds.check]
rule = ["clarity=off", "unreachable-target=warning"]
fail_on = "warning"
```

Before suppression, `check` accepts at most 65,536 findings and 16 MiB of
combined message and detached location text. Exceeding either limit stops the
command with `netsuke::lint::collection_limit` and no partial report.
Suppression comments and `--limit` do not reduce what is counted, but a rule
turned off with `--rule` collects nothing. Recipe labels show at most 64 UTF-8
bytes of a name including an ellipsis when shortened. The source location still
identifies the original match.

`--limit <N>` caps the number of findings reported, keeping the first in source
order. The default is 200; `0` disables the limit and reports every finding.
Truncation bounds the report only: the exit code still reflects every finding,
so a run cannot pass because the finding that reached the threshold fell
outside the limit.

`undeclared-target-input` bounds the cumulative work it spends matching recipe
text against graph outputs. The budget is fixed at 32 MiB of charged work per
`netsuke check` run and is not configurable from the manifest. When a manifest
exhausts that budget, `netsuke check` reports one manifest-wide finding,
"recipe analysis stopped at the lint scan budget; targets not yet analysed may
hide undeclared inputs", at the rule's resolved severity. The notice is
anchored at the start of the file and sorts ahead of every other finding, so
`--limit` cannot drop it. Unlike the rule's ordinary findings, a directive
attached to a declaration cannot silence it; only a file-scoped
`netsuke-lint-file` directive that allows `undeclared-target-input` can. Treat
the notice as a prompt to split the manifest or reduce its distinct recipe
text: findings for targets analysed after the budget ran out are absent rather
than clean.

For operators, an exhausted budget also emits one structured warning and
increments the `netsuke_lint_recipe_scan_incomplete_total` counter with
`rule="undeclared_target_input"` and `outcome="budget_exhausted"`, so a
monitoring system can alert on incomplete analyses across many runs.

Silence one finding with a comment that names the rules it allows and states a
reason. A directive on its own line governs the declaration beneath it,
together with everything indented under that declaration; a directive at the
end of a line governs that line's declaration:

<!-- tested-example: guide-check-suppression -->

```yaml
netsuke_version: "1.0.0"

targets:
  # netsuke-lint: allow background-job -- the viewer must outlive the build
  - name: preview
    phony: true
    script: |
      feh build &
```

`# netsuke-lint-file: allow <rule> -- <reason>` governs the whole manifest, and
exists for findings that could not be resolved to a source position. There is
no blanket disable comment: a directive must name the rules it silences, and a
directive without a reason, naming an unknown rule, or silencing nothing is
itself reported.

With `--json`, a run in which no finding reaches the failure threshold succeeds
and writes a result document whose `result.command` is `check` and whose
`result.findings` array holds every reported finding. A run in which one does
fail writes a diagnostic document whose single top-level entry is the threshold
summary and whose `related` array holds the same reported findings. Both arrays
use the same per-finding shape as any other Netsuke diagnostic, so a consumer
reads `result.findings` when it is present and `diagnostics[0].related`
otherwise. `--limit` truncates these stored output arrays; the verdict and
severity totals are computed from all findings before truncation.
`netsuke --json check --explain` emits the rule catalogue as a result document
whose `result.command` is `check-explain`.

## Rely on deterministic emission

`netsuke generate` publishes one determinism guarantee. For a fixed tuple of
rendered graph, environment, platform, recipe-shell selection, and Netsuke
version, the emitted bundle is byte-identical on every run. The first element
is the rendered graph rather than the manifest text because rendering runs
before emission: a recipe using the clock-dependent `now()` helper produces
different command text on two runs of one manifest, so those runs have two
different rendered graphs. The bundle is the main build file plus every dyndep
sidecar it names, so comparing only `build.ninja` is not a complete check.

The guarantee is deliberately narrow:

- **Not across versions.** A Netsuke upgrade may change the emitted bytes for
  an unchanged manifest. The content-addressed dyndep namespaces carry explicit
  format tags so that a staging-format change produces new names rather than
  colliding with sidecars written by an older Netsuke.
- **Not across platforms or shells.** Windows PowerShell and POSIX recipes are
  different renderers, and differ in response-file emission and script
  wrapping. Switching `NETSUKE_WINDOWS_SHELL` selects a different renderer.
- **Not across locales.** Progress labels are translated, and the locale is
  part of the environment, so `NETSUKE_LOCALE`, `LANG`, and `LC_ALL` select the
  wording of each edge's `description` value. Runs that disagree on their
  locale are two different inputs. Only the wording moves; rule names, paths,
  command text, and dependency order are unchanged.
- **Only for a fixed graph.** Anything that changes the rendered graph changes
  the contract's input, not its outcome. A manifest whose rendering reads host
  state can render differently on every run, and two graphs whose edges,
  inputs, or defaults differ in content are different graphs; their output is
  expected to differ.

Determinism is also not promised for an edge's own path-list order. Netsuke
renders each path vector in declaration order, so permuting the entries of one
target's `sources`, `deps`, `order_only_deps`, or `name` list can change the
bytes while both graphs are correct.

Emission is deterministic, not idempotent under arbitrary text edits: a
hand-edited generated file is replaced when it is regenerated. Treat
`build.ninja` and its sidecars as build artefacts.

[ADR-030](adrs/adr-0030-ninja-emission-determinism-contract.md) records the
full contract, its numbered preconditions, and the statements deliberately
excluded from it.

## Configure Netsuke

Configuration precedence, from lowest to highest, is:

1. One automatically discovered base winner: user configuration, otherwise
   system configuration, otherwise built-in defaults.
2. Project `.netsuke.toml` and its `extends` chain.
3. `NETSUKE_` environment variables.
4. Explicit command-line options.

A configuration file may name an `extends` parent, and that parent may name its
own. A single chain may name at most 64 files, counting the file that starts
it, and a longer chain is rejected before the excess file is read with a
diagnostic naming the limit. An explicitly selected chain, or a project or user
configuration chain, fails the load. A chain reached only through automatic
discovery is not fatal by itself: when no candidate loads, discovery reports
the first retained failure, which may belong to a different candidate.

System and user configuration are discovered from platform conventions rather
than merged as two separately named Netsuke layers. Netsuke checks every user
location before any system location, so a user file always outranks a system
file. The user locations are checked in this order on every platform:

1. `$XDG_CONFIG_HOME/netsuke/config.toml`
2. `$XDG_CONFIG_HOME/.netsuke.toml`
3. `%APPDATA%\netsuke\config.toml`
4. `%APPDATA%\.netsuke.toml`
5. `%LOCALAPPDATA%\netsuke\config.toml`
6. `%LOCALAPPDATA%\.netsuke.toml`
7. `$HOME/.config/netsuke/config.toml`
8. `$HOME/.config/.netsuke.toml`
9. `$HOME/.netsuke.toml`

An undefined variable is skipped, as is one whose value is empty or not an
absolute path, because a relative base would resolve against the working
directory and load a file from wherever the tool happened to be run. On Windows
a value that begins with a separator but names no drive, such as `\config`, is
skipped for the same reason: it would resolve on whichever drive the process
runs from. `HOME` supplies the home directory when it is set to an absolute
path; otherwise `USERPROFILE` does.

System configuration is consulted only when no user file exists. A candidate
that is the project `.netsuke.toml` is not a user file for this purpose; see
below. On Unix the system scope means each directory in `$XDG_CONFIG_DIRS`,
defaulting to `/etc/xdg`, looking for `netsuke/config.toml` and `.netsuke.toml`.

On Windows, Netsuke normalizes alternate spellings of a configuration path,
including short and long path forms, before comparing discovered layers. A
project `.netsuke.toml` therefore contributes one layer even when two spellings
refer to the same physical file.

Automatic discovery chooses one exclusive winner among user configuration,
system configuration, and built-in defaults. Netsuke then appends the project
configuration chain, so ordinary project values can override the winner while
fields present only in the winner remain available.

When the discovered user file is the same file as the project `.netsuke.toml` —
which happens when the working directory is the home directory, or when a user
location resolves to the project file — Netsuke does not adopt it as the user
scope, and does not consult the user locations after it. The dependency scan
runs instead, so the system file is still consulted and its `env_block_var` and
`fetch_default_deny` restrictions still apply, and the project file is then
appended as project configuration. That single occurrence keeps its project
quarantine: its `env_allow_var` and fetch allow entries are not honoured as
operator policy.

Fetch-policy fields are the security-sensitive exception to this ordinary
precedence. Every occurrence selected through the project `.netsuke.toml` and
its `extends` chain is a project request, so its grants remain quarantined
unless an operator enables `trust_project_fetch_policy`. Automatic discovery
also removes project-chain `env_allow_var` entries before policy composition.
An explicit selector (`--config` or `NETSUKE_CONFIG`, described below) bypasses
automatic discovery. If its selected layers include the project
`.netsuke.toml`, that file and its inherited parents remain project-scoped for
fetch and environment allow policy; an unrelated explicit configuration chain
retains operator authority. A file reached from both project and trusted
configuration roots retains each occurrence's authority. `fetch_block_host` and
`env_block_var` remain cumulative because they only add restrictions.

Authority is decided when a configuration root is selected, not from a later
filesystem observation. The project `.netsuke.toml` path is a mutable alias: it
may be a symbolic link, or its target may change while Netsuke runs. Netsuke
identifies the project file by the selector's spelling as well as by
resolution, so a path that spells the project configuration keeps project scope
even when it resolves elsewhere. A root whose identity cannot be established is
quarantined in the same way: its `env_allow_var` and fetch grants are removed,
and it cannot declare `shells`. An explicit selector that spells the project
configuration path is project-scoped for the same reason.

An explicit selector bypasses automatic discovery. Selectors are checked in
this order:

1. `--config <PATH>`
2. `NETSUKE_CONFIG=<PATH>`

An explicit file that is missing or invalid causes an error; Netsuke does not
fall back to discovery.

When automatic discovery finds no configuration file, Netsuke uses its built-in
defaults. When a user file exists but cannot be loaded, such as malformed TOML,
a file whose `extends` parent is missing, or a symbolic link whose target is
missing, Netsuke reports the load error and stops discovery: it does not fall
back to a system file, because doing so would silently replace the operator's
own settings. System files follow `OrthoConfig`'s own scan instead, which
continues to a later system file and reports a broken one only when no system
file loads.

### Configuration keys and environment variables

The annotated [sample configuration](sample-netsuke.toml) lists every key. A
small project configuration looks like this:

<!-- tested-example: guide-project-config -->

```toml
jobs = 4
verbose = true
locale = "en-US"
json = false
no_input = true
color = "never"
emoji = "never"
progress = "never"
accessibility = "on"
default_targets = ["hello.txt"]
```

Common environment equivalents include:

- `NETSUKE_JOBS=4`
- `NETSUKE_VERBOSE=true`
- `NETSUKE_JSON=false`
- `NETSUKE_NO_INPUT=true`
- `NETSUKE_COLOR=never`
- `NETSUKE_EMOJI=never`
- `NETSUKE_PROGRESS=never`
- `NETSUKE_ACCESSIBILITY=on`
- `NETSUKE_LOCALE=en-US`
- `NETSUKE_DEFAULT_TARGETS=hello.txt`

Two further variables have no configuration-file key and do not follow the
strict Boolean rule below: `NETSUKE_NINJA`, described at the end of this
section, and `NETSUKE_WHICH_WORKSPACE`, described under
[Diagnose Ninja execution](#diagnose-ninja-execution).

Boolean configuration environment variables accept `true`, `false`, `1`, and
`0`, with no surrounding whitespace and no case folding. `NETSUKE_NO_INPUT`
follows the same rule, so `NETSUKE_NO_INPUT=0` parses to `false` and is then
rejected, because configuration does not accept `no_input = false`; only `true`
and `1` are usable. A configuration file keeps strict Boolean typing, so
`verbose = 1` is rejected there even though `NETSUKE_VERBOSE=1` is accepted.
Policy values accept any ASCII casing in a file and in the environment, as
described in [Policy values and parsing](#policy-values-and-parsing).

List-valued variables, except `shells`, accept a scalar, which becomes a
one-element list, or a serialized JSON array. The `shells` key is file-only, so
`NETSUKE_SHELLS` and any nested `NETSUKE_SHELLS__...` spelling are rejected
rather than read as a list. For example, `NETSUKE_DEFAULT_TARGETS=hello.txt` and
`NETSUKE_DEFAULT_TARGETS='["hello.txt","world.txt"]'` both work. An indexed
variable such as `NETSUKE_DEFAULT_TARGETS__0=hello.txt` is not a list form: the
double underscore nests a map, and the merge rejects it with an invalid-type
error.

`NETSUKE_LOCALE` selects the interface language; see
[Choose a language with `--locale`](#choose-a-language-with---locale) for how
it combines with the flag and the system default.

`NETSUKE_NINJA` overrides the Ninja executable used by `build` and `clean`.
Leave it unset to use `ninja` from `PATH`, or set another executable name or an
absolute path. Empty and non-UTF-8 values fall back to the default.

### Resource budgets

Netsuke bounds each manifest evaluation before it runs a build command or
answers `help targets`. The defaults are 1,000,000 `MiniJinja` instructions per
evaluation, 100,000,000 per manifest, 1 MiB per rendered value, 16 MiB
aggregate rendered output, 4 MiB template source, 10,000 values per `foreach`,
50,000 expanded entries, and 256 MiB of modelled expansion bytes. Each
evaluation reserves at most the per-evaluation fuel limit. Successful
expressions, macro calls, and renders refund unused fuel to the aggregate
manifest allowance; exhausted evaluations do not.

The source allowance also pays for the YAML document before parsing. Builds and
target discovery share a YAML depth limit of 64, a ceiling of 250,000 nodes and
a ceiling of 1,000,000 events. A document may use up to 50,000 anchors and
50,000 aliases. From 100 aliases onwards, the parser also rejects more than ten
aliases per anchor on average. Alias expansion is capped at 1,000,000 replayed
events and a replay depth of 64, with no limit on how often one anchor is
reused. The parser limits scalar text to 64 MiB.

A key may be at most 1,024 characters long unless it is introduced by `?`, and
flow collections may nest at most 255 deep before the depth limit is applied. A
document may use up to 10,000 merge keys (`<<`). At most 32 comment lines may
stand directly between a key or list dash and its value; move a longer block of
comments above the key.

The parser keeps a copy of each anchored node so that aliases can replay it,
and bounds those copies twice. It retains at most 1,000,000 event copies,
counting an event once for every open anchored collection that holds it. It
also retains at most 64 MiB of string copies that it had to allocate, such as a
quoted scalar containing escapes. Text borrowed directly from the manifest does
not count towards those 64 MiB, although its events still count towards the
copy limit.

An error for one of these parser limits reports the line and column, and shows
at most a short excerpt of that line. So does any YAML syntax error on a line
longer than 1,024 characters.

The expansion-byte allowance bounds the entry data that `foreach` retains.
Every admitted item is charged a conservative structural estimate of its cloned
entry before the clone is made: one JSON value slot per node, each string's
byte length, and one key header plus index slot per mapping entry. The estimate
is a model of retained structure, not an allocator measurement or a serialized
size. `when` is evaluated against the borrowed source, so a filtered item
retains and charges no expansion bytes. The item itself is still estimated
first, so an item larger than the remaining allowance is rejected even when
`when` would filter it out. If serializing the item into `vars.item` produces a
larger structure than the item estimate, only the growth is charged. An empty
`foreach` retains nothing, so it is not refused even when its source mapping
alone exceeds the allowance. This allowance is shared by every `foreach` in the
manifest, so one small recipe repeated many times cannot multiply a large entry
past the ceiling.

`manifest_rendered_manifest_bytes` also bounds delayed `{{ ins }}` and
`{{ outs }}` expansion during graph construction. Manifest rendering leaves a
short internal marker where a recipe writes the placeholder; lowering later
replaces each accepted marker with its complete encoded path list. Those
binding bytes draw from one counter shared by every command, target, and action
in the load, so splitting an expansion across recipes cannot reset the
allowance. A recipe is expanded before action deduplication, so two equivalent
actions each pay their binding bytes even when only one action is stored. Only
the appended binding bytes are charged; literal recipe text was already bounded
by rendering. Exhaustion reports the same redacted
`Manifest resource budget exhausted` diagnostic with stage `graph_construction`
and the numeric ceiling, and retains no command or path text. A build failure
also records one `netsuke_manifest_budget_exhausted_total` count labelled
`stage="graph_construction"` and `budget="recipe_expansion_bytes"`, and the
build path's graph-generation telemetry labels it
`error_category="recipe_expansion_budget_exceeded"`. Manifest-query loads
(`check` and `help targets`) report the diagnostic without that counter.

`shell_join` additionally enforces a fixed 1 MiB ceiling on the encoded command
line it builds. Unlike the budgets here, that ceiling is not configurable: it
bounds a filter's intermediate buffer, which exists before any rendered value
does, and it applies before `manifest_rendered_value_bytes` or
`manifest_rendered_manifest_bytes` can see the result.

`compact` likewise enforces fixed ceilings, which are not configurable: 100,000
members examined per call and 1,000,000 members examined per manifest.
`flatten` has its own fixed ceilings instead — shared visit and leaf counts
plus a nesting depth — and does not charge the `compact` allowance.

`uniq` and `group_by` bound the structural work of the values they use as hash
keys. Each call may visit 100,000 value occurrences, nest 128 levels deep, and
the validation walk may charge 8 MiB of string and byte payload across its
candidate keys. An admitted key can still be hashed more than once by the
native table. A value the engine marks invalid is refused rather than hashed,
because its error detail is not exposed for a byte charge. The walk counts
every occurrence, so a descendant shared between two parents is charged twice,
exactly as `MiniJinja`'s hash would visit it. A breach fails with an
`InvalidOperation` error that names the filter and the ceiling. `group_by`
checks a lookup key under the same ceilings and returns no match when the key
is refused, so a refused lookup behaves like a missing key rather than an
error. Group by a smaller attribute value when practical. These ceilings are
separate from the `compact` and `flatten` allowances and are not configurable.
The walk assumes a key's host object enumerates the same way on the hash pass
as on the validation pass, and it cannot interrupt work inside a `MiniJinja`
iterator factory or a single `next()` call. It bounds structural hashing, not
the equality comparisons between distinct keys that collide in the native
table; equal-length sequences built from empty sequences and maps share one
hash. It is a per-call bound, not a manifest-wide CPU budget, and it does not
bound arbitrary work inside a custom host object's methods; `MiniJinja` fuel
remains the control for engine instructions and for repeated calls. The shared
manifest budget still applies to every evaluation.

These budgets reduce, rather than eliminate, resource-exhaustion exposure. Byte
limits are enforced before the buffer Netsuke controls accepts output, but
`MiniJinja` materializes a macro result before its size can be checked, so a
macro can allocate above the per-value ceiling before the limit is reported. The
`compact` allowance bounds members consumed inside that one filter call; it
does not bound an eager upstream operation that already materialized a sequence
before the filter was reached. The `uniq` and `group_by` key walks likewise
bound the values they hash, not an eager upstream operation that built the
subject before the filter was reached. Those residual gaps and their deferral
are recorded in [ADR-0050](adrs/adr-0050-bound-manifest-template-evaluation.md).

MiniJinja 2.24.0 also rejects one repeated string above 100 MB with the
`repeated string is too large` template error. This rejection happens before
Netsuke can apply `manifest_rendered_value_bytes` or
`manifest_rendered_manifest_bytes` to a completed value. It guards only that
engine operation: Netsuke's resource budgets remain the controls for rendered
output, and the rejection does not close the aggregate macro or capture
buffering gap.

The configuration keys are `manifest_evaluation_fuel`, `manifest_fuel`,
`manifest_rendered_value_bytes`, `manifest_rendered_manifest_bytes`,
`manifest_source_bytes`, `manifest_foreach_cardinality`,
`manifest_expanded_entries`, and `manifest_expanded_bytes`. Set them in a
trusted configuration file, through the matching environment variables
(`NETSUKE_MANIFEST_EVALUATION_FUEL`, `NETSUKE_MANIFEST_FUEL`,
`NETSUKE_MANIFEST_RENDERED_VALUE_BYTES`,
`NETSUKE_MANIFEST_RENDERED_MANIFEST_BYTES`, `NETSUKE_MANIFEST_SOURCE_BYTES`,
`NETSUKE_MANIFEST_FOREACH_CARDINALITY`, `NETSUKE_MANIFEST_EXPANDED_ENTRIES`, and
`NETSUKE_MANIFEST_EXPANDED_BYTES`), or with the corresponding flags
(`--manifest-evaluation-fuel`, `--manifest-fuel`,
`--manifest-rendered-value-bytes`, `--manifest-rendered-manifest-bytes`,
`--manifest-source-bytes`, `--manifest-foreach-cardinality`,
`--manifest-expanded-entries`, and `--manifest-expanded-bytes`). Project
`.netsuke.toml` values, including values supplied through its `extends` chain,
may narrow a ceiling but cannot widen a value already established by defaults,
user configuration, the environment, or the CLI. Invalid or non-positive budget
values are rejected as configuration errors rather than ignored. A
resource-limit failure reports `Manifest resource budget exhausted` with its
fixed stage and numeric limit, never template text, context values, or rendered
secrets. At the runner boundary, this failure has the stable JSON diagnostic
code `netsuke::runner::manifest_budget_exceeded`; other manifest diagnostics
retain their existing codes and error handling. `help targets` and other
manifest-query loads enforce the same ceilings as a build load, although they
do not record build-shaped budget telemetry.

### Diagnose configuration selection

Pass `--verbose` to see how Netsuke selected its configuration. Structured
events report whether `--config`, `NETSUKE_CONFIG`, or automatic discovery won,
whether a path was present, and which environment lookups were attempted.
Events then identify whether Netsuke uses an explicit file or discovered layers.

During the merge, verbose tracing also reports the defaults, file, environment,
and CLI layers as they are applied. File-layer events include a bounded
`path_hash` so operators can correlate a layer with discovery events without
recording the raw path. CLI events record only the leaf keys in
`override_keys`; they do not record override values such as paths or host
lists. If validation rejects the merged configuration, the event includes the
rejected setting in `key` and a bounded explanation in `reason`. These events
make configuration precedence and rejection decisions auditable without
exposing user-supplied values.

If an explicit file cannot be loaded, the warning records `failure_kind` as
`Missing` or `LoadError`. Verbose tracing uses only `path_hash` and
`path_present`; it never exposes a file name or full path. The unkeyed
`path_hash` is only a correlation identifier: it does not protect a guessable
path from disclosure.

Configuration tracing is disabled in JSON mode, including when `json = true`
comes from a configuration file. This keeps stderr empty for successful JSON
commands and reserves it for the single diagnostic document on failure.

For a terminal human-mode failure in either the early diagnostic-mode
preference pass or the full `config_merge` phase, the
`configuration load failed` event includes bounded `operation` and
`error_category` fields. JSON mode instead emits the diagnostic document.
Passing `--verbose` additionally emits one final `metrics snapshot` debug event
before Netsuke exits. The snapshot is an in-process diagnostic record, not a
metrics listener or a Prometheus endpoint. After a successful configuration
merge, verbosity can also come from `NETSUKE_VERBOSE` or `verbose = true` in a
configuration file. A configuration failure before that merge uses only CLI
`--verbose`.

The `metrics snapshot` includes the bounded configuration-load series:

- `netsuke_config_load_total`, with `outcome=success` or `outcome=failure`.
- `netsuke_config_load_duration_seconds`, with one sample for the startup
  configuration-load attempt.
- The phase-level `config_load_total` and
  `config_load_duration_seconds` entries, labelled with `phase=diag_mode` or
  `phase=merge`; the counter also carries the bounded outcome value.
- `netsuke_cli_config_discovery_total`, with `outcome=success` or
  `outcome=error`, and `netsuke_cli_config_discovery_duration_seconds`, which
  records the cached discovery pass duration.
- `netsuke_cli_path_validation_total`, with bounded `source=file` or
  `source=directory` and `reason=non_utf8`, counts raw CLI path rejections.
  When parsing exits early for one of these rejections, the counter is not
  present in a shutdown `metrics snapshot`.

For example, a missing explicit file reports the actionable error first, then
the bounded tracing fields and the snapshot (timestamps and metric values vary):

<!-- tested-example: guide-configuration-observability -->

```plaintext
Configuration file error in 'missing.toml': explicit configuration file not found
ERROR ... configuration load failed operation="diag_mode_resolution" error_category="io"
DEBUG ... metrics snapshot metrics=[...]
```

The snapshot is available for a configuration failure when `--verbose` was
supplied on the command line. A `verbose = true` setting in a file that cannot
be loaded cannot enable diagnostics because configuration merging has not
completed. JSON mode suppresses the tracing and snapshot so stderr remains one
machine-readable diagnostic document.

The metric series for configuration, recipes, manifest structure, environment
lookups, and schema admission are listed in the
[diagnostic metrics reference](#diagnostic-metrics-reference).

### Diagnose Ninja execution

Pass `--verbose` to see Ninja subprocess diagnostics on stderr. The
`Executing Ninja subprocess` informational event contains stable fields:
`operation`, `ninja_program`, `arg_count`, `env_override_count`,
`path_overridden`, and `suppress_stderr`. A debug-level companion event
contains the redacted command as `Executing command: ...`, including the
arguments used for the invocation. Control characters in that command, such as
line breaks and escape bytes in a target name, are shown as visible sequences
such as `\n` and `\u{1b}`. Ninja still receives the original arguments.

Ninja executable resolution also emits a debug event with `ninja_program` and
`source`. The source is `NETSUKE_NINJA` for a valid override and `fallback`
when the variable is unset, empty, or non-UTF-8. JSON mode suppresses these
tracing events so stderr remains parseable.

`NETSUKE_WHICH_WORKSPACE` switches off the explicitly requested
`cwd_mode="workspace-recursive"` workspace-tree search. Set it to `0`, `false`,
or `off` (case-insensitively) to disable that search; any other value, or
leaving it unset, keeps the recursive mode available. A non-Unicode value also
disables it and is treated as an explicit opt-out, emitting a warning.

The Ninja build, bundle-generation, and output-forwarding series are listed in
the [diagnostic metrics reference](#diagnostic-metrics-reference).

### Policy values and parsing

The CLI, configuration files, and the environment use the same policy values,
and policy names are matched case-insensitively in all three places. ASCII case
is ignored. Surrounding whitespace is not part of a policy spelling: a
configuration-file string keeps it, so `color = " always "` is rejected. An
unquoted environment value is trimmed, so `NETSUKE_COLOR=' always '` is
accepted, while quoting the value inside the variable keeps its spaces, so
`NETSUKE_COLOR='" always "'` is rejected. The accepted values are:

- `--color` and `color`: `auto`, `always`, or `never`.
- `--emoji` and `emoji`: `auto`, `always`, or `never`.
- `--progress` and `progress`: `auto`, `always`, or `never`.
- `--accessibility` and `accessibility`: `auto`, `on`, or `off`.

Lowercase spellings are used in help and examples. For instance,
`--color ALWAYS`, `color = "AlWaYs"`, and `NETSUKE_COLOR=ALWAYS` select the
same explicit colour policy as `--color always`, `color = "always"`, and
`NETSUKE_COLOR=always`. `auto` follows terminal and environment detection.
`always` or `never` makes colour, emoji, or progress behaviour explicit.
Accessibility uses `on` and `off` for its explicit values.

Netsuke has no interactive mode. It never prompts, and `no_input = false` is
rejected. Pass root `--no-input` in automation to state that requirement
explicitly and make the invocation self-documenting.

### Configure shell definitions

A shell definition names a shell, the program that name would run, and the
fixed arguments that program receives. Definitions are operator policy, because
a definition decides what Netsuke would execute. Only a system or user operator
configuration file may declare them:

<!-- tested-example: guide-configured-shell-definition -->

```toml
[[shells]]
name = "dash"
executable = "dash"
args = ["-c"]
```

A project `.netsuke.toml`, a file selected with `--config` or `NETSUKE_CONFIG`,
and the environment are all untrusted for this key. Netsuke rejects a `shells`
declaration from any of them, including one inherited through a project
`extends` chain, and stops before it compiles a manifest. The environment is
rejected even when a variable name normalizes to `shells`, such as
`NETSUKE_SHELLS` or `NETSUKE_SHELLS__0__NAME`.

Definitions merge by concatenation in merge order, so the merged sequence is
the registry. Nothing is replaced, keyed, or deduplicated, and an empty higher
layer neither clears nor narrows a lower one. Two rules then apply to the
merged registry: a definition may not reuse a built-in name (`sh`, `bash`,
`pwsh`, or `powershell`), and no name may be declared twice, including an
identical repeat. A violation rejects the whole registry rather than a partial
one.

Each field is validated as it is read:

- `name` is 1 to 63 bytes and matches `[a-z][a-z0-9_-]{0,62}`.
- `executable` is a bare program name or an absolute path. A relative path is
  rejected, and so is a path that is absolute by POSIX rules but names no drive
  or UNC share to Windows. Nothing probes the filesystem, so a definition
  naming a program that is not installed is accepted at configuration time.
- `args` has 1 to 16 elements and at most 4096 UTF-8 bytes in total, and no
  element may contain a NUL byte. Empty elements are allowed because some
  programs treat them as meaningful.

`args` is the fixed prefix of Netsuke's future invocation: the executable, then
these arguments, then exactly one rendered source argument. Choose a prefix for
which that invocation reaches the executable's own source evaluator. Netsuke
checks the structure of a definition only; it cannot establish that semantic
property for an arbitrary program, so the choice remains the operator's. For
`dash`, `["-c"]` is such a prefix.

A rejected definition reports the configuration key that failed, such as
`shells[0].executable`, and a bounded explanation. Diagnostics never print an
argument vector, an unbounded offending value, or an ambient environment value.
Each previewed value, unknown field name, and declaring path is capped at 64
emitted UTF-8 bytes after escaping, including any framing quotes and the `…`
marker. Control characters appear as escape sequences, and a long value is cut
only between complete characters and complete escape sequences. The cap applies
to each previewed value, not to the whole diagnostic.

#### How a configured shell is found

Netsuke resolves a shell name to one executable before a structured command
would run it.

Resolution reads the operator's `PATH`, and on Windows `PATHEXT`, once from the
process environment. A command's `env` overlay, a manifest value, or a rendered
template cannot supply or change either one, and the current directory and the
workspace are never searched.

`PATH` is split on the host's separator. A component is skipped, never
repaired, when it is empty, not absolute, not valid Unicode, contains a NUL, or
— on Windows — contains a double quote or names the `\\.\` or `\\?` namespace.
The remaining directories keep their order, and a skipped component is never
resolved against the current directory. When nothing is found, the diagnostic
reports how many entries were skipped and at most three of their positions and
kinds. An unset `PATH` is an unavailable shell rather than an empty search.

An absolute directory that the operator's `PATH` lists is trusted policy, even
when it lies inside a repository, as `npm run`, virtual environments, and
direnv can arrange. It is searched because the operator put it there; Netsuke
does not second-guess the value it was given.

On Windows, a bare executable is tried with each `PATHEXT` extension in order
inside each directory, and the first regular executable wins. An unset
`PATHEXT` uses the fixed
`.COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC` list. A present value
must be non-empty, and every entry must match `\.?[A-Za-z0-9]+` after trimming
spaces and tabs; a malformed value is rejected, never skipped and never
replaced with the default. Extensions are lower-cased, dot-prefixed, and
de-duplicated in first-seen order. A name whose last `.` is neither its first
nor its last character already carries an extension and receives no suffix, so
a definition for `python3.12` is looked up as written.

On Windows a bare name is also refused when it cannot be resolved safely: it
contains a control character or any of `<>:"|?*`, ends in a dot or a space, or
has a reserved stem such as `CON` or `COM1`. One such definition disables only
itself; `shell: true` is unaffected.

The `powershell` built-in, and therefore `shell: true` on Windows, is not
searched for at all. It binds the Windows PowerShell engine beneath the system
directory that the Known Folder API reports, and reads neither `PATH` nor
`PATHEXT`, so a copy in the workspace cannot displace it.

`bash` on Windows is searched like any other bare name and can resolve to the
Windows Subsystem for Linux launcher in `System32`. Use an absolute Windows
path, or `pwsh`, when that route is not wanted.

A resolved shell is a value: no command uses a named shell yet, named-command
execution remains a later task, and loading a definition never runs the program
it names.

## Control output and accessibility

Netsuke separates machine-consumable output from status information:

- stdout contains generated artefacts and subprocess stdout.
- stderr contains status, progress, timing, and diagnostics.

In JSON mode (`--json`), a successful command writes exactly one versioned
result document to stdout, with generated content embedded in `result.content`.
On failure, stdout is left empty and the single versioned diagnostic document
is written to stderr instead. Diagnostics therefore stay on stderr in both
modes, so a caller parsing errors reads stderr regardless of `--json`.

This makes redirection predictable:

<!-- tested-example: guide-output-streams -->

```sh
netsuke graph > build.dot
netsuke --progress never build
netsuke generate > build.ninja
```

### Accessible output

Accessible mode uses static, labelled status lines instead of animated progress.
`--accessibility auto` selects it when `TERM=dumb`, when `NO_COLOR` has a
non-empty value, or when `--color never` is selected. Select it explicitly with
`--accessibility on`, or force standard output with `--accessibility off`.

Precedence is explicit configuration first, then the environment.
`--color always` and `NETSUKE_COLOR=always` suppress the `NO_COLOR` trigger,
because an operator who asked for colour has overridden that ambient hint.
`TERM=dumb` is not a colour hint, though: it says the terminal cannot render
live redraws, so it still selects accessible mode under `--color always`. Use
`--accessibility off` to force standard output against it. `--accessibility on`
and `--accessibility off` take precedence over all of them: they name the
output mode directly rather than inferring it from colour.

A typical accessible build reports:

<!-- tested-example: guide-accessible-output -->

```plaintext
Stage 1/6: Reading manifest file
Stage 2/6: Parsing YAML document
Stage 3/6: Expanding template directives
Stage 4/6: Deserializing and rendering manifest values
Stage 5/6: Building and validating dependency graph
Stage 6/6: Synthesizing Ninja plan and executing Build
Build complete.
```

When stdout is redirected or connected to Continuous Integration (CI), task
progress falls back to text, so logs remain readable.

### Ninja status progress

Progress-aware Ninja output recognizes status lines in the
`[current/total] description` form. Netsuke retains at most 512 bytes while
considering a candidate line for progress. If a line exceeds that limit, its
bytes are still forwarded unchanged, but progress parsing is skipped through
the line's newline; parsing resumes with the next line. Controls in task
descriptions appear as visible escapes in Netsuke status messages. The original
child output is forwarded unchanged.

Custom `NINJA_STATUS` templates that preserve the recognized shape continue to
work. Unsupported shapes produce no task-progress update. `--progress never`
bypasses status parsing, while normal output forwarding remains unchanged.

### Colour

`--color` controls ANSI styling in Netsuke's own tracing messages on stderr,
Miette diagnostics on stderr, and Clap help and version output on stdout. It
does not recolour generated artefacts or output forwarded from Ninja or another
subprocess.

- `auto` styles a stream only when that stream is a terminal, `TERM` is not
  `dumb`, and `NO_COLOR` is absent or empty.
- `always` styles Netsuke-controlled output even when its stream is a pipe.
- `never` disables ANSI styling and acts like an internal `NO_COLOR` for
  automatic accessibility selection.

`--help` and `--version`, `help`, and `help <subcommand>` take their colour
from the last `--color` value on the command line, then `NETSUKE_COLOR`, then
`auto`; configuration files are never read to choose it. (`help targets`
differs; see below.) They do not all render in the same layer, though, and that
decides what `--json` can suppress:

- Clap renders `--help` and `--version` during parsing, before Netsuke starts.
  Their colour follows the startup hint, so `--color always --json --help`
  still styles that text.
- Netsuke renders `help` and `help <subcommand>` itself and returns before the
  configuration merge, so it applies the startup plan's colour. `--json`
  suppresses colour for these, but it does not turn them into a structured
  document: they still print help text, because a help topic has no JSON form.
  Use `help targets` for JSON output.

An explicit `--color always` can override the automatic colour suppression from
`NO_COLOR` and `TERM=dumb`, on either layer. Treat `--help` as a parser-level
question and `help` as a Netsuke command when scripting either.

`help targets` is the exception. It loads and validates the manifest, so it
takes the ordinary configuration path and resolves colour from the merged
configuration. It renders a plain catalogue with no ANSI styling under every
policy, including `--color always`: the styling it applies is limited to the
default and conditional markers and their emoji-or-ASCII form. JSON mode
suppresses colour for it as well, because `--json` selects the structured
document rather than the text catalogue.

Usage errors stay plain under every policy. So does the human-readable
configuration-load error message, because the configuration that would select a
colour policy has not been read yet. The structured `tracing` events emitted
alongside such a message — the ones carrying `operation` and `error_category` —
do follow `--color`, so `--color always` styles them even on a pipe. The
distinction is deliberate: the message is the guarantee, the diagnostic stream
is an implementation detail with its own documented policy.

### Emoji

Netsuke uses semantic text labels as well as glyphs; meaning is not conveyed by
colour alone. Emoji policy values are:

- `always`: Unicode status symbols.
- `never`: ASCII-safe prefixes.
- `auto`: Unicode in standard output and ASCII in accessible output.

### Progress policy

`--progress auto` and `--progress always` both request stage reporting.
`always` does not force animation into a pipe or a dumb terminal, and it does
not override accessible mode. Live redraws require standard output mode, a
terminal on stderr, and a redraw-capable `TERM`; otherwise progress is static
text. Task updates use plain text when stdout is not a terminal.

Verbose mode adds per-stage timing after a successful command. Failed commands
do not print a timing summary.

### JSON output

Use `--json` when a caller needs machine-readable command output. Every
invocation emits exactly one versioned JSON document: a result document on
success, written to stdout, or a diagnostic document on failure, written to
stderr while stdout stays empty. Generated stdout artefacts, such as the Ninja
text from `generate`, are carried inside the successful result document rather
than written as unstructured text.

JSON selection follows the normal configuration precedence: `--json`, then
`NETSUKE_JSON`, then `json = true|false` in a configuration file. Set
`NETSUKE_JSON` to exactly `true`, `false`, `1`, or `0`. Any other value,
including case variants, word variants, numbers other than `1` and `0`, and
text with surrounding whitespace, produces a configuration validation error
rather than silently falling back. A configuration file keeps strict Boolean
typing, so `json = 1` is rejected there. An explicit `--json` flag takes
precedence and bypasses parsing a lower-priority environment value. For example,
`NETSUKE_JSON=1 netsuke …` enables JSON output.

Environment keys are matched without regard to ASCII case, and surrounding
whitespace is trimmed, so `netsuke_json=1` selects JSON exactly as
`NETSUKE_JSON=1` does. This holds for the diagnostic mode chosen before the
configuration merge as well as for the merged value, so a configuration error
found during the merge is reported in the mode the variable selects.

The following command deliberately selects a missing manifest:

<!-- tested-example: guide-json-command -->

```sh
netsuke --json --no-input --file missing.yml build
```

The exact localized message can vary, but the diagnostic document written to
stderr has this shape:

<!-- tested-example: guide-json-output -->

```json
{
  "schema_version": 1,
  "generator": {
    "name": "netsuke",
    "version": "0.1.0"
  },
  "diagnostics": [
    {
      "message": "Manifest 'missing.yml' not found in the current directory.",
      "code": "netsuke::runner::manifest_not_found",
      "severity": "error",
      "help": "Ensure the manifest exists or pass `--file` with the correct path.",
      "url": null,
      "causes": [],
      "source": null,
      "primary_span": null,
      "labels": [],
      "related": []
    }
  ]
}
```

The common envelope fields are:

- `schema_version`: JSON envelope version.
- `generator`: Netsuke name and version.

Exactly one outcome branch is present:

- `result`: present only on success.
  - `command`: the command that completed, such as `build`, `clean`, `generate`,
    or `graph`.
  - `content`: the generated text artefact when the command would otherwise
    write it to standard output. In particular, `generate` embeds its Ninja
    manifest here when `--output` is not supplied. This field is `null` when
    the command produces no text artefact or writes it to a file.
  - `help targets`, `check`, and `check --explain` carry command-specific
    fields instead of `content`, with `command` set to `help-targets`, `check`,
    and `check-explain` respectively; see
    [Export dependency edges and raw recipes](#export-dependency-edges-and-raw-recipes)
    and
    [Lint a manifest with `netsuke check`](#lint-a-manifest-with-netsuke-check).
- `diagnostics`: present only on failure and contains ordered diagnostic
  objects.
  - `message`, `code`, `severity`, `help`, and `url`: primary details.
  - `causes`: ordered error-cause chain.
  - `source`, `primary_span`, and `labels`: optional source locations.
  - `related`: nested diagnostics using the same shape.

**Triage:** Treat schema version `1` as pre-stable in v0.1.0 and check
`schema_version` before parsing other fields.

## Configure network access

`fetch()` allows HTTPS by default. Network policy can be tightened or extended
with global flags or their configuration equivalents. Fetch policy has a trust
boundary that differs from ordinary configuration precedence: system and user
configuration, `NETSUKE_` environment variables, and explicit CLI options are
operator policy, while every occurrence in the selected project configuration
chain is an untrusted project request.

- `--fetch-allow-scheme <SCHEME>`
- `--fetch-allow-host <HOST>`
- `--fetch-block-host <HOST>`
- `--fetch-default-deny`
- `--trust-project-fetch-policy`

By default, the project chain may only narrow the operator policy. A project
`fetch_default_deny = true` can enable default-deny, but a project
`fetch_default_deny = false` cannot disable an operator's default-deny setting.
Project `fetch_block_host` entries accumulate with entries from the other
layers, and a block always wins over an allow. Project-chain
`fetch_allow_scheme` and `fetch_allow_host` entries are ignored by default; no
project-chain file can enable them by setting `trust_project_fetch_policy`
itself.

A project-chain `fetch_block_host` value must be an array of valid host
patterns. A `null`, a scalar, an object, a non-finite TOML float such as `nan`
or `inf`, or an array containing an invalid element stops loading with a
validation error that names `fetch_block_host`; no discovered file layer is
then merged. An empty array adds no restriction and removes none.

For example, if `.netsuke.toml` extends `policy.toml`, grants in either file
are project-chain requests and need operator opt-in before they can widen the
fetch policy. A `trust_project_fetch_policy = true` in `policy.toml` is also
quarantined and cannot authorize those grants; trust must come from system,
user, environment, or CLI configuration.

An operator who deliberately trusts a checkout can set
`trust_project_fetch_policy = true` in system or user configuration, set
`NETSUKE_TRUST_PROJECT_FETCH_POLICY=true`, or pass
`--trust-project-fetch-policy`. With that opt-in, project allow-scheme and
allow-host entries are appended to the operator values in dependency-first
order, with the primary file last. A present `fetch_default_deny` value from
the project chain applies directly; the last present project value wins. The
opt-in is resolved only from operator-controlled layers, so no project-chain
file can self-authorize. When a file is reached from both operator and project
roots, each occurrence retains its own authority.

Host patterns may contain wildcards such as `*.example.com`. A block rule wins
over an allow rule. `--fetch-default-deny` permits only explicitly allowed
hosts.

Exact and wildcard host matching ignores one terminal DNS dot: `example.com`
matches `example.com.`, and `*.example.com` matches `sub.example.com.`. The
wildcard does not match the apex, so `*.example.com` does not match
`example.com.`.

Avoid placing secrets in URLs. Netsuke logs hosts and cache keys rather than
complete URLs, but downloaded content and commands still run within the host
trust boundary.

## Control manifest environment access

The Jinja `env()` helper can read process environment variables while rendering
a manifest. Configure exact variable names with `env_allow_var` and
`env_block_var` as arrays in a Netsuke configuration layer:

<!-- tested-example: guide-manifest-environment-policy -->

```toml
env_allow_var = ["CI", "PACKAGE_REGISTRY_TOKEN"]
env_block_var = ["AWS_SECRET_ACCESS_KEY", "GITHUB_TOKEN"]
```

This example writes the environment equivalents as serialized JSON arrays:

<!-- tested-example: guide-manifest-environment-policy-env -->

```sh
NETSUKE_ENV_ALLOW_VAR='["CI","PACKAGE_REGISTRY_TOKEN"]'
NETSUKE_ENV_BLOCK_VAR='["AWS_SECRET_ACCESS_KEY","GITHUB_TOKEN"]'
```

CLI flags take one exact name and may be repeated:

<!-- tested-example: guide-manifest-environment-policy-cli -->

```sh
netsuke --env-allow-var CI --env-allow-var PACKAGE_REGISTRY_TOKEN \
    --env-block-var AWS_SECRET_ACCESS_KEY --env-block-var GITHUB_TOKEN
```

With neither effective list configured, `env()` remains default-allow for
compatibility. Adding at least one effective `env_allow_var` entry makes the
allowlist restrictive: only listed names may resolve. An `env_block_var` list
without an allowlist blocks only its listed names. A blocklist entry always
overrides an allowlist entry. Every entry is one exact variable name; this
policy has no glob or pattern matching. `env_allow_var` entries from project
occurrences selected through `.netsuke.toml` and its `extends` chain are
removed before policy composition. This prevents a checkout-controlled ancestor
from widening the operator allowlist or activating default-deny.
`env_block_var` entries remain cumulative because they only restrict access. A
project-chain `env_block_var` value must be an array of strings. A `null`, a
scalar, an object, a non-finite TOML float such as `nan` or `inf`, or an array
containing a non-string element stops loading with a validation error that names
`env_block_var`; no discovered file layer is then merged. An empty array adds
no restriction and removes none. Operator chains and unrelated explicit
configuration chains retain their grants; a file reached from both project and
operator roots keeps its separate authority for each occurrence.

This policy reduces secret ingress into rendered manifest fields. It does not
make rendered manifest contents safe to log: allowed values still require the
existing output and logging discipline.

## Configure file reading limits

The `contents`, `linecount`, `hash`, and `digest` template filters read files
through a shared byte budget so a checkout entry cannot exhaust Netsuke's
memory or CPU. The default budget is 8 MiB per read, matching the `fetch()`
response limit.

The budget counts bytes and is inclusive: an empty file and a file exactly at
the limit are accepted, while one byte more is refused. Every positive `u64`
budget, including `u64::MAX`, is valid. A refusal returns no content at all,
never a truncated prefix. The budget is charged as bytes arrive, and the read
asks for at most one byte past the remaining budget, so proving a file is over
budget does not require reading it out.

Every request resolves through the workspace capability rather than the process
working directory. A relative path is read beneath the configured workspace
root, and an absolute path is accepted only when it lies beneath that root. A
`..` component keeps the meaning the filesystem gives it: `sub/../file` reads
the root's `file`, because `..` steps back out of the ordinary directory `sub`,
while `alias/../file` reads `file` beside whatever directory the link `alias`
points at. A request that climbs above the root — at its start or after naming
a directory — or that reaches outside it through a link in an intermediate
component is refused with a diagnostic naming the path and the workspace
boundary. The refusal never reads the file first, so it cannot disclose
contents.

The reading filters also refuse to follow a symlink as the final path component
and reject anything that is not a regular file once opened, including FIFOs and
device nodes. A symlinked directory used _inside_ a path is followed only when
its target is written as a relative path and stays within the workspace: a
target that leads outside is refused like any other escape, and a target
written as an absolute path is refused even when it resolves inside, because
the capability cannot tell where an absolute target points. On Windows that
final-component refusal covers every reparse point, not only symlinks:
junctions, volume mount points, and other tags such as deduplication or cloud
placeholders are all rejected, including tags Windows may add later. Only the
final component is judged that way: a directory link earlier in the path is
resolved as described above, so a reparse point there is followed when its
target is written as a relative path and stays within the workspace.

On Unix the refusal is stated twice, because the two paths a read can take
consult different things. Linux normally resolves the whole path in one
`openat2` call, where the open's own `O_NOFOLLOW` flag is decisive. macOS,
Linux kernels before 5.6, and any host whose security policy refuses `openat2`
make cap-std resolve the path one component at a time instead, and that
resolver consults cap-std's logical policy rather than the raw flag. Netsuke
sets both, so the policy holds on every path. A template cannot observe the
difference: a final symlink is refused with the same diagnostic either way.

`follow_symlinks=true` waives that final-component refusal, and only that. The
capability that anchors every read in the workspace is unaffected, so the
absolute-target rule above still applies: such a link is refused with a
diagnostic reporting that a path led outside the filesystem, even when the
target is in fact inside the workspace. Relativity of the _link target_, not
containment of the resolved path, is what that check tests.

A relative-target link is the supported form, but it is resolved from the
capability opened for the requested file's own parent directory rather than
from the workspace root. A link such as `../outside/secret` is therefore
refused when the parent is opened, and so is `sub/link -> ../file` even though
`file` sits inside the workspace: `..` would leave the `sub` capability the
read was anchored at. Either name the target directly or place the link where
its target stays beneath the same parent. On Windows a junction cannot be a
relative-target link at all, because `mklink` records an absolute target, so a
junction is always refused under either policy. Templates that deliberately
read through a final symlink can pass the opt-in to accept it:

<!-- tested-example: guide-file-follow-symlinks-expression -->

```jinja
{{ 'generated/version.txt' | contents(follow_symlinks=true) }}
```

A single call may lower the budget with `max_bytes`, but never raise it above
the 8 MiB ceiling:

<!-- tested-example: guide-file-max-bytes-expression -->

```jinja
{{ 'fixtures/big.bin' | hash(max_bytes=1024) }}
```

Reads that exceed the budget fail with a diagnostic naming the path and the
limit, never the file contents. The 8 MiB ceiling is fixed for the `netsuke`
command in this release: no configuration key, environment variable, or flag
changes it. Use per-call `max_bytes` to narrow one input, and split or
pre-process an input that legitimately exceeds the ceiling.

## Interpret failures

Netsuke reports failures at the earliest stage that can identify them:

- YAML failures include locations when the parser provides them.
- Schema failures identify unknown or malformed fields.
- Jinja failures report undefined values or invalid helpers, with the template
  position.
- IR failures report missing rules, duplicate outputs, and dependency cycles
  before Ninja starts. See
  [Dependency and build-graph semantics](#dependency-and-build-graph-semantics)
  for the cycle scope.
- A Ninja program that cannot be started reports its own diagnostic, naming the
  program Netsuke tried to run and offering the installation and
  `NETSUKE_NINJA` remedies.
- Ninja failures retain the subprocess exit status, and the summary reports the
  status Ninja returned. Human mode forwards Ninja's output as the build runs;
  JSON mode drains it so stderr stays one machine-readable document, leaving
  only the command-list attribution Netsuke recovers from the output tail.

Human diagnostics include remediation hints where one is available. JSON mode
exposes the same information as fields. Neither Ninja diagnostic names the
temporary build file Netsuke generated, because that file is an implementation
detail that says nothing about the fault.

A macro-to-macro `{% call %}` failure names its definition-order remedy. See
[Call another macro from a macro](#call-another-macro-from-a-macro) for the
reorder that fixes a definition-order fallback, and for the expression-form
`when` path that reordering cannot fix.

### Read a manifest failure in human mode

Verbose workspace logs escape control characters in directory and manifest
names. For example, a newline in a name appears as `\n` on the same line.

When a run fails while loading the manifest, human mode reports one diagnostic,
chosen in the same order JSON mode uses: the first runtime error, then the
first manifest error, then the diagnostic report beneath it. Both modes
therefore name the same fault, at the same depth.

Whether that diagnostic replaces the "Failed to load manifest at …" context
line depends on whether it can point at a place in the manifest:

- A YAML parse failure shows a rendered snippet that quotes the offending line
  and marks it. The snippet already names the manifest, so the context line is
  omitted rather than repeated.
- A schema rejection, such as an unsupported `netsuke_version`, keeps the
  "Failed to load manifest at …" context line, because a schema rejection has
  no source snippet to draw. Where Serde identifies the expanded field, the
  diagnostic includes its path, for example `rules[0].name`. The path and the
  parser's reason, which may quote a manifest key, each escape terminal
  controls and show at most 128 characters including the ellipsis. A value of
  the wrong type is named with the type it should have, for example
  ``targets[0].phony: invalid type: integer `7`, expected a boolean``. Recipe
  errors are shown in the selected locale only. JSON mode reports the same
  path, reason and bounds in `message` and `causes`.
- A runner failure, such as a missing manifest, prints its own diagnostic: a
  stable code, the localized summary, and recovery help. There is no context
  line to repeat, so the diagnostic is the whole report.

The rule is that a diagnostic is self-contained when it names both its source
and a labelled span within it. Only then does it stand alone as the whole
report.

### Read an ordinary failure in human mode

Graph, interpolation, and Ninja-synthesis failures carry no diagnostic of their
own. Human mode prints the context line and, beneath it, the ordinary cause
chain that names the fault. A missing rule therefore reports both the enclosing
build step and the failing reference:
`X Error: Failed to build graph from the manifest.` followed by
`x Rule 'missing' referenced by target 'hello.o' was not found.`.

A cause is omitted when it repeats the context line or the cause above it, so
each distinct message appears once. Default and `--verbose` output disclose the
same causes; verbose mode adds tracing and timing rather than deepening the
diagnostic. JSON mode reports the same messages in the `causes` array.

An interpolation rejection names the syntax it refused, such as
`unmatched backtick`, rather than quoting the recipe. A rendered command may
already contain a value resolved from the environment, so repeating it would
disclose that value in default human output. The cause is displayed in the
selected locale in both human and JSON output; the Rust `reason` field remains
a static English description, and the rejected command is not rendered.

YAML parse failures include a line and column and draw a labelled snippet that
quotes the offending line, so the snippet replaces the context line rather than
repeating it. Structure failures name the unknown or malformed field but draw
no snippet, and template failures name the failing operation and the template
position. Both keep the "Failed to load manifest at …" context line above them.

### Read a Ninja failure in human and JSON mode

Netsuke distinguishes a Ninja program it could not start from a build Ninja ran
and failed.

A missing or non-executable program produces
`netsuke::runner::ninja_spawn_failed`. Its summary reads
``Could not start the Ninja program `ninja`.``, naming the program Netsuke
attempted, and its cause is the operating system error, such as
`No such file or directory (os error 2)`. The help line offers both remedies:
install Ninja so the attempted program exists on `PATH` and is executable, or
set `NETSUKE_NINJA` to the path of a Ninja executable.

When Ninja starts but an action fails, the diagnostic is
`netsuke::runner::ninja_failed`. Its summary reads
`Ninja reported a build failure (exit status 1).`, reporting the status Ninja
returned, and its cause keeps Ninja's own `ninja exited with …` text, including
command-list attribution when Netsuke recovered it. The status phrase in the
summary is localized with the rest of the sentence; the platform's own wording
appears only in the cause. A failed `clean` identifies the tool instead, with
the summary ``Ninja tool `clean` reported a failure (exit status 1).``

In JSON mode both variants publish the same code, message, help, and cause
chain as fields in the single stderr document. Automation can therefore branch
on `code` without parsing the summary, and an operator reading human output
sees the same attribution.

When configuration loading fails in human mode, the trace event for the failure
carries structured `operation` and `error_category` fields. `operation` is
`diag_mode_resolution` for the early diagnostic preference phase or
`config_merge` for the full configuration-merge phase; `error_category` is `io`,
`validation`, or `parse`. Paths and display text are never recorded. JSON mode
preserves the diagnostic document as the machine-readable failure output.

The `--verbose` flag enables diagnostic tracing, successful timing summaries,
and the final metrics snapshot described in
[Diagnose configuration selection](#diagnose-configuration-selection). It is
suppressed in JSON mode so stderr remains parseable.

Graph-generation tracing has a strict privacy boundary. At `DEBUG` and `TRACE`,
it does not emit the manifest AST, target or dependency names, recipe commands,
variable values, macro bodies, paths, or any other manifest content. The
retained telemetry is bounded: a trace span; fixed `recipe_shell`, `outcome`,
and `error_category` fields; the `netsuke_runner_graph_generations_total`
counter; and the `netsuke_runner_graph_generation_duration_seconds` histogram.

For manifest-specific diagnostics, use an explicit, access-controlled
diagnostic workflow. There is no replacement log because manifest content may
be sensitive and unbounded.

## Review the safety boundary

Do not run an untrusted `Netsukefile`. Prefer explicit inputs, avoid embedding
secrets in commands or URLs, and pin dependencies used by recipes.

Netsuke reduces some common quoting mistakes, but it is not a sandbox:

- `{{ ins }}` and `{{ outs }}` are quoted as path arguments.
- Arbitrary Jinja values in `command` and `script` are not automatically
  shell-quoted.
- On Windows, legacy recipes use the
  [Windows legacy recipe contract](#windows-legacy-recipe-contract) unless
  `NETSUKE_WINDOWS_SHELL=bash` selects the explicit Bash compatibility route.
  On Unix, scripts use `/bin/sh -e` as their final interpreter, including when
  the Bash compatibility route supplies the outer `bash.exe`, and their bytes
  reach it unchanged.
- `shell`, `grep`, `fetch`, filesystem helpers, and ordinary recipes interact
  with the host.
- The file-reading filters (`contents`, `linecount`, `hash`, `digest`) process
  at most the configured byte budget, do not follow final symlinks by default,
  and require the opened object to be a regular file. Set
  `follow_symlinks=true` to follow a final symlink with a relative target
  within the workspace capability. See
  [Configure file reading limits](#configure-file-reading-limits).
- `glob` restricts its filesystem metadata access to a capability handle
  scoped to the pattern's literal directory prefix, so it cannot inspect
  anything outside the subtree the pattern can match; the pattern match walk
  itself still uses ambient filesystem access.
- Verbose glob tracing replaces every caller-controlled path field — patterns,
  prefixes, and sampled relative matches — with the stable `<redacted>` marker.
  Aggregate metrics retain only bounded status and reason data. Error messages
  may retain the original input so invalid patterns can be explained.
- `raw` template output and handwritten shell fragments remain the manifest
  author's responsibility.
- On Unix and in the explicit Windows Bash compatibility route, `shared` is
  the default for command lists: each entry uses the generated brace/eval
  boundary in the current shell, so its working-directory, environment, and
  shell-variable changes reach later entries. In isolated mode, each brace/eval
  group runs in a subshell from the action baseline; a successful `exit` or
  direct `exec` ends only that entry. Both modes keep the fail-fast `&&` chain.
  An entry may start at most one background job; Netsuke waits for that job
  before moving to a later entry and rejects multiple or dynamically hidden
  jobs during Ninja generation. Structured or nested `exec` forms are also
  rejected. Failure diagnostics include the action fingerprint and one-based
  entry position when Netsuke can attribute the failed list entry.
- On Windows in the default PowerShell route, `shared` command lists use one
  PowerShell process and carry location, `$env:`, and variable changes forward.
  With `command_isolation: isolated`, each entry runs in a fresh child process
  from the action's working-directory and environment baseline; a successful
  `exit` ends only that entry. Netsuke checks `$LASTEXITCODE` after each entry
  and stops before a later entry can overwrite a failure. Multiple native
  commands inside one entry are not individually instrumented; isolated
  children keep cmdlet errors fail-fast while native stderr alone does not stop
  the list. The POSIX brace-group, `eval`, background-job, and `exec`
  restrictions do not apply to this route.
- Write shell dollar expressions normally. `$PATH`, `$RUSTFLAGS`, `$in`,
  `$out`, `$ins`, and `$outs` are literal shell variables in both `command:` and
  `script:` recipes; PowerShell routes use `$name` or `$env:NAME`. Netsuke
  escapes those dollars as `$$` only in generated Ninja so the shell receives
  them unchanged. `{{ ins }}` and `{{ outs }}` are the only Netsuke markers for
  input and output paths. The rules for where a marker may appear are in
  [Path markers in POSIX and Bash recipes](#path-markers-in-posix-and-bash-recipes)
  and
  [Path markers in PowerShell recipes](#path-markers-in-powershell-recipes).
- Build and default-target paths escape a literal space as a `$` followed by a
  space, Ninja's own path escape. They reject `|` and control characters, which
  Ninja's path grammar cannot represent, and also reject `$` and colon, which
  Ninja can escape but Netsuke does not yet accept.
- Emitted metadata is escaped separately from paths. A literal dollar in a
  description, `depfile`, `deps`, or `pool` is doubled, so a `depfile` of
  `$out.d` is written as `$$out.d` and Ninja reads the literal name rather than
  a variable reference. Generation rejects newline, carriage-return, and NUL
  characters in those fields. A recipe that must name an executable phony
  edge's hidden output cannot use any of those spellings; it opts in to the
  reserved `NETSUKE_PHONY_OUT` variable described under
  [Build a graph directly](#build-a-graph-directly).
- Because that dollar is a literal, a description does not expand Ninja
  variables. A description of `CC $out` prints `CC $out`, not the output path.
  Dynamic metadata has no replacement mechanism yet; a description that names
  its output is follow-up work.
- **Migration:** replace the historical manifest spelling `$$PATH` with
  `$PATH`. On POSIX and Bash routes, `$$` is the shell's process identifier;
  PowerShell interprets `$$` as its automatic variable containing the last
  token received by the session. Keeping the extra dollar can therefore change
  the command's result. Replace any former `$in` or `$out` path placeholder with
  `{{ ins }}` or `{{ outs }}` respectively. Those are the only Netsuke markers;
  `$in`, `$out`, `$ins`, and `$outs` are shell variables.

The recipe interpolation terms have distinct roles:

- **Marker:** a Netsuke-owned `{{ ins }}` or `{{ outs }}` placeholder that
  Netsuke rewrites to input or output paths.
- **Internal token:** a private sentinel that stands in for a marker between
  the first rendering stage and the later interpolation stage. It can be left
  in a generated recipe only where a marker sat in text that Netsuke does not
  interpolate, such as a comment or a heredoc body. The shell still processes a
  heredoc body according to its normal expansion rules.
- **Shell variable:** handwritten shell text such as `$PATH`, `$in`, `$out`,
  `$ins`, or `$outs`, which Netsuke leaves unchanged before the Ninja backend
  doubles the dollar sign.

### What Netsuke quotes and what it rejects

Only Netsuke's own path substitutions receive automatic shell quoting. POSIX
and Bash recipes use `shell-quote` and context-aware encoding; PowerShell uses
a single-quoted path literal, and only at unquoted insertion sites. With an
existing `input file.txt`, this POSIX example passes the input path as one
argument and produces `output.txt`:

<!-- tested-example: guide-quoted-path-manifest -->

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input file.txt
    command: 'cat {{ ins }} > {{ outs }}'
defaults: [output.txt]
```

Netsuke rejects a marker inside a backtick command substitution on POSIX and
Bash, and inside `$( … )` on every shell route, in both recipe kinds. This
marker boundary is a promised invariant. The next manifest is rejected before
Ninja runs, because its marker sits inside backticks. Run
`netsuke --locale en-GB generate` to see the cause: the default human output
names `Invalid command interpolation:` followed by
`recipe marker inside a protected shell region`. The diagnostic never repeats
the recipe, whose rendered text may already contain a value resolved from the
environment.

<!-- tested-example: guide-backtick-rejection-manifest -->

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'echo `cat {{ ins }}` > {{ outs }}'
defaults: [output.txt]
```

Backticks and `$( … )` written without a marker stay live: on Unix, Ninja
passes the command text to `sh -c`, and Netsuke does not sanitize it.

Two further checks apply to POSIX and Bash `command:` recipes only; `script:`
recipes and PowerShell skip both.

- **The backtick count.** A recipe with an odd total count of backticks after
  substitution is rejected. The count is conservative and includes backticks
  inside single quotes; it is not a shell parser. A future release may accept
  more without a breaking change. Balanced command substitutions the author
  wrote remain live.
- **The `shlex` guard.** A recipe must pass `shlex::split` after substitution,
  or it receives the same localized diagnostic during lowering. Netsuke does
  not execute the returned tokens. `shlex` performs no expansion and treats
  backticks as ordinary characters, so passing the guard does not make a
  command safe: do not use it as an injection check.

Rejection by the `shlex` guard is part of the observable contract, but the
precise accepted set is not a stability commitment: it depends on the `shlex`
version resolved when Netsuke was built. A future version that accepts
previously rejected text is not a breaking change; rejecting previously
accepted text is a defect to record in the changelog, not a policy change.

### Path markers in POSIX and Bash recipes

On POSIX and Bash routes, Netsuke encodes a marker for its unquoted,
single-quoted, or double-quoted shell context, and rejects one in a command
substitution or backticks. An unquoted `)` that would close the region that
opened an open backtick is rejected, as is a closing backtick seen while a
`$()` opened inside it is still open; both fail with an invalid-command error,
because the backtick's saved quote state must return to the region that opened
it. A `)` quoted inside the backtick body stays literal.

A `#` starts a comment only outside quotes, at the beginning of input or after
a space, tab, newline, or one of `;`, `&`, `|`, `(`, `)`, `<`, and `>`. A `)`
that closes `$(...)` or `$((...))` stays part of the surrounding word, so `#`
immediately after it does not start a comment. A non-breaking space or another
non-ASCII space before `#` does not start a comment, so a quote after it still
opens or closes a quoted region.

Netsuke also rejects a marker that directly follows an unpaired backslash,
because that backslash would escape the first character of the substituted
path; write `\\{{ outs }}` to keep one literal backslash, or place the marker
inside single quotes.

On POSIX and Bash routes, Netsuke also rejects a marker inside a Bash ANSI-C
string (`$'…'`), because a backslash controls the character after it there and
the ordinary single-quoted encoding can close the string early. Marker-free
`$'…'` text is copied unchanged, and a marker after its closing quote is
encoded for its unquoted site; use an unquoted, single-quoted, or double-quoted
site for a marker that must appear alongside ANSI-C text. The rejection is
identical for `Posix` and `Bash` recipes even when the host's `/bin/sh` has no
`$'…'` syntax, because Netsuke cannot see which interpreter finally runs the
recipe. A string whose body contains a backslash is refused outright, because
its extent differs between the two readings; an escape-free string such as
`$'a b'` is accepted. A Bash locale translation string (`$"…"`) is not an
ANSI-C region: a marker in one takes the ordinary double-quoted encoding. See
[ADR-0027](adrs/adr-0027-command-placeholder-contract.md).

A heredoc in a `script:` recipe has its own boundary: Netsuke interpolates a
marker in the delimiter word, but leaves a marker in the body unchanged. The
shell still processes the body according to its normal heredoc rules, including
parameter and command substitutions when the delimiter is unquoted. The body
ends at the line that spells the delimiter, so a marker on a later line is
interpolated again.
[Heredoc delimiters and bodies](#heredoc-delimiters-and-bodies) gives the
delimiter, boundary, and ANSI-C rules in full.

### `case` inside a command substitution

A `)` that ends a `case` pattern is an operator, and the scanner recognizes a
`case` that starts a substitution or begins a command after `;`, `&`, `|`, a
newline, `(`, the opening `{` of a brace group, an unquoted `time` option such
as `-p`, or a `coproc` name, so `$( { case x in x) ... ;; esac; } )`,
`$(time -p case x in x) … ;; esac)`, and
`$(coproc jobs case x in x) … ;; esac)` all keep their bodies inside the
substitution. Bash's optional `(` before a pattern list is recognized too, so
`$(case x in (x) ... ;; esac)` interpolates normally. The opener starts the
pattern list, so a pattern spelled `esac`, as in
`$(case esac in (esac) ... ;; esac)`, is pattern text rather than the
construct's end; a marker in that arm is refused like any other marker inside a
substitution. A `case` hidden behind a quoted or expanded `coproc` name, a
quoted `time` word, or a variable assignment or redirection is not recognized;
Netsuke rejects the recipe with an invalid-command diagnostic when a later path
marker would otherwise be encoded for the wrong context, so write such a case
at the start of the substitution or of a brace group. That rejection matches
raw text too, so argument data such as `grep case in file` in a substitution
followed by a later marker is rejected as well. The scanner cannot otherwise
distinguish a pattern terminator from one that closes a substitution, so a
substitution containing the `case` reserved word is rejected when a `)` is
immediately followed by `#`. The guard matches a whole-word `case` followed by
a whole-word `in` in the substitution's raw text, so quoted argument data that
keeps them adjacent, such as `printf %s 'x case in y'`, also trips it; that
over-approximation keeps the check independent of a second parse. A quote
between the two words breaks the pair, so a wholly quoted header such as
`printf '%s' 'case in'` is accepted. To clear a rejection, separate a real
comment from the closer with whitespace, or keep a literal `#` in a quoted
region or escape it as `\#`; the
[v0.1.0 migration guide](v0-1-0-migration-guide.md#separate-a-substitution-closer-and-a-following-)
shows a form that preserves the emitted word and one that turns the text into
a comment.

### Path markers in PowerShell recipes

In PowerShell `command:` and `script:` recipes, markers are valid only at
unquoted sites. Netsuke rejects markers in single-quoted strings, double-quoted
strings, here-strings, `$()`, and immediately after a backtick. Netsuke rejects
markers in the raw native-command region after PowerShell's `--%` stop-parsing
token. That region ends at a newline or pipeline character; a semicolon does
not end it, and scanning resumes after the boundary. Only ASCII double quotes
are modelled for pipeline detection; a single quote, backtick, or typographic
quote in the raw region makes later markers fail closed. The path text
otherwise reaches the native command literally instead of being interpreted as
Netsuke's quoted path literal. PowerShell scripts have no inert comment
regions: plain line-comment text leaves later markers eligible for
interpolation, while scanner-sensitive syntax after a comment boundary or any
mid-token `#` can make later markers fail closed. A mid-token hash includes a
compact comment after a static member access, such as `[string]::Empty#`. This
includes a block-comment opener, quotes, backticks, or substitution syntax. In
particular, an apostrophe in a comment can make a later marker fail closed.
Typographic PowerShell quote characters also make later markers fail closed. A
braced variable such as `${env:NAME}` or a here-string opened inside `$()` also
makes later markers fail closed. PowerShell path bindings use a single-quoted
literal that is unsafe inside an existing string. Markers touching any
PowerShell single-quote character, including typographic forms, or another
marker are also rejected because the literals could merge with adjacent string
or argument text.

### Heredoc delimiters and bodies

Netsuke tracks POSIX heredoc bodies so it never lowers a path marker into text
the shell still expands. The rules below restate the shell's own word and line
boundaries:

- A `<<-` heredoc allows a tab-indented delimiter line, and Netsuke strips the
  leading tabs before comparing it. The delimiter word ends only where the
  shell's token rule ends it: at an ASCII space, tab, or newline, or at one of
  `;`, `&`, `|`, `(`, `)`, `<`, and `>`. A non-ASCII space, carriage return,
  vertical tab, or form feed stays part of the delimiter, so the closing line
  must spell the complete word. For a delimiter written `EOF` followed by a
  no-break space and `X`, a body line spelling only `EOF` stays body text, and
  the heredoc ends only at the line spelling all three components. A body line
  that repeats only the visible prefix does not end the body.
- A delimiter form Netsuke cannot model safely is rejected rather than guessed.
  The rejected forms are a missing delimiter, a leading unquoted `#`, an
  unclosed quote, a trailing backslash, a backslash-newline continuation
  whether it is unquoted or inside double quotes, and an unescaped `$` or
  backtick outside single quotes. The displayed cause follows the selected
  locale; the bounded static reason remains available to Rust callers.
- Write the delimiter immediately after `<<` or `<<-`, close every quote, and
  keep the whole word on one line. Quote any part that must survive literally,
  as in `<<'$DELIM'`. A backslash-escaped `\$` or `` \` `` is also accepted,
  because the shell performs no expansion on it. Either form quotes the
  delimiter, and the shell then performs no expansion anywhere in the body, so
  keep an unquoted literal delimiter such as `<<END` when the body must expand.
- A marker immediately after an unpaired backslash is rejected here too, for
  the reason given in
  [Review the safety boundary](#review-the-safety-boundary). Each escaped
  backslash pair renders one literal backslash before the marker, so
  `<<\\{{ ins }}` is accepted and its terminator line begins with that one
  backslash. Single quotes make a backslash literal, so `<<'\{{ ins }}'` is
  also accepted.
- A marker inside a delimiter expands to every bound path, so a marker that
  binds more than one path renders several words. Netsuke reparses the whole
  rendered word and rejects one that leaves text outside it, rather than
  guessing which word the shell keeps. A repeated marker that joins two
  multi-path bindings fails for the same reason.
- An unquoted delimiter leaves the body subject to shell expansion, so the
  shell removes backslash-newline throughout the body before it looks for the
  terminator. A trailing backslash run of odd length therefore continues the
  line, and only the completed logical line can end the body. An even-length
  run is literal backslashes: the line stands alone, so the next line is
  compared as its own line, and a terminator there ends the body with whatever
  follows it read as shell code rather than as body text. A quoted delimiter
  suppresses that joining, and `<<-` strips leading tabs only at the start of a
  logical line.
- A `#` inside a `${ }` parameter expansion is expansion syntax rather than a
  comment, and `${name# #}` is one such pattern removal, so the rest of that
  line stays ordinary text and a heredoc declared on it is still recognized.
  Braces inside a command substitution belong to that substitution, `$( )` and
  backticks alike, so in `${name:-$(printf }) # #}` the brace inside `$( )`
  leaves the expansion open and the number signs that follow are still
  expansion text. Only the final `}` closes it: a `#` that begins a word after
  that brace starts an ordinary comment and hides any heredoc later on the
  line. Conversely, a `#` inside a command substitution is still a comment when
  the substitution itself sits inside an open `${ }`.
- A `<<` inside a `$(( ))` arithmetic expansion is a left shift, not a heredoc,
  so arithmetic expressions pass through unchanged.
- A body starts only at the unquoted newline that ends its declaring command
  line. A newline inside a quoted argument is part of that argument, so the
  body waits for the line that closes the quote. A newline in a shell region
  other than the one that declared the body, such as `$()`, backticks,
  `$(( ))`, an open `${ }`, or a substitution region that has already closed,
  cannot be placed at the declaring line, so a pending body there is rejected
  with an invalid-command diagnostic naming the rejected boundary rather than
  started in the wrong place. A declaration and its newline inside the same
  `$()` region remain supported. An escape-bearing ANSI-C string, such as
  `$'a\'b'`, is rejected wherever command text is scanned: Bash and the POSIX
  quote rules end that string at different quotes, so no later boundary,
  declaration, or marker can be placed reliably. Heredoc bodies and comments
  are copied without the check, so an ANSI-C string there is left to the shell.
  An escape-free `$'...'` string is accepted. The end of the script is not a
  boundary: in a script, a body that never reaches its terminator is not
  reported, and the remaining text is copied literally. A command recipe
  rejects an unmatched quote in that text as an invalid command, so keep the
  terminator inside the recipe.

## Use a release candidate in downstream CI

Downstream projects can use the public
`.github/actions/install-release-candidate` action to run their quality gates
against one exact Netsuke revision. Pin the action reference and both inputs to
the proposed candidate, including its expected package version:

<!-- tested-example: guide-release-candidate-action -->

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

The required `revision` input is fetched and checked out, then compared with
the resolved Git commit. It is fetched from the GitHub `owner/name` named by
the optional `repository` input, which defaults to `leynos/netsuke`. Name the
fork when testing a candidate that exists only there. The action builds that
checkout with `cargo build --locked --release --bin netsuke`, in the same shape
as a shipped release, so a hosted runner needs no `mold` linker, and runs
`netsuke --version`. It fails before exposing outputs if either the revision or
the reported version does not match the inputs, or if the locked build fails.

On success, `steps.netsuke.outputs.binary` is the absolute path to the built
binary, while `revision` and `version` report the verified commit and package
version. The action selects `netsuke.exe` on Windows and `netsuke` elsewhere;
the downstream workflow can therefore pass the same output to its selected gate
on each platform.

Netsuke's own release is admitted by three downstream migration canaries, which
its release workflow runs against the exact candidate; see
[release-admission migration canaries](release-admission-canaries.md). A
downstream project using this action is testing its own gates, and needs
nothing from Netsuke's release process to do so.

## Reuse Netsuke's release workflow

This section is for maintainers, and for repositories that call Netsuke's
reusable release workflow from their own. Nothing here is needed to install or
run `netsuke`.

Linux package metadata comes from `[package]` in `Cargo.toml`: the first
`authors` entry supplies the maintainer, while `homepage`, `license`, and
`description` supply the corresponding package fields.

Repositories that call Netsuke's reusable release workflow can select the
`WixToolset.UI.wixext` version with the `wix-extension-version` input in the
caller job's `with:` block:

<!-- tested-example: guide-release-wix-extension-version -->

```yaml
with:
  wix-extension-version: '7'
```

The workflow supplies `7` when the value is omitted or empty. The resolved
version is used for Windows WiX packaging. The Python resolver rejects an
unexpectedly empty value and values containing carriage returns or line feeds.

### Choose whether a reusable release call publishes

A reusable call does not publish unless the caller asks it to. The `publish`
input defaults to `false`, so a caller that only stages a rehearsal keeps a
draft release untouched. Pass `publish: true` to authorize the release write:

<!-- tested-example: guide-release-publish-input -->

```yaml
with:
  publish: true
```

These rules decide whether a run may write:

- A caller that passes `dry-run: true` never publishes. This veto applies even
  when `publish: true` is also set.
- A reusable caller must pass `publish: true` to publish. This holds even when
  the caller inherits a `push` trigger, so a tag or branch push reaching the
  workflow does not by itself authorize a release write.
- A direct `v*.*.*` tag push of `.github/workflows/release.yml` keeps its
  existing publishing behaviour and needs no inputs.

Authorization governs the draft release and its assets: the release write, the
asset upload, and the finalization that un-drafts it all wait on the authorized
decision. A run that is not authorized still builds, packages, and stages its
artefacts. The authorization step reports every decision, authorized or denied,
in its step outputs, in the run's job summary, and in a `Release authorization`
notice annotation. The summary and the notice carry fixed fields only: the
invocation origin, the effective publication, dry-run, and artefact-upload
flags, and a bounded reason category. The human-readable reason stays in the
step outputs. A dry run suppresses the build diagnostic artefacts, because they
are a rehearsal aid rather than a release write. It still retains the
`package-crate` job's bounded operation telemetry, because the job that
consumes the packaged archive runs separately and diagnoses a failure from that
retained record rather than from the run log.

Before the `package-crate` job uploads its artefact, the action validates the
retained candidate offline. It requires the package identity, the single
recorded `.crate`, its SHA-256 digest, and the `Cargo.toml` at the archive's
`<package>-<version>` root to agree with the run. A pull-request dry run is
checked as a rehearsal and must record no release tag; a publishing run
supplies the tag, and the identity must record exactly that tag. This step
never contacts the registry.

Publishing is gated on packaging and on release admission. Every job that
writes -- the crates.io publisher, the release publisher, inventory
verification, and finalization -- runs only when `package-crate` succeeded and
the `release-admission-canaries` job admitted this run's candidate: enforcement
is `true`, the gate outcome is `success`, and the gate's candidate commit is
the run's own commit. Enforcement follows the run's mode, so a publishing run
enforces while a pull-request dry run only observes. A publishing run refuses
with `missing_evidence` and writes nothing until the release workflow produces a
`release-admission-evidence` manifest for the candidate. The workflow's
`release-admission-evidence` job writes that manifest after the downstream
canary jobs conclude, including when they were skipped, as on a draft pull
request's dry run. It records a canary whose provenance record is missing, or
carries no completion time, as that canary's failure. A produced manifest is
therefore not proof that every canary ran. Each canary result keeps the time
its run completed, so a rerun cannot present an old result as fresh. The same
manifest includes the history scan and candidate packaging results, with the
original completion times. A caller supplies no new input for it. The admission
job runs the gate from this repository's own workflow commit, so a calling
workflow cannot substitute a gate that reports a more favourable decision. It
also checks out the caller's candidate separately, because the gate fetches the
candidate commit from the caller's repository; a calling workflow's own commit
is therefore judged even when this repository does not contain it, and the two
checkouts are what let the same job do both. The gate admits only evidence that
names the repository, commit, tag, and workflow run under release, was issued
inside its freshness window, reports every required result as successful, and
hashes to the digest the producer job published. The identity fields are
compared with the run, which shows the manifest agrees with the candidate. The
digest is a content binding, not a statement of who uploaded the document: a
manifest whose bytes differ from the producer's output does not hash to the
published digest, so an enforcing run cannot admit it. If the manifest passes
the identity and result checks, which run first, the refusal is reported as
`untrusted_evidence`. Identical bytes from another job hash to the same digest,
so the digest does not identify the uploading job. Attribution of the uploader
rests on the producer's job output being nameable only by this workflow and on
the workflow enabling `NETSUKE_RELEASE_ADMISSION_PRODUCER_TRUSTED`. A
pull-request dry run still reports the manifest it reads in observation mode.

A pull-request run is judged against the pull request's own head commit rather
than the synthetic merge commit `GITHUB_SHA` names, so the dry run reaches the
manifest check instead of failing at the workflow-run identity check; an
enforcing run, including one reached from a pull request, still requires the
run's head to be `GITHUB_SHA`. A rehearsal's observed `success` is evidence
that the manifest verified, not approval to publish: every write job requires
an enforcing run whose candidate is the run's own `github.sha`.

When a publication is interrupted, rerun the crates.io publisher job. It
re-probes the registry before any mutation: an absent version is published from
the retained bytes, an identical version skips the upload and verifies the
downloaded archive against the packaged digest, and a conflicting or yanked
version, or an indeterminate response, stops without changing the registry.

The publishing job attaches only the assets this run declared. Before it
uploads anything it checks the retained producer records against the candidate
commit and the workflow run, and refuses the release when a record belongs to
an earlier commit or another run, when a configured target is missing or
claimed twice, when a package is found in a sibling target's downloaded tree
rather than its own, or when a staged file carries a release asset suffix but
is not one of the declared names. Build material that ships inside the packages
-- the binary, licences, completions, and manual pages -- carries no release
suffix and is simply left out of the upload. The job then hashes the declared
bytes and retains the declaration and the digest record as workflow artefacts,
so what was uploaded stays on record. The release stays a draft until two later
jobs have used them: the inventory verification job downloads every attached
asset and checks it against that record, and the finalization job then
un-drafts the release only when every declared asset already holds its trusted
digest, taking the prerelease flag from the validated candidate identity. The
finalization job reconciles the release against that record three times: from
the plan the planner wrote, from a snapshot taken immediately before it
un-drafts, and from the read-back taken afterwards. The pre-edit snapshot also
refuses an attachment the record never declared: the inventory verification job
ran earlier, so an asset added in between would otherwise be published with no
digest check at all. The read-back asks that question too, and so does a rerun
that finds the release already public, so a release that became public holding
an inventory the record does not describe -- a declared asset whose bytes
disagree, or an attachment the record never named -- is reported as a failure
rather than recorded as a success, by the run that published it and by every
pass after it.

That guard governs the transition the job performs. It cannot make an already
public release a draft again, so a rerun that begins with a public release
leaves it public whether or not the verification and finalization jobs run: the
guarantee is that this workflow never publishes an unverified draft, not that
every public release it encounters has been verified.

A publishing run then verifies what GitHub ended up holding. The
`verify-release-inventory` job runs only on a publishing run, and only when
`metadata`, `package-crate`, `release-admission-canaries`, `publish-crates-io`,
and `publish-release` all succeeded and the admission gate admitted the
candidate, and it never contacts the registry: it holds `contents: write` to
read a draft's listing, the verifier step receives no token at all, and its own
bytes are already on disk. It stops the run when the release carries an asset
the declaration does not name, when a declared asset is missing, when a
downloaded asset's digest differs from the recorded one, or when the record
does not cover exactly the declared set -- including a package swapped for
another build's, which travels without a sidecar of its own. It does not
publish, un-draft, or replace anything.

Only a release the workflow creates is a draft: when the tag already has one,
the job attaches to that release whether or not it is public. An attached asset
GitHub already reports with the recorded digest is skipped; an attached asset
with different bytes stops the run, and the uploader never replaces an existing
asset. An attached asset whose bytes cannot be established -- GitHub reports no
usable digest for it and the download that would settle the question fails --
stops the run too, but the upload plan records it apart from a conflict,
because "the release holds the wrong bytes" and "nobody could read the bytes"
call for different remedies. A plan that still owes an upload, or one that
reports a conflicting or unverifiable asset, is refused before the release is
read: the run makes no edit, and says only that, rather than claiming a state
it has not observed. A refusal made from the snapshot taken just before the
edit -- a declared asset that is missing, one whose bytes changed, an
attachment the record never declared, or an unreadable record -- stops the run
with the release still a draft. In either case, correct the cause and rerun the
verification and finalization jobs, which read the retained records and never
rebuild the release. Rerunning a job is therefore safe, and a rerun cannot swap
a release's bytes for a second build's.

A GitHub call that fails before the edit is different. The run has not edited
the release, but it cannot say what state the release is in: a retry can begin
after an earlier attempt already published it, and this attempt's first read is
exactly what failed. The run therefore reports the state as **unknown** rather
than claiming the release is still a draft. Inspect the release, or simply
rerun the finalization job.

A failed edit, or an unreadable read-back after one, is reported the same way,
for the same reason: GitHub may have applied the edit before the response was
lost. A rerun records an already-public release as finalized without editing it
a second time, but only when its prerelease flag already matches the validated
candidate and its inventory still matches the trusted record; a public release
whose flag or inventory disagrees is refused, because it cannot be made a draft
again. Either way the rerun is safe.

A publishing run that has finalized the release then exercises it the way a
consumer would. The `consumer-smoke` job runs after the verification and
finalization jobs and holds `contents: read` alone: it declares no environment,
neither it nor the action it calls reads a token, and it cannot publish,
upload, or exchange a registry credential. It downloads the crate from
`static.crates.io` and the cargo-binstall archive with its `sha256` sidecar
from the release's public download URL. The crate is checked against the digest
the package record retained, and the archive against the uploader's trusted
digest record beside its own sidecar -- so an archive swapped for a different
build is refused even when its sidecar was swapped with it. It downloads no
platform bundle, compiles nothing, and never runs `cargo install`. Before
extracting anything it judges the archive's whole member layout, refusing a
member whose name would escape the extraction directory, a link, a device, or a
second candidate binary; it then runs the one executable it verified under a
fixed environment and requires it to report the candidate version exactly. A
release whose version differs from the candidate is a failure, not a match. A
refusal names the boundary that made it -- `crate-download`,
`crate-verification`, `archive-download`, `archive-verification`, or
`executable-probe` -- so an unavailable, empty, corrupt, or mismatched download
is told apart without reading logs, and a rerun is safe because nothing in the
smoke writes to the release or the registry.

A caller that invokes `./.github/actions/upload-declared-assets` directly,
rather than through `release.yml`, must pass `commit` as the **full, lowercase
40-character hexadecimal** object name of the candidate -- the value
`git rev-parse HEAD` prints in the checkout that built the release. An
abbreviated SHA, an uppercase spelling, a tag such as `v0.1.0`, or a branch
name is refused before the upload: the action compares the value against every
producer record's `commit`, and none of those spellings equals the name the
recorder wrote. The metadata job in `release.yml` validates the same rule and
is the only place that derives the value, so a direct caller normally forwards
that job's `candidate_commit` output rather than computing its own.

`./.github/workflows/build-and-package.yml` takes the same `commit` input and
applies the same rule, and there it is **required**: a caller that does not
pass it is refused before the job starts. The producer checks out that commit,
refuses to build when the checkout's `HEAD` differs, and records it in the
producer record the upload action later binds against, so a workflow that calls
the reusable workflow directly must pass the same full, lowercase 40-character
commit the release publishes -- typically the value its own triggering event
resolves to, rather than a tag or a branch name.

## Explore complete examples

The repository contains complete manifests for several domains:

- [`examples/basic_c.yml`](../examples/basic_c.yml): rules and compilation.
- [`examples/website.yml`](../examples/website.yml): `foreach` and a combined
  landing page.
- [`examples/photo_edit.yml`](../examples/photo_edit.yml): generated image
  targets and an action.
- [`examples/visual_design.yml`](../examples/visual_design.yml): SVG
  rasterization.
- [`examples/writing.yml`](../examples/writing.yml): ordered document inputs.
- [`examples/hello-world/`](../examples/hello-world/): a minimal runnable
  project.

These manifests are compiled by the documentation-example test suite. External
programs such as C compilers, Pandoc, Darktable, and Inkscape are still
required to execute their recipes.

## Find more information

- [Quick-start guide](quickstart.md): a five-minute tutorial.
- [Sample configuration](sample-netsuke.toml): annotated configuration keys.
- [Design document](netsuke-design.md): architecture and rationale.
- [Roadmap](roadmap.md): current completion and planned work.
- [Translator guide](translators-guide.md): localization contributions.

## Diagnostic metrics reference

This appendix is for operators who collect or inspect Netsuke's in-process
metrics. Building and authoring manifests need none of it. To see the series,
pass `--verbose`: Netsuke emits one final `metrics snapshot` debug event on
stderr before it exits. Every label vocabulary below is closed, and no label
carries a manifest-controlled or process-controlled value.

### Bounded configuration metrics

Configuration loading is recorded as four bounded metric series, all emitted in
the drained `metrics snapshot`:

- `config_load_total` — a counter with the `phase` and `outcome` labels that
  counts each configuration-loading phase. `phase` is `diag_mode` for the early
  diagnostic-mode resolution or `merge` for the full configuration merge;
  `outcome` is `success` or `failure`.
- `config_load_duration_seconds` — a histogram with the `phase` label only,
  recording each phase's duration in seconds.
- `netsuke_cli_config_discovery_total` — a counter with a bounded `outcome`
  label of `success` or `error` for the discovery pass reused by startup.
- `netsuke_cli_config_discovery_duration_seconds` — a histogram recording the
  discovery pass duration without labels.

### Legacy recipe operation metrics

Legacy recipe execution emits two bounded metric series in the drained
`metrics snapshot`:

- `netsuke_runner_legacy_recipe_executions_total` counts completed build,
  generate, and Ninja-tool runner operations.
- `netsuke_runner_legacy_recipe_execution_duration_seconds` records the full
  duration of each such operation, including shell validation, graph lowering,
  Ninja generation, and, for `build` and `ninja_tool` only, Ninja invocation.

Both series use the same fixed labels. `operation` is `build`, `generate`, or
`ninja_tool`; `recipe_shell` is `posix`, `powershell`, or `bash`; `outcome` is
`success` or `error`; and `failure_category` is `none`, `manifest`, `graph`,
`ninja_generation`, `ninja_io`, or `other`. The `ninja_tool` value identifies a
Ninja-tool operation and does not imply that the tool executes a recipe. Metric
labels contain no manifest-controlled or process-controlled values.

### Manifest structure metrics

Manifest structural summaries emit one further bounded series in the drained
`metrics snapshot`:

- `netsuke_runner_manifest_structures_total` — an unlabelled counter that
  counts the manifest structural summaries the runner emits while loading a
  manifest for graph generation.

The summary records only fixed integer collection counts: variables, macros,
rules, actions, targets, and defaults. Manifest text, paths, recipe contents,
variable values, macro bodies, and descriptions are never recorded, because
rendered manifest values can carry secret material interpolated through `env()`.

### Manifest environment-lookup metrics

Loading a manifest counts every `env()` lookup in one bounded series:

- `netsuke_manifest_env_lookups_total` — a counter with a single `outcome`
  label that counts each `env()` lookup. `outcome` is `success` when the lookup
  produced a value, `blocked` when the
  [environment access policy](#control-manifest-environment-access) denied the
  name, `not_present` when the variable is absent and no default is available,
  and `not_unicode` when its value is not valid UTF-8.

The outcome tracks whether a value was produced, not whether the variable was
present. A missing variable resolved through a supplied default is therefore
counted as `success`: the manifest asked for a substitution and received one.
Only a missing variable with no fallback available counts as `not_present`, so
an absent variable does not by itself imply that outcome.

The four outcomes are the complete vocabulary; a substituted fallback is not a
fifth. That case is instead marked by a bounded `fallback_used` field on a
`tracing::debug!` event emitted only on the substitution path. The field is not
a metric outcome and carries no name or value of its own, but it lets an
operator see an exported variable stop propagating even though the lookup still
counts as a success.

The `blocked` outcome is what makes an effective policy measurable: it is the
rate at which the policy is refusing manifest access. Variable names and their
values never appear in the label, and neither do the contents of a fallback,
because environment variable names routinely identify credentials.

### Manifest schema-admission metrics

Every full load that reaches schema admission counts one decision against its
declared `netsuke_version` in a single bounded series. A full load is one that
evaluates the manifest for a Netsuke command or a direct library call such as
`netsuke::manifest::from_str`, so an operator with a metrics recorder will see
library admissions in the same series as command admissions. Three things are
therefore not counted. YAML that does not parse, and a manifest refused by the
source-size budget, both return before the gate. Discovery queries such as
`help targets` reach the gate but do not count: they are not admissions of a
user's manifest, so counting them would inflate both terms of a refusal rate.
The gate still validates those loads, so a query naming an unsupported schema
still fails — only the counting is withheld. A non-mapping root does reach the
gate and is counted as admitted:

- `netsuke_manifest_schema_admissions_total` — a counter with a single `outcome`
  label. `outcome` is `admitted` when the declaration names a supported schema
  in canonical form, `missing` when the manifest does not declare one,
  `not_string` when the declaration is not a string, `invalid` when it is not
  SemVer, `unsupported` when it names a major or minor this Netsuke does not
  implement, and `not_canonical` when it is a supported version written with a
  non-zero patch, pre-release, or build metadata.

The six outcomes are the complete vocabulary. The declared version text, the
manifest path, and the manifest body never appear in the label, so an operator
can count version faults without collecting the versions themselves. The
decision is recorded before it becomes a diagnostic, so each counted load
increments exactly one series even though the manifest stops loading on a
rejection. Read the counter as a count of full-load admission decisions — never
as a denominator for total load attempts.

### Bounded Ninja build metrics

Every actual Ninja build invocation records three bounded series in the drained
`metrics snapshot`:

- `netsuke_runner_ninja_build_executions_total` — a counter labelled with
  `outcome` (`success` or `error`), `error_category` (`none`, `io`, `launch`, or
  `exit_status`), and `console_scheduling` (`enabled` or `disabled`).
- `netsuke_runner_ninja_build_execution_duration_seconds` — a histogram with
  the same three labels, recording wall-clock duration in seconds.
- `netsuke_runner_ninja_build_console_edges_total` — a counter labelled with
  `outcome` only, adding the number of console-enabled user edges in the
  attempted graph.

`error_category` is `launch` when Ninja never started, `exit_status` when it
ran and reported a failed recipe, and `io` for any other input or output fault,
such as a pipe the runner could not read. It is `none` on success.

`console_scheduling` is `enabled` when the graph declares at least one
console-pool edge and `disabled` otherwise. The edge counter counts the
configured graph rather than the edges Ninja actually executed, so it measures
intent, not pool occupancy. The same fields appear on the `runner.ninja.build`
span, whose `outcome` and `error_category` are recorded when the invocation
returns.

### Bounded bundle-generation metrics

Each runner-owned dyndep bundle generation records three bounded series in the
drained `metrics snapshot`:

- `netsuke_ninja_dyndep_bundle_generations_total` — a counter labelled with
  `outcome` (`success` or `error`), `error_category`, and `console_scheduling`
  (`enabled` or `disabled`).
- `netsuke_ninja_dyndep_bundle_generation_duration_seconds` — a histogram with
  the same three labels, recording wall-clock duration in seconds.
- `netsuke_ninja_dyndep_bundle_console_edges_total` — a counter labelled with
  `outcome` only, adding the number of configured console-enabled edges in the
  graph the bundle describes.

`error_category` is a bounded vocabulary rather than a message: `none` on
success, and otherwise the generator failure class, such as `missing_action`,
`console_pool_conflict`, or `reserved_output_path`. The same fields appear on
the `runner.ninja.dyndep_bundle.generate` span, together with the aggregate
graph counts.

### Bounded output-forwarding metrics

When forwarding a child's output fails, Netsuke records
`netsuke_ninja_forward_failures_total` with two bounded labels: `stream`
(`stdout` or `stderr`) and `failure_kind` (`read`, `write`, `flush`, or
`drain`). It also emits a warning event carrying the same labels and the
underlying error. `read` means the child stream could not be read, `write` that
the destination rejected a chunk, `flush` that publishing the chunk failed, and
`drain` that the remaining output could not be discarded after an earlier
failure. A drain failure never replaces the kind that stopped forwarding.

Forwarding loss does not change the reported build result. The child's exit
status remains authoritative, so `netsuke build | head` closing the pipe early
is a successful build with a truncated stream, not a build failure.

The warning normally travels on stderr, beside the output it describes. When
stderr is the destination that failed — for example, when the caller closed it
with `netsuke build 2>&-` — the closed pipe cannot carry its own report, so
Netsuke writes a line beginning
`netsuke: warning: failed to forward child stderr` to stdout instead. Only a
rejected write or flush triggers that fallback: failing to read the child
stream says nothing about the destination. JSON mode does not reach that
fallback because it drains both child streams to a sink, so no write or flush
can be rejected and stdout stays one result document. Reading a child stream,
or draining it after a failure, can still fail there; that failure is counted
and warned about like any other, but it is never reported on stdout.

## Compatibility links for the imported `rstest-bdd` guides

Netsuke users can skip this section. It exists only so that links in two
imported contributor documents resolve.

Netsuke imports two documents from the upstream `leynos/rstest-bdd` repository
byte-for-byte, and keeps them unedited so their recorded digests still prove
which upstream revision each one holds:
[`rstest-bdd-users-guide.md`](rstest-bdd-users-guide.md) and
[`rstest-bdd-v0-6-0-migration-guide.md`](rstest-bdd-v0-6-0-migration-guide.md).

Those documents refer to each other and to upstream design records by relative
path. Because the imported text cannot be rewritten, the headings below exist
only to give the surviving upstream anchors a local target. They are
compatibility shims, not Netsuke documentation; the linked sections in the
imported guide are the content.

### Stateful GPUI scenarios with durable handles

The thread-local scenario-state playbook for `rstest-bdd` 0.6.x, including the
`StepContext::borrow_mut` constraint it works around, is in the imported
reference at
[Stateful GPUI scenarios with durable handles](rstest-bdd-users-guide.md#stateful-gpui-scenarios-with-durable-handles).

### Published gpui 0.2.2 stateful step variants

The `gpui` 0.2.2 step variants that replace the vendored call sites are in the
imported reference at
[Published gpui 0.2.2 stateful step variants](rstest-bdd-users-guide.md#published-gpui-022-stateful-step-variants).

The complete mapping — renamed filenames, and the upstream files Netsuke does
not carry — is in
[`rstest-bdd-link-compatibility.md`](rstest-bdd-link-compatibility.md).
