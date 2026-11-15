# Quick start: a Netsuke build

This guide walks through creating and running a first Netsuke build in about
five minutes. It assumes a POSIX shell (Linux, macOS, or Git Bash); on Windows,
Netsuke runs recipes with Windows PowerShell by default, so read
[Windows legacy recipe contract](users-guide.md#windows-legacy-recipe-contract)
before adapting the commands.

Each step builds on the previous one:

1. Create a project directory.
2. Write a first manifest.
3. Run the build and read its output.
4. Add variables and templates.
5. Generate targets from files with `glob` and `foreach`.
6. Inspect what Netsuke planned.

## Prerequisites

Two programs must be installed before beginning:

- **Netsuke.** Where
  [`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) is available,
  `cargo binstall netsuke-build` fetches a prebuilt binary. Platform
  installers, the registry install, and the source install are described in
  [Install Netsuke](users-guide.md#install-netsuke). A registry build needs the
  pinned nightly toolchain selected explicitly, so copy that command from the
  users' guide rather than running a bare `cargo install`.
- **Ninja**, on `PATH`. Install it with the system package manager, for
  example `sudo apt install ninja-build`, `brew install ninja`, or
  `choco install ninja`.

Check both before continuing:

<!-- tested-example: quickstart-check-prerequisites -->

```sh
netsuke --version
ninja --version
```

## Step 1: Create a project directory

Create an empty directory for the project and change into it:

<!-- tested-example: quickstart-create-project -->

```sh
mkdir hello-netsuke
cd hello-netsuke
```

## Step 2: Create the first manifest

Create a file named `Netsukefile` with the following content:

<!-- tested-example: quickstart-first-manifest -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

This manifest has three parts:

- `netsuke_version` states the manifest schema version. It is required, and
  it is not the version of the installed Netsuke program.
- `targets` lists what can be built. This target is named after the file it
  produces, `hello.txt`, and its `command` is the shell command that creates
  the file.
- `defaults` names what to build when no target is requested, so running
  `netsuke` on its own builds `hello.txt`.

## Step 3: Run Netsuke

Build the project:

<!-- tested-example: quickstart-first-build -->

```sh
netsuke
```

Netsuke reports the six stages it works through, then Ninja's progress, then a
success line. The stage lines are omitted here; the output ends like this:

<!-- tested-example: quickstart-first-build-output -->

```text
[1/1] Building hello.txt
✔ Success: Build complete.
```

Ninja's progress line shows a label derived from the target name rather than
the command text. Check the result:

<!-- tested-example: quickstart-first-build-result -->

```sh
cat hello.txt
```

The command prints `Hello from Netsuke!`. That completes the first build.

Run `netsuke` a second time. Ninja reports `ninja: no work to do.` because
`hello.txt` already exists and nothing it depends on has changed: Netsuke
builds are incremental.

## Step 4: Add variables and templates

Manifest strings are [Jinja](https://jinja.palletsprojects.com/) templates.
Values declared under `vars` can be substituted with `{{ ... }}`. Replace the
`Netsukefile` with:

<!-- tested-example: quickstart-variables-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  greeting: "Hello"
  name: "World"

targets:
  - name: greeting.txt
    command: "echo '{{ greeting }}, {{ name }}!' > {{ outs }}"

defaults:
  - greeting.txt
```

`{{ greeting }}` and `{{ name }}` come from `vars`. `{{ outs }}` is supplied by
Netsuke: it stands for the target's output path, quoted for the shell, so the
file name is written once rather than repeated in the command.

Build and check the result:

<!-- tested-example: quickstart-variables-build -->

```sh
netsuke
cat greeting.txt
```

The second command prints `Hello, World!`.

## Step 5: Use globbing and foreach

A manifest can generate one target per input file. Create two input files:

<!-- tested-example: quickstart-create-inputs -->

```sh
echo "Content A" > input_a.txt
echo "Content B" > input_b.txt
```

Replace the `Netsukefile` with:

<!-- tested-example: quickstart-foreach-manifest -->

```yaml
netsuke_version: "1.0.0"

targets:
  - foreach: glob('input_*.txt')
    name: "output_{{ item | basename | with_suffix('.out') }}"
    sources: "{{ item }}"
    command: "tr 'a-z' 'A-Z' < {{ ins }} > {{ outs }}"

defaults:
  - output_input_a.out
  - output_input_b.out
```

Reading the target from top to bottom:

- `foreach: glob('input_*.txt')` repeats the target once for each file that
  matches the pattern. Each repetition sees the matched path as `item`.
- `name` derives the output name from `item`: `input_a.txt` becomes
  `output_input_a.out`.
- `sources` declares the input file. Ninja rebuilds the output only when that
  input changes.
- `{{ ins }}` and `{{ outs }}` stand for the declared `sources` and the
  output, quoted for the shell.

Build, then check the outputs:

<!-- tested-example: quickstart-foreach-build -->

```sh
netsuke
cat output_input_a.out
cat output_input_b.out
```

The two `cat` commands print `CONTENT A` and `CONTENT B`. Edit `input_a.txt`
and run `netsuke` again: only `output_input_a.out` is rebuilt.

## Step 6: Inspect the plan

Netsuke decides everything before Ninja runs, so the plan can be inspected
without building anything:

<!-- tested-example: quickstart-inspect-commands -->

```sh
netsuke graph
netsuke generate
```

`netsuke graph` prints the dependency graph in Graphviz DOT form, and
`netsuke generate` prints the Ninja build file that Netsuke would run.

## Troubleshooting

### "Manifest 'Netsukefile' not found in the current directory."

Check that the current directory is the project directory and that the file is
named `Netsukefile`, with no extension. To use a manifest with another name or
location, pass `--file` before the command:

<!-- tested-example: quickstart-select-manifest -->

```sh
netsuke --file path/to/manifest.yml build
```

### "Could not start the Ninja program"

Netsuke reports a Ninja it cannot start as
`netsuke::runner::ninja_spawn_failed`, naming the program it attempted:

<!-- tested-example: quickstart-ninja-spawn-failure-output -->

```text
Could not start the Ninja program `ninja`.
```

Confirm that `ninja --version` works in the same shell, and install Ninja with
the system package manager if it does not:

- **Ubuntu or Debian:** `sudo apt install ninja-build`
- **macOS (Homebrew):** `brew install ninja`
- **Windows (Chocolatey):** `choco install ninja`

A Ninja that is on `PATH` but cannot be executed, such as a copy that lost its
executable bit, fails the same way. Check the file's permissions and restore
them, or select an executable Ninja program:

<!-- tested-example: quickstart-ninja-restore-executable -->

```sh
chmod +x /path/to/ninja
```

If Ninja is installed somewhere off `PATH`, or the executable is named
differently, set `NETSUKE_NINJA` to its full path:

<!-- tested-example: quickstart-ninja-override -->

```sh
NETSUKE_NINJA=/opt/ninja/bin/ninja netsuke build
```

PowerShell sets the variable for the current session instead:

<!-- tested-example: quickstart-ninja-override-powershell -->

```powershell
$env:NETSUKE_NINJA = 'C:\tools\ninja\ninja.exe'
netsuke build
```

### "Ninja reported a build failure"

When Ninja runs but a recipe fails, the summary reports Ninja's exit status:

<!-- tested-example: quickstart-ninja-build-failure-output -->

```text
Ninja reported a build failure (exit status 1).
```

In human mode Ninja's own output, including the failing command, appears above
the summary: read those lines to find the recipe that failed. JSON mode drains
that output so stderr stays one machine-readable document, keeping only the
command-list attribution Netsuke recovers from the output tail. For a tool
subcommand the summary names the tool instead:

<!-- tested-example: quickstart-ninja-tool-failure-output -->

```text
Ninja tool `clean` reported a failure (exit status 1).
```

The temporary build file Netsuke generated is not named in either case.

### "Failed to load manifest" or "Failed to build graph"

Each of these lines names the stage that failed, and the default output prints
the cause with it:

- A YAML mistake is drawn as a snippet of the manifest that quotes the
  offending line and marks its line and column. The snippet names the manifest,
  so it replaces the "Failed to load manifest at …" line.
- A schema or template failure keeps the "Failed to load manifest at …" line
  and prints the cause beneath it, naming the field or the template position.
- A graph failure prints `Failed to build graph from the manifest.` followed by
  the cause, such as
  `Rule 'missing' referenced by target 'hello.o' was not found.`

Correct the manifest at the place the cause names, then run the command again.
For the same diagnostic in machine-readable form, place `--json` before the
command name:

<!-- tested-example: quickstart-json-diagnostic -->

```sh
netsuke --json build
```

The `causes` array in the printed document lists the same messages. See
[Interpret failures](users-guide.md#interpret-failures) for how to read either
form.

## Next steps

- [Author a manifest](users-guide.md#author-a-manifest) in the users' guide
  explains rules, actions, dependencies, and every target field.
- [Use Jinja safely](users-guide.md#use-jinja-safely) covers `foreach`, `when`,
  macros, and optional tools.
- The [template standard-library guide](stdlib-yaml-and-jinja-guide.md) lists
  every filter and function available in a manifest.
- [Review the safety boundary](users-guide.md#review-the-safety-boundary)
  explains what Netsuke quotes and what remains the manifest author's
  responsibility. Read it before interpolating values into commands.
- The [`examples/`](../examples/) directory holds complete manifests:
  `basic_c.yml` compiles C with rules and variables, `website.yml` generates a
  static site from Markdown, and `photo_edit.yml` processes photographs found
  with `glob`.
- Run `netsuke --help` to list every command and option.
