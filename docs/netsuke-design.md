# Netsuke: A Mid-Level Design for a Modern Build System in Rust

## Section 1: Core Architecture and Data Flow

This document presents a mid-level engineering design for Netsuke, a modern
build automation tool implemented in Rust. Netsuke is designed to provide the
power and dependency resolution capabilities of traditional `make` while
offering a significantly more intuitive, readable, and secure user experience.
This is achieved by leveraging a user-friendly YAML-based manifest, a powerful
Jinja templating engine for dynamic configuration, and the high-performance
Ninja build system as its execution backend.

### 1.1 Introduction: Netsuke as a Build System Compiler

At its core, Netsuke should not be conceptualized as a direct, imperative
replacement for `make`. Instead, it is architected as a high-level **build
system compiler**. This architectural paradigm is central to its design. Ninja,
the chosen execution backend, describes itself as a low-level "assembler" for
build systems.[^1] It is intentionally constrained, lacking features like
string manipulation or conditional logic, to ensure its primary goal: running
builds as fast as possible.[^2]

This design choice by Ninja's authors necessitates the existence of a higher-

level generator tool. Netsuke fulfils this role. It provides a rich,
user-friendly language (YAML with Jinja) for describing the *what* and *why* of
a build--the project's structure, its logical rules, and its configurable
parameters. Netsuke's primary responsibility is to compile this high-level
description into a low-level, highly optimized execution plan that Ninja can
understand and execute. This separation of concerns--Netsuke managing build
logic and Ninja managing execution--is the foundational principle of the entire
architecture.

### 1.2 The Six Stages of a Netsuke Build

The process of transforming a user's `Netsukefile` manifest into a completed
build artefact now follows a six-stage pipeline. This data flow validates the
manifest as YAML first, then resolves all dynamic logic into a static plan
before execution, a critical requirement for compatibility with Ninja.

- Stage 1: Manifest Ingestion

   The process begins by locating and reading the user's project manifest file
   (e.g., Netsukefile) from the filesystem into memory as a raw string.

- Stage 2: Initial YAML Parsing

   The raw string is parsed with `serde_saphyr` into an untyped
   `serde_json::Value`. This step ensures the manifest is valid YAML before any
   templating takes place.

- Stage 3: Template Expansion

   Netsuke walks the parsed `Value`, evaluating Jinja macros, variables, and the
   `foreach` and `when` keys in top-level `targets` and `actions`. Each
   mapping containing these keys is expanded with an iteration context providing
   `item` and optional `index`. Variable lookups respect the precedence
   `globals` < `entry.vars` < per-iteration locals, and this context is
   preserved for later rendering. At this stage Jinja must not modify the YAML
   structure directly; control constructs live only within these explicit keys.
   Structural Jinja blocks (`{% ... %}`) are not permitted to reshape mappings
   or sequences.

- Stage 4: Deserialization & Final Rendering

   The expanded `Value` is deserialized into strongly typed Rust structs. Jinja
   expressions are then rendered, but only within string fields. Structural
   templating using `{% %}` blocks is forbidden; all control flow must appear
   in YAML values.

  #### Manifest rendering modes and discovery

   Netsuke has two rendering policies. Full rendering evaluates every manifest
   field for `build`, `generate`, and normal manifest rendering, retaining the
   full standard library and existing build semantics. Above the policy, the
   loader selects one of four capability modes through `StdlibRegistration`:
   the ambient full stdlib, a caller-configured full stdlib, the manifest-query
   surface, and the deny-by-default test surface that registers pure helpers,
   typed refusals, and test-supplied template overlays. Manifest-query
   rendering is used by `netsuke help targets`: it evaluates discovery metadata
   and the structural rule selectors required for graph validation, but leaves
   `command` and `script` recipe bodies unchanged. Build-only helpers in those
   skipped recipe bodies are therefore not evaluated during discovery.

   During manifest-query rendering, a query-disabled helper error while
   evaluating a `when` expression produces a conditional entry. An explicit
   false `when` expression excludes the entry, while any other template error
   still fails discovery. The expansion state propagates through
   `Target::conditional` into the help catalogue, where localized text output
   shows the conditional marker and JSON output includes the boolean
   `conditional` JSON field. The catalogue retains conditional unresolved
   alternatives, but graph validation excludes them, so those alternatives are
   not treated as simultaneously active. Full rendering and normal build
   selection remain unchanged. The opt-in versioned graph projection and its
   inherited validation limits are defined in
   [ADR-0044](adrs/adr-0044-hermetic-help-targets-graph-json.md).

- Stage 5: IR Generation & Validation

   The AST is traversed to construct a canonical, fully resolved Intermediate
   Representation (IR) of the build. This IR represents the build as a static
   dependency graph with all file paths, commands, and dependencies explicitly
   defined. During this transformation, Netsuke performs critical validation
   checks. It verifies the existence of referenced rules, ensures each rule has
   exactly one executable recipe, and requires each action or target to define
   exactly one recipe unless a non-empty `deps` list makes it a dependency-only
   aggregate. Circular dependencies and missing inputs are also detected at
   this stage.

   FUTURE:

   The resolved-IR guarantee and the one-executable-recipe check above describe
   the intended lowering contract rather than the current implementation.
   Lowering can still place an unresolved `Recipe::Rule` in
   `ir::Action.recipe`, and only the Ninja backend rejects it.
   [ADR-0035](adrs/adr-0035-own-semantic-compiler-and-execution-boundaries.md)
   owns this resolution boundary: its requirement that successful compilation
   exclude unresolved executable states is the gap that backend-only
   enforcement leaves open.
   [ADR-0089](adrs/adr-0089-select-one-rule-and-reject-delegation-during-lowering.md)
   settles the policy that closes it: a selected delegating rule becomes a
   typed lowering error, `IrGenError::RuleDelegationUnsupported`, implemented
   by roadmap task 26.2.2. The
   [26.1.1 inventory](hexagonal-hardening-inventory.md) records the pinned H1
   evidence and the lowering and backend sites that later changes must trace.

- Stage 6: Ninja Synthesis & Execution

   The final, validated IR is traversed by a code generator. This generator
   synthesizes the content of a `build.ninja` file, translating the IR's nodes
   and edges into corresponding Ninja rule and build statements. Once the file
   is written, Netsuke invokes the `ninja` executable as a subprocess, passing
   control to it for the final dependency checking and command-execution phase.

   Netsuke's pipeline is **deterministic** as a process-level statement: given
   the same rendered graph, environment, platform, recipe-shell selection, and
   Netsuke version, the generated `build.ninja` and its dyndep sidecars are
   byte-for-byte identical. The first parameter is the rendered graph rather
   than the manifest text, because rendering precedes emission and may observe
   host state: the clock-dependent `now()` helper renders different command
   text on two runs of one manifest, which is a different graph and therefore a
   different output by design. Byte stability is not promised across Netsuke
   versions, across platforms, or across recipe-shell selections; the platform
   and shell qualifications are load-bearing, because PowerShell and POSIX are
   different renderers. This property is essential for reproducible builds and
   makes the output suitable for caching or source control.
   [ADR-030](adrs/adr-0030-ninja-emission-determinism-contract.md) states the
   guarantee, its preconditions, and its exclusions.

```mermaid
flowchart TD
    A[Stage 1:\nManifest Ingestion] --> B[Stage 2:\nInitial YAML Parsing]
    B --> C[Stage 3:\nTemplate Expansion]
    C --> D[Stage 4:\nDeserialization & Final Rendering]
    D --> E[Stage 5:\nIR Generation & Validation]
    E --> F[Stage 6:\nNinja Synthesis & Execution]
```

### 1.3 The Static Graph Mandate

The architecture's multi-stage pipeline is a direct consequence of a
fundamental design constraint imposed by the choice of Ninja as the backend.
Ninja's remarkable speed in incremental builds stems from its simplicity; it
operates on a pre-computed, static dependency graph and avoids costly runtime
operations like filesystem queries (e.g., glob expansion) or string
manipulation.[^2]

At the same time, a "friendlier" build system must offer dynamic capabilities.
Users will expect to define builds that can adapt to their environment, such as
using different compiler flags on Linux versus Windows, or automatically
discovering source files in a directory. These features are provided in Netsuke
by the Jinja templating engine.

This creates a necessary architectural division. All the dynamic logic,
templating, and configuration must be fully evaluated by Netsuke *before* Ninja
is ever invoked. The point of this transition is the Intermediate
Representation (IR) generated in Stage 5. The IR serves as a static snapshot of
the build plan after all Jinja logic has been resolved. It is the "object code"
that the Netsuke "compiler" produces, which can then be handed off to the Ninja
"assembler" for execution. This mandate for a pre-computed static graph
dictates the entire six-stage pipeline and establishes a clean boundary between
the user-facing logic layer and the machine-facing execution layer.

## Section 2: The Netsuke Manifest: A User-Centric YAML Schema

The primary interface for the user is the Netsuke manifest file, `Netsukefile`.
The design of its YAML schema is paramount to achieving the goal of being
"friendlier" than `make`. The schema is guided by a set of core principles
aimed at maximizing readability, reducing cognitive overhead, and promoting
best practices.

### 2.1 Schema Design Principles

- **Readability:** The schema prioritizes human-readability. It uses clear,
  descriptive keys and a structured format to make build configurations self-
  documenting. This stands in contrast to the often-cryptic special variables
  and implicit rules of Makefiles.

- **Declarative Style:** Users should declare the desired state of their
  project--the targets they want to build and the rules to build them--rather
  than writing imperative scripts. Netsuke is responsible for determining the
  necessary steps to achieve that state.

- **Reusability:** The schema is designed to encourage the creation of reusable
  components. Variables and rules are defined once and can be referenced
  throughout the manifest, reducing duplication and improving maintainability.

- **Discoverability:** The structure is intended to be intuitive. A developer
  familiar with YAML should be able to understand the intent of a simple
  `Netsukefile` file with minimal reference to documentation.

### 2.2 Top-Level Schema Structure

A `Netsukefile` file is a YAML mapping containing a set of well-defined top-
level keys.

- `netsuke_version`: A mandatory string that specifies the version of the
  Netsuke schema the manifest conforms to (e.g., `"1.0.0"`). This allows for
  future evolution of the schema while maintaining backward compatibility. This
  version string should be parsed and validated using the `semver` crate.[^4]
  See
  [Schema versions and feature admission](#schema-versions-and-feature-admission)
  for the registry and allocation rules.

- `vars`: A mapping of global key-value pairs. Keys must be strings. Values may
  be strings, numbers, booleans, or sequences. These variables seed the Jinja
  templating context and drive control flow within the manifest. Non-string
  YAML keys (for example integers such as `1: value`) trigger a parse-time
  diagnostic (`E0001: "vars key must be a string"`) because Netsuke loads the
  values into a JSON object before Jinja evaluation.

- `macros`: An optional list of Jinja macro definitions. Each item provides a
  `signature` string using standard Jinja syntax and a `body` declared with the
  YAML `|` block style. Netsuke registers these macros in the template
  environment before rendering other sections.

- `rules`: A list of rule definitions. Each rule is a reusable template for a
  command, analogous to a Ninja `rule` block.[^2]

- `targets`: The primary list of build targets. Each target defines an output,
  the sources it depends on, and the rule used to produce it. This corresponds
  to a Ninja `build` statement.[^3]

- `actions`: A secondary list of build targets. Any target placed here is
  treated as `{ phony: true, always: false }` by default. The loader applies
  the same manifest-time `foreach` and `when` expansion pass used for top-level
  `targets`, so preparation and test actions can be selected declaratively
  before Netsuke synthesizes the static build graph.

- `defaults`: An optional list of target names to be built when Netsuke is
  invoked without any specific targets on the command line. This maps directly
  to Ninja's `default` target statement.[^3]

#### Schema versions and feature admission

The manifest schema version is separate from the Netsuke release version. Its
canonical spelling is `MAJOR.MINOR.0`. The registry reserves syntax names
before implementation and records which feature owns them. A `reserved` row
does not make syntax admissible; an `admitted` row is available to the current
reader but has not shipped in a tag; a `released` row has shipped. The first
tag column identifies the first tag containing the registered schema feature.
An em dash means that no tag has shipped it.

<!-- schema-registry:start -->
| Feature identifier    | Owning RFC and roadmap task           | Reserved keys                                                                  | Reserved fields                                                                                                                                       | Reserved discriminators and closed vocabularies                                                                                              | Status   | Schema minor | First tag                 |
| --------------------- | ------------------------------------- | ------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- | -------- | ------------ | ------------------------- |
| `core`                | Existing schema; ADR-0045             | `netsuke_version`, `vars`, `macros`, `rules`, `targets`, `actions`, `defaults` | `command_isolation`                                                                                                                                   | `command_isolation`: `shared`, `isolated`                                                                                                    | released | 1.0          | `vTEST`[^schema-core-tag] |
| `structured-commands` | RFCs 0001, 0009, 0010; 12.1.1, 12.1.2 | `command` (structured mapping and sequence forms)                              | Structured command fields, including `invoke`, `env`, `cwd`, `stdin`, `stdout`, `stderr`, `tee`, `pipe`, `capture_stdout`, and `temp_dir`             | Command discriminators: `invoke`, `rule`, `script`                                                                                           | reserved | 1.1          | —                         |
| `named-shells`        | RFC 0011; 12.1.1, 12.2.4              | `command`                                                                      | `shell`                                                                                                                                               | Built-in shell names `sh`, `bash`, `pwsh`, `powershell`; configured names come from trusted configuration                                    | reserved | 1.1          | —                         |
| `includes`            | RFC 0002; 16.1.1                      | `includes`                                                                     | To be fixed by 16.1.1                                                                                                                                 | —                                                                                                                                            | reserved | —            | —                         |
| `bundles`             | RFCs 0003, 0004; 17.1.1               | `bundles`                                                                      | To be fixed by 17.1.1                                                                                                                                 | —                                                                                                                                            | reserved | —            | —                         |
| `host-facts`          | RFC 0029; 30.1.1                      | `host_facts`                                                                   | To be fixed by 30.1.1                                                                                                                                 | —                                                                                                                                            | reserved | —            | —                         |
| `inputs`              | RFC 0022; 21.1.2                      | `inputs`                                                                       | `type`, `default`, `description`, `expose`, `minimum`, `maximum`, `choices`                                                                           | `type`: `string`, `bool`, `integer`, `path`, `sequence<string>`, `sequence<path>`, `mapping<string, string>`; `expose`: `non-secret`         | reserved | —            | —                         |
| `contention`          | RFC 0024; 22.1.1                      | `contention_classes`                                                           | `capacity`, action/target `contention` (rule annotations are unsupported)                                                                             | `capacity`: integer from 1 through 1024                                                                                                      | reserved | —            | —                         |
| `states`              | RFC 0021; 23.1.1                      | `states`                                                                       | `kind`, `path`, `identity.files`, `prepare`, `probe.external`, `probe.protocol`, `probe.timeout_seconds`, `probe.max_output_bytes`, `accept_degraded` | `require_state`, `ensure_state`, `prepare_state`; `kind`: `directory`, `file`, `python-venv`, `custom`; `probe.protocol`: `nagios`           | reserved | —            | —                         |
| `artefacts`           | RFC 0023; 24.1.1                      | `artefacts`                                                                    | `path`, `kind`, `role`, `create_parent`, producer `produces`                                                                                          | `clean_owned`; `kind`: `file`, `directory`; `role`: `generated`, `report`, `cache`, `environment`                                            | reserved | —            | —                         |
| `maturity`            | RFC 0025; 25.1.1                      | `maturity`                                                                     | `rules`, `id`, `severity`, `select`, optional `subjects`                                                                                              | Rule IDs: `structured-commands`, `typed-inputs`, `owned-cleanup`, `verified-states`, `contention-declared`; severity: `off`, `warn`, `error` | reserved | —            | —                         |
<!-- schema-registry:end -->

*Table 2: Schema features and their allocation status.*

The `1.1` reservation is the consolidated structured-command surface in
[ADR-0043](adrs/adr-0043-consolidated-structured-command-execution-contract.md);
`structured-commands` and `named-shells` share it. Later minors are allocated
by the change that admits a feature on `main`. The first such admission after
the latest published tag raises the maximum minor by one; later admissions
before the next tag reuse it. A tag freezes its feature set, and the maximum
must not skip a reserved minor. See
[ADR-0075](adrs/adr-0075-manifest-schema-versions-and-admission.md) for the
full lifecycle and the rejection rules.

Sharing `1.1` is a release gate, not just a registry note. A tag freezes every
minor it contains, so publishing `1.1` while only `structured-commands` is
admitted would freeze `named-shells` out of the reservation it shares, and its
admission would then need `1.2`. Both features must therefore be admitted
before the first tag that carries minor `1.1`; a release that would tag `1.1`
with `named-shells` still unadmitted must wait for it. Roadmap item 14.3.3 owns
the final confirmation of that ordering.

RFC 0029's `host_facts.schema` is an additional nested schema version, not a
replacement for the manifest version. RFCs 0002 and 0003 own the exact version
relationship between a document and its included or bundled documents.

[^schema-core-tag]: `vTEST` is the first tagged tree containing the schema 1.0
    core; it is an unversioned test tag. `v0.1.0-beta1` is the first versioned
    release tag containing that schema. The optional `command_isolation` field
    was added later by ADR-0045, before the admission gate existed, so it
    remains part of the 1.0 core row; no release tag contains it yet.

The E-R diagram below summarizes the structure of a `Netsukefile` and the
relationships between its components.

For screen readers: `NETSUKE_MANIFEST` contains reusable `RULE` definitions and
`TARGET` entries, including actions. A `TARGET` has optional `description`
metadata for target and action discovery through `netsuke help targets`; this
is distinct from `RULE.description`, which supplies Ninja progress text.

```mermaid
erDiagram
    NETSUKE_MANIFEST {
        string netsuke_version
        map vars
        list rules
        list actions
        list targets
        list defaults
    }
    RULE {
        string name
        Recipe recipe
        string description
        StringOrList deps
    }
    TARGET {
        StringOrList name
        Recipe recipe
        StringOrList sources
        StringOrList deps
        string dependency_order
        StringOrList order_only_deps
        map vars
        string description
        bool phony
        bool always
        bool console
    }
    RECIPE {
        StringOrList command
        string script
        StringOrList rule
    }
    STRING_OR_LIST {
        enum value
    }
    NETSUKE_MANIFEST ||--o{ RULE : contains
    NETSUKE_MANIFEST ||--o{ TARGET : has_actions
    NETSUKE_MANIFEST ||--o{ TARGET : has_targets
    RULE }o--|| RECIPE : uses
    TARGET }o--|| RECIPE : uses
    TARGET }o--|| STRING_OR_LIST : uses
    RECIPE }o--|| STRING_OR_LIST : uses
```

Figure 1: Entity-relationship view of the `Netsukefile` manifest.

### 2.3 Defining `rules`

Each entry in the `rules` list is a mapping that defines a reusable action.

- `name`: A unique string identifier for the rule.

- `command`: A command string, or a non-empty ordered list of command strings,
  to be executed. `StringOrList` is also used for direct target and action
  commands, so the rule and target forms have the same scalar/list semantics.
  Each entry may include the placeholders `{{ ins }}` and `{{ outs }}`. Jinja
  renders a scalar or each list entry separately with the same recipe context;
  the placeholders are delayed until IR lowering, then replaced in every entry
  with space-separated paths quoted for the selected recipe shell before
  hashing the action. POSIX and explicit Bash routes use the
  [`shell-quote`](https://docs.rs/shell-quote/latest/shell_quote/) crate (Sh
  mode); the default Windows PowerShell route uses single-quoted literals,
  doubles embedded apostrophes, and accepts markers only at unquoted sites.
  PowerShell commands and scripts reject markers in quoted strings,
  here-strings, `$()`, or immediately after a backtick; scripts do not treat
  comments as inert regions. Delayed `{{ ins }}` and `{{ outs }}` markers
  resolve at this boundary for every recipe. `$in`, `$out`, `$ins`, and `$outs`
  remain literal shell variables in every recipe. Script markers are encoded
  for their unquoted, single-quoted, or double-quoted POSIX or Bash context.
  Markers inside command substitutions or backticks are rejected. A heredoc
  body begins only at the unquoted newline that ends the command line declaring
  it, so a newline inside a quoted argument leaves the body pending; a
  declaration whose command-line newline would lie in a shell region other than
  the declaring one, such as a command substitution, backtick body, arithmetic
  expansion, open parameter expansion, or already-closed region, is rejected
  instead, while a heredoc declared and completed inside a single `$()` region
  remains supported. An escape-bearing ANSI-C string is rejected wherever
  command text is scanned in a POSIX or Bash recipe, because Bash and the POSIX
  quote rules disagree about where it ends and every later decision would use
  the wrong quote state; heredoc bodies and comments are copied without that
  check. An escape-free ANSI-C string is tracked as its own quote region, and a
  marker inside one is rejected for both the `Posix` and `Bash` recipe shells,
  because the ordinary single-quoted encoding cannot preserve a path where a
  backslash controls the next character. Marker-free ANSI-C text is preserved,
  and a marker after the closing quote takes the encoding of its surrounding
  site. PowerShell is unchanged: it has no ANSI-C quoting, so `$'` there is
  ordinary text. Comment and heredoc recognition ends a POSIX word only at a
  space, tab, newline, or one of `;`, `&`, `|`, `(`, `)`, `<`, and `>`;
  non-ASCII whitespace before `#` is word data and does not start a comment. A
  `)` that closes a command or arithmetic expansion also stays in the
  surrounding word, so `#` immediately after it does not start a comment. A `)`
  that terminates a `case` pattern is an operator instead, and the two are
  lexically identical without the `case` grammar. The scanner therefore tracks
  `case ... esac` at the command positions the shell keeps open: the start of
  the substitution, after an operator or newline, inside a brace group or
  function body, behind a `time` option, and behind a `coproc` name. It also
  reads each construct's phase, so an `esac` after a `|` is another alternative
  pattern rather than the terminator, and requires a bare spelling, so a quoted
  or escaped `esac` stays pattern text. The same spelling rule covers the
  `time` and `coproc` prefixes and the command-list continuation words, since
  the shell reads a quoted or escaped keyword as ordinary data. The header's
  first word is the subject even when it spells `in` or is wholly quoted, and a
  quote does not end the token. A process substitution is the subject when it
  appears in the header, and its `(` always raises the grouping depth. An
  optional `(` immediately before a pattern list belongs to the pattern syntax
  and starts the list, so an `esac` written inside it is pattern text rather
  than the terminator, and a `;;` split by a line continuation still ends the
  arm. A pattern terminator then no longer closes the substitution, and a
  substitution whose source contains `case` is rejected when a `)` is
  immediately followed by `#`. A `case` written where the scanner's word model
  cannot place it, such as behind a quoted `coproc` name, fails closed when a
  whole-word `in` precedes the closer and a path marker follows, so a pattern
  terminator is never mistaken for the closer while a marker depends on the
  answer. PowerShell permits markers only at unquoted sites and rejects other
  shell-sensitive contexts. Longer identifiers such as `$input` and `$output`,
  and non-placeholder text inside backticks, remain unchanged. A scalar command
  is emitted unchanged, but still undergoes marker lowering and backend
  conversion such as escaping and validation. On Unix and the explicit Windows
  Bash compatibility route, a list is lowered to brace groups that evaluate
  each entry through a shell-quoted `eval` payload and are joined by `&&`. The
  literal `command_isolation` field selects `shared` or `isolated` and defaults
  to `shared`. Only `isolated` is serialized; omitting `shared` preserves
  legacy action hashes, while `isolated` contributes to action identity. The
  mode is preserved during rendering, rule resolution, and interpolation, and
  is not templated. Shared groups run in the current shell, so working
  directory, environment, and shell variables carry forward. Isolated groups
  run in subshells from the action baseline. The `eval` boundary keeps an
  entry's inline comments or trailing control operators from consuming the
  generated group terminator. Entries remain ordered and fail fast. On POSIX
  and Bash, a successful `exit` or direct `exec` ends only an isolated entry;
  in shared mode it ends the remaining chain. A successful PowerShell `exit`
  ends its process, while `exec` has no POSIX meaning on that route. A failed
  POSIX/Bash entry emits a bounded action/entry marker for the runner to
  include in the failure diagnostic. The resulting POSIX command must be
  parsable by [shlex](https://docs.rs/shlex/latest/shlex/) (POSIX mode). On
  Windows with the default PowerShell route, shared lists use one encoded
  script, while isolated lists launch one new encoded `powershell.exe` process
  per entry. Both modes check `$LASTEXITCODE` and stop on a non-zero status. An
  entry remains opaque recipe text, so multiple native commands separated by
  semicolons inside one entry are not checked individually. An empty command
  list is rejected during manifest deserialization. Plain command strings
  remain shell text; authors should use structured recipes or explicit quoting
  helpers for arbitrary variables.

- `script`: A multi-line script declared with the YAML `|` block style. The
  entire block is passed to the selected recipe interpreter. On Unix, the POSIX
  route uses `/bin/sh -e -c`. On Windows, the default PowerShell route passes
  the script through the same encoded, non-interactive `powershell.exe`
  transport as scalar commands; the explicit Bash compatibility route uses
  `bash.exe -e -c`. Exactly one of `command`, `script`, or `rule` must be
  provided. Actions and targets may omit a recipe when their `deps` list is
  non-empty; these entries are dependency-only aggregates and must not use a
  no-op command such as `command: ":"`.

  Internally, these options deserialize into a shared recipe representation.
  Presence of exactly one of `command`, `script`, or `rule` determines an
  executable variant; omission selects an internal dependency-only marker for
  actions and targets, subject to the non-empty `deps` validation described
  below. The marker is not part of the public recipe enum, preserving its
  existing exhaustive-match contract.

- `description`: An optional, user-friendly string that is printed to the
  console when the rule is executed. This maps to Ninja's `description` field
  and improves the user's visibility into the build process.[^2]

- `env`: A planned mapping of environment variables to apply when the rule runs.
  See [§2.6](#26-planned-recipe-ergonomics-and-execution-feedback). Until this
  field is implemented, recipes must perform their own environment setup.

#### Planned compiler dependency import

Rule-level compiler dependency import is not part of the current manifest
surface. When implemented, it will use `deps_from` rather than overloading
`deps`, because `deps` already names target and action prerequisites.

The planned shape is:

```yaml
rules:
  - name: compile
    command: >-
      {{ cc }} {{ cflags }} -MMD -MF {{ depfile }}
      -c {{ ins }} -o {{ outs }}
    deps_from:
      format: gcc
      depfile: "{{ outs }}.d"
```

- `deps_from.format`: The dependency-file format emitted by the tool. Initial
  support is expected to cover Ninja's `gcc` and `msvc` formats.[^3]
- `deps_from.depfile`: The dependency file path template written by the recipe
  and passed to Ninja's `depfile` rule attribute. The template may refer to the
  same output placeholders as the rule recipe.

Netsuke must not document or accept rule-level `deps` as an alias for this
feature.

### 2.4 Defining `targets`

Each entry in `targets` defines a build edge; placing a target in the optional
`actions` list instead marks it as `phony: true` with `always` left `false`.

- `name`: The primary output file or files for this build step. This can be a
  single string or a list of strings.

- `rule`: The name of the rule (from the `rules` section) to use for building
  this target, written either as a scalar or as a one-element list.

```yaml
rule:
  - build
```

A list naming more than one rule is not a chain of recipes. Lowering rejects it
with `IrGenError::MultipleRules` before any lookup, reporting at most the eight
lexically smallest supplied names in ascending order and the number omitted.
Selecting that sample is one pass over the selector, so the rejection costs at
most eight comparisons per supplied name instead of a full sort.

The bound is on the number of names, not on their length: a retained name is
reported in full, so eight long names still produce a long line, and the
omitted count gains a digit for each order of magnitude in the selector's size.
At most eight names are copied from the selector; the number of bytes copied
depends on their lengths.

- `command`: A command string or non-empty ordered list of command strings to
  run directly for this target. Direct target lists follow the same per-entry
  Jinja rendering, delayed `{{ ins }}`/`{{ outs }}` interpolation, and shell
  lowering as rule lists.

- `script`: A multi-line script passed to the interpreter. When present, it is
  defined using the YAML `|` block style.

- `description`: Optional discovery metadata for a target or action. It is
  rendered through the normal manifest context and displayed by
  `netsuke help targets`. It does not affect Ninja progress output: that stays
  driven by the referenced rule's `description` for named-rule recipes. Inline
  command and script recipes use the first declared output as a localized
  progress label; see
  [ADR 0060](adrs/adr-0060-readable-inline-recipe-progress.md).

- `env`: A planned mapping of environment variables to apply when this target or
  action runs. Target-level values override rule-level values after the rule is
  resolved.

At most one of `rule`, `command`, `script`, or the planned structured `exec`
recipe may be specified. Executable entries must provide exactly one of these
recipes; an action or target may omit all of them only when its `deps` list is
non-empty, forming a dependency-only aggregate. The parser validates this
exclusivity during deserialization. When multiple fields are present, Netsuke
emits a `RecipeConflict` error with the message "rule, command and script are
mutually exclusive". When `exec` is implemented, this diagnostic must include
all recipe field names.

This union deserializes into the same recipe representation used for rules. The
parser enforces that at most one variant is present and errors if multiple
recipe fields are specified. Omission yields an internal dependency-only
marker; manifest validation then requires non-empty `deps` for actions and
targets and rejects the marker for rules. The marker is not part of the public
recipe enum, preserving its existing exhaustive-match contract.

- `sources`: Files or target outputs the recipe materially consumes. This can
  be a single string or a list of strings. If any source entry matches the
  `name` of another target, that target is built first. `sources` contribute to
  the recipe input placeholder `{{ ins }}` and generated Ninja `$in` syntax.

- `deps`: An optional list of prerequisite target names or paths that must be
  successfully built before this target can be considered current. A change in
  any of these dependencies will trigger a rebuild of the current target, but
  `deps` do not appear in `{{ ins }}` or generated Ninja `$in` syntax.

- `dependency_order`: An optional `parallel` or `serial` policy for the direct
  `deps` list on an action or target. It defaults to `parallel`; `serial`
  preserves declaration order without changing the freshness class of `deps`.

- `order_only_deps`: An optional list of prerequisite target names or paths
  that must be built before this target, but whose modification does not
  trigger a rebuild of this target. This maps directly to Ninja's order-only
  dependencies, specified with the `||` operator.[^7]

<!-- markdownlint-disable MD013 -->

Table: Dependency field lowering semantics

| Field             | Meaning                                                                                           | Passed to recipe as input? | Rebuild trigger? | Ninja mapping                                                      |
| ----------------- | ------------------------------------------------------------------------------------------------- | -------------------------- | ---------------- | ------------------------------------------------------------------ |
| `sources`         | Files or target outputs the recipe materially consumes.                                           | Yes                        | Yes              | Explicit inputs: `build out: rule sources...`                      |
| `deps`            | Prerequisites that must be built and should affect freshness, but are not recipe input arguments. | No                         | Yes              | Implicit inputs: `build out: rule sources... \| deps...`           |
| `order_only_deps` | Prerequisites needed only for sequencing or setup.                                                | No                         | No               | Order-only inputs: `build out: rule sources... \|\| order_only...` |

<!-- markdownlint-enable MD013 -->

The cleaner model is:

- `sources` contribute to `{{ ins }}`; Ninja `$in` is generated backend syntax,
  not a manifest marker.
- `deps` affect ordering and rebuild decisions, but do not appear in
  `{{ ins }}`.
- `order_only_deps` affect ordering only.
- `dependency_order` changes only the scheduling policy for direct `deps`.

- `vars`: An optional mapping of local variables. These variables override any
  global variables defined in the top-level `vars` section for the scope of
  this target only. This provides the same functionality as Ninja's build-local
  variables.[^3]

- `macros`: An optional list of Jinja macro definitions. Each item provides a
  `signature` string using standard Jinja syntax and a `body` declared with the
  YAML `|` block style. Netsuke registers these macros in the template
  environment before rendering other sections.

- `phony`: When set to `true`, the target names a logical operation rather than
  a file. The default value is `false`. For an executable target, the backend
  publishes the name as a native Ninja `phony` alias over a hidden output under
  `.netsuke/phony`, so a file or directory of the same name neither suppresses
  the recipe nor is removed by `clean`. A dependency-only aggregate already
  renders as Ninja's built-in `phony` rule and gains no hidden output. See §5.4
  and
  [ADR-0084](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md).

- `always`: When set to `true`, the target runs on every invocation regardless
  of timestamps or dependencies. The default value is `false`. For a non-phony
  edge the backend makes it permanently dirty through the shared
  `.netsuke/phony/force` node, while retaining the edge-level `restat` that
  lets an unchanged output prune downstream work. An edge that also sets
  `phony` takes the hidden-output lowering instead, where `restat` is
  suppressed and no downstream pruning follows from an unchanged same-named
  file.

- `console`: When set to `true`, Netsuke assigns this action or target's build
  edge to Ninja's special `console` pool so command output can be forwarded as
  it is produced. The default is `false`. Dependency-only aggregates cannot use
  it, and it cannot be combined with a contention class or a custom action pool
  other than `console`. Console selection is edge metadata; it does not change
  action identity or prevent otherwise identical actions from sharing a rule.
  Ninja runs console-pool edges one at a time. See
  [ADR-0061](adrs/adr-0061-select-ninja-console-pool-per-build-edge.md).

### 2.5 Generated Targets and Actions with `foreach`

#### Manifest resource budget

Every parse creates one manifest budget shared by `foreach`, `when`, macro
calls, field rendering, manifest-query rendering, and the `compact` collection
filter. MiniJinja fuel counts instructions; Netsuke counts template-plus-import
source bytes, rendered bytes, `foreach` values, expanded target/action entries,
the modelled bytes that expanded entries retain, and members examined by
`compact`. The defaults are 1,000,000 instructions per evaluation, 100,000,000
instructions per manifest, 1 MiB per value, 16 MiB rendered bytes, 4 MiB source
bytes, 10,000 iterator values, 50,000 expanded entries, 268,435,456 bytes (256
MiB) of retained expansion bytes, 100,000 collection members per call, and
1,000,000 collection members per manifest. The retained-byte charge is a
structural estimate taken before each `foreach` clone; it models each value
node, string payload, and map entry rather than measuring the heap. The two
collection ceilings are fixed contract values rather than operator settings;
`compact` charges each yielded member before the blank check and the append, so
a call examines at most one member past its per-call ceiling and retains at
most that ceiling, while an exhausted manifest allowance can refuse a call on
an earlier member. The allowance bounds yielded members, not iterator-internal
engine work, which ADR-0050 Addendum H records. Each evaluation reserves at
most the per-evaluation fuel limit; successful expressions, macro calls, and
renders refund unused fuel to the aggregate manifest allowance, while exhausted
evaluations do not. Trusted operator configuration may lower these limits;
project configuration, including every file in the project's `extends` chain,
must not widen them, and `manifest_expanded_bytes` follows the same
narrowing-only rule. A malformed, non-positive, or otherwise unrepresentable
budget value is a configuration error rather than an omitted setting. The
source and item charge is taken before an expansion clone is constructed, so an
entry that cannot fit the remaining allowance is refused first; only
serialization growth observed while writing `vars.item` is charged after that
allocation. The loader otherwise emits a localized redacted exhaustion
diagnostic before constructing proportional output or cloned expansion data.

Large sets of similar outputs or setup actions can clutter a manifest when
written individually. Netsuke supports a `foreach` entry within top-level
`targets` and `actions` to generate multiple entries succinctly. The `foreach`
and optional `when` keys accept bare Jinja expressions evaluated after the
initial YAML pass. Each resulting value becomes `item` in the entry context,
and the optional `index` value records the zero-based iteration index. Variable
lookups respect the precedence `globals` < `entry.vars` < per-iteration locals,
and the per-iteration context is carried forward to later rendering.
Action-level `foreach` and `when` expansion is implemented by the same loader
pass as target-level expansion; entries from top-level `actions` keep their
implicit `phony: true` default after expansion.

Conditions are manifest-time decisions. Netsuke evaluates both `foreach` and
`when` while loading the manifest, before the AST is deserialized, before IR
generation, and before Ninja executes. The generated IR and `build.ninja` file
therefore contain only the selected entries. Build-time branching remains the
responsibility of the recipe command or script unless a separate future feature
explicitly models runtime conditions.

Conditional selection crosses the executable-discovery boundary only.
`command_available(...)` drives the existing `which` resolver and converts a
typed search miss into `false`; it does not drive the command-execution
boundary used by `shell()`. Regression tests observe this separation through
`StdlibState::is_impure()`: a minimal availability-only selection keeps the
flag clear, while a shell-in-`when` control sets it. The flag also covers other
impure helpers such as `grep()` and `fetch()`, so it is intentionally a broader
assertion that no impure stdlib helper ran during selection, rather than a
shell-specific invocation count. No new port or adapter is introduced for this
test contract.

The expansion pass returns an `ExpansionReport` to its caller. Its aggregate
target and action filtering counts include every excluded entry, while its
`FilteredEntry` metadata is retained in expansion order up to a fixed limit of
64 records. `omitted_filtered_entries` records excluded entries beyond that
limit. Each retained record contains only the section, an eight-character
bounded hash of the entry name, an optional iteration index, and the length of
the `when` expression; raw names, item values, and expressions are not
returned. Expansion itself emits no tracing or metrics. The loading
orchestrator owns the `trace_expansion_report` adapter that turns the bounded
report into debug events and an aggregate summary, and records the unlabelled,
fixed-cardinality aggregate counters `netsuke_manifest_filtered_targets_total`,
`netsuke_manifest_filtered_actions_total`, and
`netsuke_manifest_omitted_filtered_entries_total`. Manifest-query loading
bypasses this adapter, emitting neither expansion tracing nor these metrics.

```yaml
- foreach: glob('assets/svg/*.svg')
  when: item | basename != 'logo.svg'
  name: "{{ outdir }}/{{ item | basename | replace('.svg', '.png') }}"
  rule: rasterise
  sources: "{{ item }}"
```

For screen readers: The following flowchart shows target-level `foreach` and
`when` expansion from manifest parsing through error handling. Manifest parsing
produces a mutable `ManifestValue`, then the expansion stage calls
`expand_foreach`, which iterates over the `targets` sequence. For each target,
the `foreach` expression or literal sequence is evaluated, and for each
generated item the optional `when` guard is evaluated. When the guard is true,
`vars.item` and `vars.index` are injected into the generated target, and the
target is added to the expanded list. When the guard is false, the generated
target is skipped. After expansion, the original `targets` list is replaced
with the expanded concrete list, and downstream deserialization and rendering
consume the `ManifestValue` without `foreach` or `when` keys. On any error,
failure is propagated with context rather than returning a partially expanded
manifest.

Figure: The `foreach` and `when` target expansion flow, from mutable
`ManifestValue` input through concrete target generation, skipped guarded
items, and contextual error propagation.

```mermaid
flowchart TD
    A[Manifest parsing produces mutable ManifestValue] --> B
    B[Expansion stage calls expand_foreach with ManifestValue and MiniJinja Environment]
    B --> C[expand_foreach iterates over the targets sequence]
    C --> D[For each target, evaluate foreach expression or literal sequence]
    D --> E[For each item, evaluate when guard if present]
    E -->|guard true| F[Inject vars.item and vars.index into generated target]
    F --> G[Add generated target to expanded targets list]
    E -->|guard false| H[Skip this generated target]
    C --> I[Replace targets with expanded concrete target list]
    I --> J[Downstream deserialization and rendering consume ManifestValue without foreach or when keys]
    J --> K[On any error, propagate failure with context instead of partially expanded manifest]
```

Each element in the sequence produces a separate entry. The iteration context:

- `item`: current element
- `index`: 0-based index (optional)
- Variables resolve with precedence `globals` < `entry.vars` < iteration locals

Jinja control structures cannot shape the YAML; all templating must occur
within the string values. The resulting build graph is still fully static and
behaves the same as if every target were declared explicitly.

#### Expansion invariants

Expansion is a pure transform of the parsed manifest value. The obligations are
stated as clauses `C-1` to `C-5` so tests, diagnostics, and later design work
can cite them.

- `C-1` **Verbatim copy.** Every field that is not a control key (`foreach`,
  `when`) is copied into each generated entry unchanged. `vars` is the only
  field that expansion itself edits.
- `C-2` **Authoring key order.** An expanded entry's key sequence is the source
  key sequence with the control keys deleted, keeping the relative order of
  every other key. A `foreach` entry that has no `vars` gains `vars` at the end.
  `item` and `index` are appended to the `vars` key sequence, or keep their
  position when the author already wrote that key. Static entries gain no keys.
  A `foreach` entry is cloned in source order with both control keys skipped,
  so no removal happens there. A static entry removes `when` with
  `shift_remove`: `serde_json::Map::remove` is a `swap_remove` under
  `preserve_order` and would move the last key into the vacated slot.
- `C-3` **Iteration values.** `item` is the iteration value as the evaluator
  returns it, and `index` is its zero-based position as a `u64`. Both override
  colliding user `vars` entries in place. Sequence order is preserved, but the
  keys of an object `item` arrive sorted, because MiniJinja is built without
  `preserve_order` and stores maps as a `BTreeMap`; nested key order inside an
  `item` is therefore outside `C-2`.
- `C-4` **Conditions.** `when` must be a non-empty string. It is evaluated
  over the entry's own `vars`, plus `item` and `index` for a `foreach` entry,
  with manifest-level `vars`, `env`, `glob`, and the standard library available
  as environment globals. It is removed whether the entry is kept or dropped.
  The clause covers static and `foreach` entries in both the `targets` and
  `actions` sections. A static entry whose `vars` is not an object is evaluated
  against an empty context rather than rejected. A bare undefined name excludes
  the entry, because `MiniJinja` truthiness reads the undefined value as false;
  an undefined name that an expression consumes — as an operand, in a
  comparison, or as a template substitution — is an error under the strict
  undefined setting.
- `C-5` **Outside the contract.** Manifest-query mode, where a refused helper
  leaves an entry `Conditional` and expansion adds the synthetic
  `conditional: true` field, and the document state observable after an error,
  are not part of these invariants.

ADR-0003 scopes `foreach` and `when` to "manifest targets" and rejects
*action-level* control keys: expansion of the steps inside a target's own
recipe. The top-level `actions` section stays in scope under that reading; it
is a list of target-shaped entries, and the same pass walks both sections.

### 2.6 Planned Recipe Ergonomics and Execution Feedback

The string-based recipe model lets authors write ordinary shell syntax without
leaking Ninja syntax into manifests. A shell fallback such as `${CARGO:-cargo}`
is written exactly that way; Netsuke owns the chosen backend and escapes its
file format when it emits `build.ninja`.

Command-list recipes also carry the typed, literal `command_isolation` field.
Its `shared` default preserves legacy execution, while `isolated` gives each
entry the action's working-directory and environment baseline on every route.
The field does not make shell text portable: POSIX `${VAR:-default}` expansion
is unavailable on the default Windows PowerShell route. See
[ADR-0045](adrs/adr-0045-isolate-command-list-entries.md) for the decision and
compatibility constraints.

Command-list failure markers retain the action fingerprint and one-based entry
index. After Ninja exits, the CLI runner resolves the fingerprint through an
invocation-local index of canonical command-list edges and adds bounded output
names to diagnostics. This extension stays runner-private: marker parsing,
public process request types, and the public command-list AST remain unchanged.
The external `public_api_fixture` continues to validate the AST boundary
without exposing runtime attribution.

Target-name escaping and byte truncation are private to
`src/runner/process/command_list_targets.rs` and serve only this diagnostic
formatter; they are not general path-formatting interfaces. The runner resolves
the marker and emits failure telemetry on the caller thread after the stderr
worker joins. Tests observe that event on the same thread, so the separate
test-process callsite-interest support does not change this production
boundary. The build and `-t` tool adapters use the private
`NinjaInternalCommand` variants to share process execution while retaining
command-specific configuration and diagnostic metadata. Keep those variants and
their settings private to the runner process module; public build and tool
request types remain unchanged.

Netsuke should add four complementary capabilities.

#### Backend dollar escaping (implemented)

The rest of this section is prospective: the three capabilities that follow it
describe intended work, not shipped behaviour. This subsection alone records
what is now implemented.

After Netsuke has resolved its own placeholders (`{{ ins }}` and `{{ outs }}`)
and before writing a Ninja file, the Ninja backend escapes every remaining
literal dollar signs in command and script text as `$$`. This keeps shell
variables such as `$PATH`, `${CARGO:-cargo}`, and `$RUSTFLAGS` readable in the
manifest while preserving the existing generated Ninja semantics.

This is a backend concern, not an IR concern. The IR continues to contain plain
command or script text with no Ninja-specific escaping. The backend conversion
accepts only completed shell text and returns an opaque Ninja-value type, which
makes applying the conversion before placeholder lowering or applying it twice
an invalid internal call rather than a convention left to review. Paths use a
separate boundary: a literal space is escaped as a `$` followed by a space,
Ninja's own path escape, while values containing a pipe or a control character
are rejected because Ninja's path grammar cannot represent them. A dollar or a
colon is likewise rejected, even though Ninja can escape both; Netsuke has not
adopted that part of the grammar.

Metadata follows the same emission-boundary rule. A `description`, `depfile`,
`deps`, or `pool` keeps its backend-neutral IR text, and the Ninja writer
escapes only the emitted binding, doubling a literal dollar and rejecting
newline, carriage-return, and NUL. ADR 0014 records the boundary and its
migration consequences.

#### Structured environment mapping

Rules, targets, and actions should accept an `env` mapping. Rule-level values
define defaults for all users of that rule; target and action values override
or extend them after rule resolution.

The initial schema should support:

- `NAME: "value"`: set an exact variable value.
- `NAME: { value: "value" }`: set an exact value using explicit object syntax.
- `NAME: { default: "value" }`: set the value only when the variable is absent.
- `NAME: { prepend: "path" }`: prepend one path entry to the inherited value.
- `NAME: { append: "path" }`: append one path entry to the inherited value.
- `NAME: { unset: true }`: remove the variable for this recipe invocation.

For `prepend` and `append`, Netsuke uses the platform path-list separator. A
future extension may allow an explicit `separator`, but the default must be
host-correct so common `PATH` edits do not require shell code.

The manifest `env` block affects only the execution environment Netsuke applies
to rules, targets, and actions. It is separate from the Jinja `env()` helper in
[§4.4](#44-essential-custom-functions),
which reads from the process environment while the manifest is evaluated.

#### Environment layering and conflicts

Environment values move through three layers:

- The manifest schema accepts `env` mappings on rules, targets, and actions.
  A scalar string is shorthand for an exact set operation.
- The AST represents those entries as `EnvValue` and `EnvOperation`, preserving
  the user-facing shape for validation and diagnostics.
- The IR lowers each validated entry into an `EnvBinding`, which is the backend
  contract used when rendering an executable action.

Each explicit operation object must contain exactly one of `value`, `default`,
`prepend`, `append`, or `unset`. Objects that contain none or more than one of
those keys are invalid, even when the operations could theoretically be
composed. Rule-level bindings are merged first. Target or action bindings then
replace rule bindings with the same variable name, while bindings for distinct
variables are carried forward unchanged. Composition across levels, such as a
rule-level `prepend` followed by a target-level `append` for the same variable,
is deferred until the design defines ordered environment operations.

Example:

```yaml
actions:
  - name: test-nextest
    description: Run tests with cargo-nextest
    when: command_available(env("CARGO", default="cargo") ~ " nextest")
    env:
      PATH:
        prepend: "{{ prepend_path }}"
      CARGO:
        default: cargo
      RUSTFLAGS: >-
        {{ [rust_flags, env('RUST_FLAGS', default='')] | compact | join(' ') }}
    exec:
      program: "{{ env('CARGO', default='cargo') }}"
      args:
        - nextest
        - run
        - "{{ cargo_flags }}"
        - "{{ env('BUILD_JOBS', default='') }}"
```

The example is illustrative rather than final syntax for Cargo subcommands. The
implementation must define whether `program` may include subcommands or whether
`args` must carry every token after the executable.

#### Structured `exec` recipes

A planned `exec` recipe should model commands as an executable plus an argument
vector instead of shell text:

```yaml
exec:
  program: "{{ env('CARGO', default='cargo') }}"
  args:
    - nextest
    - run
    - "{{ cargo_flags }}"
```

The renderer must treat each argument as one argv element and quote it for the
selected backend. List-valued expressions should be supported without forcing
authors to pre-tokenize flags into strings. This avoids accidental word
splitting and reduces the need for `shell_quote` in ordinary recipes.

#### Execution feedback

Named-rule descriptions are the source of normal Ninja progress text. Target
and action descriptions are discovery metadata displayed by
`netsuke help targets`; they do not affect Ninja progress output. Inline
command and script edges instead carry a localized, bounded progress label
derived from their first declared output, as decided in
[ADR 0060](adrs/adr-0060-readable-inline-recipe-progress.md). Planned
target/action environment mappings remain separate future work under roadmap
item 3.14.9. Conditional branch-selection messages belong in Netsuke's verbose
diagnostics, not in mandatory recipe output:

- In `netsuke help targets`, target and action `description` values explain the
  operations available in the manifest.
- For named-rule recipes, the referenced rule's `description` explains the task
  in normal Ninja output.
- In verbose output, Netsuke reports why manifest-time conditional branches were
  included or skipped.
- Netsuke should not add generic mutually exclusive `debug`, `info`, or `warn`
  manifest keys for recipe selection. Warnings should be reserved for degraded
  behaviour that Netsuke can classify itself.

### 2.7 Table: Netsuke Manifest vs. Makefile

To illustrate the ergonomic advantages of the Netsuke schema, the following
table compares a simple C compilation project defined in both a traditional
`Makefile` and a `Netsukefile` file. The comparison highlights Netsuke's
explicit, structured, and self-documenting nature.

| Feature         | Makefile Example                                                                   | Netsukefile Example                                                                                               |
| --------------- | ---------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Variables       | CC=gcc                                                                             | { vars: { cc: gcc } }                                                                                             |
| Macros          | define greet\\t@echo Hello $$1endef                                                | { macros: { signature: "greet(name)", body: "Hello {{ name }}" } }                                                |
| Rule Definition | %.o: %.c\\n\\t$(CC) -c $< -o $@                                                    | { rules: { name: compile, command: "{{ cc }} -c {{ ins }} -o {{ outs }}", description: "Compiling {{ outs }}" } } |
| Target Build    | my_program: main.o utils.o\\t$(CC) $^ -o $@                                        | { targets: { name: my_program, rule: link, sources: [main.o, utils.o] }                                           |
| Readability     | Relies on cryptic automatic variables ($@, $\<, $^) and implicit pattern matching. | Uses explicit, descriptive keys (name, rule, sources) and standard YAML list/map syntax.                          |

### 2.8 Manifest composition and bundle resolution

RFC 0003 defines deterministic resolution for versioned local bundles. The
following sequence shows how a manifest resolves, validates, and locks a
namespaced bundle.

For screen readers: The manifest asks the resolver to resolve a bundle source
and version. The resolver enumerates sorted catalogue candidates, selects the
highest compatible SemVer, validates parameters and exports, obtains the
canonical content digest, verifies the lock, and returns namespaced exported
declarations.

```mermaid
sequenceDiagram
    participant Manifest
    participant Resolver
    participant Catalogue
    participant Bundle
    participant Lock

    Manifest->>Resolver: resolve bundle source and version
    Resolver->>Catalogue: enumerate candidates in sorted order
    Catalogue-->>Resolver: bundle descriptors
    Resolver->>Resolver: select highest compatible SemVer
    Resolver->>Bundle: validate parameters and exports
    Bundle-->>Resolver: canonical content digest
    Resolver->>Lock: verify selected version and digests
    Lock-->>Resolver: lock status
    Resolver-->>Manifest: namespaced exported declarations
```

Figure: Local bundle resolution and lock verification.

RFC 0004 extends this composition flow to external Git bundles. It preserves
the same verification boundary while adding exact reference resolution,
provenance, and content-addressed caching.

For screen readers: The manifest asks the Git resolver for an exact tag or
commit. The resolver fetches normalized Git references or a full commit, then
the verifier checks the subdirectory, metadata, SemVer, and canonical digest.
The verifier reads or publishes the verified content-addressed bundle, compares
tag, peeled-commit, and digest values with the lock, and returns a verified
bundle instance to the manifest.

```mermaid
sequenceDiagram
    participant Manifest
    participant GitResolver
    participant GitRemote
    participant Cache
    participant Verifier
    participant Lock

    Manifest->>GitResolver: resolve exact tag or commit
    GitResolver->>GitRemote: fetch normalized refs/tags/... or full commit
    GitRemote-->>GitResolver: Git objects and tag provenance
    GitResolver->>Verifier: verify subdir, metadata, SemVer, and canonical digest
    Verifier->>Cache: read or publish content-addressed bundle
    Cache-->>Verifier: verified content
    Verifier->>Lock: compare tag, peeled commit, and digest
    Lock-->>Verifier: lock verification result
    Verifier-->>Manifest: verified bundle instance
```

Figure: External Git bundle verification and cache-backed lock resolution.

### 2.9 Progressive-enhancement contracts

This table records the accepted resolutions for the outstanding decisions in
RFCs 0021 to 0025. ADRs 0075 to 0081 were accepted on 2026-11-09; references to
earlier ADRs identify existing contracts. Each deferred decision has an owning
roadmap task and the D-17 merge gate.

| RFC / item              | Proposed resolution or deferral                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | Governing ADR                                                                                                                                                                                                                                                                     | Owning task(s)                                | D-17 gate                                                  |
| ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- | ---------------------------------------------------------- |
| RFC 0021 §10, OD-21     | ADR-0077 decides distinct readiness, preparation, and record semantics. ADR-0075 governs manifest schema admission; ADR-0043 governs persisted action-plan versions. Probe limits use `probe_timeout_ceiling_seconds`, `probe_output_ceiling_bytes`, and `probe_external_deny` through the shared configuration owner. Defer the exact `python-venv` inspection contract to 23.1.2; lease identity and acquisition to 20.2.1/20.2.3; record retention and interrupted recovery to 23.2.2; and external-probe executable identity restrictions to 23.3.2. A uv integrity probe is outside this feature and has no owner until a separate proposal establishes demand. | [ADR-0076](adrs/adr-0076-progressive-enhancement-contract-boundaries.md), [ADR-0077](adrs/adr-0077-managed-state-schema.md), [ADR-0075](adrs/adr-0075-manifest-schema-versions-and-admission.md), [ADR-0043](adrs/adr-0043-consolidated-structured-command-execution-contract.md) | 20.2.1; 23.1.2; 20.2.1/20.2.3; 23.2.2; 23.3.2 | ADR amendment merged before the owning task's code merges. |
| RFC 0022 §9, OD-22      | ADR-0078 decides typed root inputs, shared bundle-value types, and `--input` registered once in ADR-0016's canonical command metadata. Shared integer and path validation belongs to 20.2.1 with 17.1.3; profile overlay order belongs to 5.3.1. Dependent defaults and custom validators require canary evidence and a separate accepted decision before implementation.                                                                                                                                                                                                                                                                                            | [ADR-0076](adrs/adr-0076-progressive-enhancement-contract-boundaries.md), [ADR-0078](adrs/adr-0078-typed-task-input-schema.md)                                                                                                                                                    | 20.2.1/17.1.3; 5.3.1; 21.3.1                  | ADR amendment merged before the owning task's code merges. |
| RFC 0023 §9, OD-23      | ADR-0079 decides exact-path ownership, producer/source conflict rules, and bounded selection through `clean_owned`. Defer platform deletion primitives to 24.2.1, resource-lease identity to 20.2.1, and initial numeric limits to 24.1.2. Trash-and-rename, adoption receipts, wildcard collections, role selectors, and remote delivery require a separate RFC and have no implementation owner here.                                                                                                                                                                                                                                                              | [ADR-0076](adrs/adr-0076-progressive-enhancement-contract-boundaries.md), [ADR-0079](adrs/adr-0079-artefact-ownership-schema.md)                                                                                                                                                  | 24.2.1; 20.2.1; 24.1.2                        | ADR amendment merged before the owning task's code merges. |
| RFC 0024 §9, OD-24      | ADR-0076 and ADR-0080 decide the `contention_capacity_ceiling`, reject a `console`-pool conflict, and reject rule defaults in the initial grammar. The concrete injective class-name encoding and its tests belong to 22.1.2. Multi-resource and cross-host scheduling require separate proposals.                                                                                                                                                                                                                                                                                                                                                                   | [ADR-0076](adrs/adr-0076-progressive-enhancement-contract-boundaries.md), [ADR-0080](adrs/adr-0080-contention-class-schema.md)                                                                                                                                                    | 22.1.1; 22.1.2                                | ADR amendment merged before the owning task's code merges. |
| RFC 0025 §§10–11, OD-25 | ADR-0076 decides the shallow-end compatibility contract. ADR-0081 decides opt-in, explicitly scoped rules over ADR-0056's typed inventory, with monotone composition against trusted policy. Defer operator policy placement and floor configuration to 25.2.1, selected-closure metadata to 25.2.2, and the reusable inventory boundary to 25.1.1. Exceptions, presets, patterns, and context coverage need a separate accepted proposal before an owner is assigned.                                                                                                                                                                                               | [ADR-0076](adrs/adr-0076-progressive-enhancement-contract-boundaries.md), [ADR-0081](adrs/adr-0081-maturity-policy-schema.md), [ADR-0056](adrs/adr-0056-manifest-linting-under-netsuke-check.md)                                                                                  | 25.2.1; 25.2.2; 25.1.1                        | ADR amendment merged before the owning task's code merges. |

## Section 3: Parsing and Deserialization Strategy

Once the Jinja evaluation stage has produced a pure YAML string, the next
critical step is to parse this string and deserialize it into a structured, in-
memory representation. The choice of libraries and the definition of the target
data structures are crucial for the robustness and maintainability of Netsuke.

### 3.1 Crate Selection: `serde_saphyr`

Netsuke now relies on `serde_saphyr` for YAML parsing and serialization. The
crate wraps the actively maintained `saphyr` parser while preserving the
familiar `serde_yaml`-style API: helpers such as `from_str`, `from_reader`, and
`to_string` integrate cleanly with `serde` derives, and the error type exposes
line and column information for diagnostics. This provides a maintained,
panic-free alternative to the archived `serde_yml` without forcing a redesign
of the parsing pipeline.

Because `serde_saphyr` intentionally omits a bespoke `Value` tree, Netsuke
deserializes manifests into `serde_json::Value` for its intermediate
transformations. The JSON value retains YAML anchors, scalars, and sequences in
data structures that are easy to traverse and mutate. Once templating and
`foreach` expansion complete, `serde_path_to_error` tracks the field path while
Serde converts the expanded JSON value into the typed manifest AST. Only this
conversion uses the path adapter. YAML parsing retains its original source
locations, and MiniJinja traversal still uses `canonical_value::PathRef`.

The path tracker can only follow Serde while Serde reads from the tracked
deserializer. A flattened field or an untagged enum makes Serde buffer the
value and read it elsewhere, which would cut the path short. `Rule`, `Target`
and `StringOrList` therefore implement `Deserialize` by hand, while their
`Serialize` output is unchanged. One consequence is visible to Rust code that
parses the AST types directly with `serde_saphyr`: a custom YAML tag on `name`,
`command`, `script`, `rule`, `sources`, `deps` or `order_only_deps` was
rejected, and is now ignored, as the manifest loader and therefore the CLI have
always done. Likewise `command_isolation: !isolated`, a tag with no value, was
read as `isolated` and is now read as unset, which means `shared`; write
`command_isolation: isolated` instead.

The manifest diagnostic adapter bounds and escapes the path and the Serde
reason, and localizes the recipe reasons. The visible cause is a
`ManifestConversionError`, whose `original()` method returns the untouched JSON
error. That error is kept off the `source()` chain, because renderers print
every link and Serde's message can quote an unbounded manifest key.

`serde_saphyr::from_str::<T>` returns a value without exposing its
deserializer, so an adapter such as `serde_path_to_error` cannot wrap that
entry point directly. `serde-saphyr` 1.2.0 does support wrappers through
`with_deserializer_from_str`, which passes the deserializer to a closure.
Netsuke does not use it for path tracking: the YAML stage targets
`serde_json::Value`, and the typed conversion happens after expansion.

The shared admission function `parse_admitted_document` supplies an explicit
`serde_saphyr` policy, defined in `src/manifest/yaml_policy.rs`, for both
command loading and discovery. It pins the 1.2.0 parser defaults for depth,
nodes, events, anchors, aliases, alias replay, merge keys, key length, flow
nesting and buffered comments documented in the users' guide, so a dependency
upgrade cannot change them silently. Retained anchors have two separate
counters: 1,000,000 event copies, and 64 MiB of owned string payload copies.
Borrowed input text is excluded from the second. The event and node budgets are
reached before the alias-replay total, and recorded anchor buffers hold
expanded events, so replay does not nest.

The reader byte cap follows the configured source allowance. For string input
the manifest budget charges the actual UTF-8 length before parsing. Neither
check bounds an earlier filesystem read.

The YAML diagnostic adapter suppresses the parser's own source snippet. A
renderer can still request the lines around a span, and lines have no length
limit, so for a parser-limit failure the adapter answers with a short window of
the failing line alone. The line, column and byte offset are unchanged. An
over-long key has no error of its own: its position decides which syntax error
the parser reports. A syntax error on a line longer than the key limit is
therefore excerpted too. Other YAML diagnostics are not bounded by this rule.

Adopting `serde_saphyr` delivers the features Netsuke depends on:

- Full YAML 1.2 support with alias resolution handled during parsing.
- Drop-in compatibility with existing `serde` derives, keeping the AST code
  unchanged.
- Structured errors that carry location metadata for precise diagnostics.

An Architecture Decision Record documents the migration rationale and
compatibility results; no further action is required beyond monitoring upstream
releases.

### 3.2 Core Data Structures (`ast/mod.rs`)

The Rust structs that `serde_saphyr` deserializes into form the Abstract Syntax
Tree (AST) of the build manifest. These structs must precisely mirror the YAML
schema defined in Section 2. They will be defined in a dedicated module,
`src/ast/mod.rs`, and annotated with `#[derive(Deserialize)]` (and `Debug`) to
enable automatic deserialization and easy debugging.

The authoritative live AST contract is [src/ast/mod.rs](../src/ast/mod.rs).
Fields and types marked `FUTURE` in the snippet below are forward-looking API
sketches. `Target.description` is implemented optional discovery metadata; the
remaining forward-looking fields describe the intended schema once the roadmap
tasks land and are not assertions about the current codebase.

Rust

```rust
// In src/ast/mod.rs

use serde::Deserialize;
use std::collections::HashMap;

/// Represents the top-level structure of a Netsukefile file.
#[serde(deny_unknown_fields)]
pub struct NetsukeManifest {
    pub netsuke_version: Version,

    #[serde(default)]
    pub vars: HashMap<String, serde_json::Value>,

    #[serde(default)]
    pub macros: Vec<MacroDefinition>,

    #[serde(default)]
    pub rules: Vec<Rule>,

    #[serde(default)]
    pub actions: Vec<Target>,

    pub targets: Vec<Target>,

    #[serde(default)]
    pub defaults: Vec<String>,
}

/// Represents a reusable command template.
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    #[serde(flatten)]
    pub recipe: Recipe,
    pub description: Option<String>,
    // FUTURE: planned Rule.env extension; not present in src/ast/mod.rs yet.
    #[serde(default)]
    pub env: HashMap<String, EnvValue>,
    #[serde(default)]
    pub deps: StringOrList,
    // Additional fields like 'pool' or 'restat' can be added here
    // to map to more advanced Ninja features.
}

/// Select whether ordered command-list entries share shell state.
#[derive(Default)]
#[serde(rename_all = "lowercase")]
pub enum CommandIsolation {
    #[default]
    Shared,
    Isolated,
}

/// A union of execution styles for both rules and targets.
#[serde(untagged)]
pub enum Recipe {
    Command {
        command: StringOrList,
        // Serialize only Isolated; omitting Shared preserves legacy hashes.
        #[serde(
            rename = "command_isolation",
            default,
            skip_serializing_if = "CommandIsolation::is_shared"
        )]
        isolation: CommandIsolation,
    },
    Script { script: String },
    Rule { rule: StringOrList },
    // FUTURE: planned Recipe::Exec extension; not present in src/ast/mod.rs yet.
    Exec { exec: ExecRecipe },
}

/// FUTURE: A structured command recipe that avoids shell word splitting.
#[serde(deny_unknown_fields)]
pub struct ExecRecipe {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

/// Represents a single build target or edge in the dependency graph.
#[serde(deny_unknown_fields)]
pub struct Target {
    pub name: StringOrList,
    #[serde(flatten)]
    pub recipe: Recipe,

    #[serde(default)]
    pub sources: StringOrList,

    #[serde(default)]
    pub deps: StringOrList,

    #[serde(default)]
    pub dependency_order: DependencyOrder,

    #[serde(default)]
    pub order_only_deps: StringOrList,

    #[serde(default)]
    pub vars: HashMap<String, serde_json::Value>,

    /// Optional discovery metadata shown by `netsuke help targets`.
    #[serde(default)]
    pub description: Option<String>,

    // FUTURE: planned Target.env extension; not present in src/ast/mod.rs yet.
    #[serde(default)]
    pub env: HashMap<String, EnvValue>,

    /// Declares that the target is a logical operation rather than a file.
    #[serde(default)]
    pub phony: bool,

    /// Force the recipe to run even if the outputs are up to date.
    #[serde(default)]
    pub always: bool,

    /// Select Ninja's special console pool for this target's build edge.
    #[serde(default)]
    pub console: bool,
}

/// FUTURE: Environment variable operations applied to a recipe invocation.
#[serde(untagged)]
pub enum EnvValue {
    Value(String),
    Operation(EnvOperation),
}

#[serde(deny_unknown_fields)]
pub struct EnvOperation {
    pub value: Option<String>,
    pub default: Option<String>,
    pub prepend: Option<String>,
    pub append: Option<String>,
    pub unset: Option<bool>,
}

/// An enum to handle fields that can be either a single string or a list of strings.
#[serde(untagged)]
pub enum StringOrList {
    #[default]
    Empty,
    String(String),
    List(Vec<String>),
}
```

*Note: The* `StringOrList` *enum preserves whether the manifest supplied one
string or an ordered list. The same type represents command recipes, sources,
dependencies, order-only dependencies, and rule selectors; command lists are
executed in order, while path-like fields are interpreted only at the
manifest-to-IR boundary.*

`StringOrList` owns the conversions that only need to know its own shape:
`map_each` applies a function to every contained string, and `to_string_vec` and
`as_single` build on it. Path conversion deliberately does not live here. The
AST models the manifest's surface syntax, in which `sources`, `deps` and
`order_only_deps` are plain strings; only manifest-to-IR lowering decides they
name files on disk, so `src/ir/from_manifest/support/mod.rs::to_paths` performs
that interpretation at the boundary. Keeping `camino` out of `src/ast/mod.rs`
stops filesystem concerns leaking into the domain model.

#### Example Manifest and AST

The following minimal Netsukefile shows how the derived structures behave when
unknown fields are denied.

YAML

```yaml
netsuke_version: "1.0.0"
targets:
  - name: hello
    command: echo hi
```

Rust

```rust
use std::collections::HashMap;
use netsuke::ast::*;

let ast = NetsukeManifest {
    netsuke_version: Version::parse("1.0.0").unwrap(),
    vars: HashMap::new(),
    macros: vec![],
    rules: vec![],
    actions: vec![],
    targets: vec![Target {
        name: StringOrList::String("hello".into()),
        recipe: Recipe::Command {
            command: "echo hi".into(),
            isolation: CommandIsolation::Shared,
        },
        sources: StringOrList::Empty,
        deps: StringOrList::Empty,
        dependency_order: DependencyOrder::Parallel,
        order_only_deps: StringOrList::Empty,
        vars: HashMap::new(),
        description: None,
        phony: false,
        always: false,
        console: false,
    }],
    defaults: vec![],
};
```

### 3.3 YAML-First Multi-Stage Ingestion

The integration of a templating engine like Jinja fundamentally shapes the
parsing pipeline, mandating a two-pass approach. It is impossible to parse the
user's `Netsukefile` file with `serde_saphyr` in a single step.

Consider a manifest containing Jinja syntax:

YAML

```yaml
targets:
  - name: my_app
    sources: "{{ glob('src/*.c') }}"
    rule: compile
```

The value of `sources`, `{{ glob('src/*.c') }}`, is a plain YAML string. The
manifest must be valid YAML before any templating occurs, so the parser can
first load it into a `serde_json::Value` tree.

Once parsed, Netsuke performs a series of transformation stages:

1. **Schema admission:** For a mapping root, the literal `netsuke_version` is
   checked immediately after YAML parsing. The reader rejects missing,
   non-string, malformed, or unsupported versions before registering variables
   or macros, expanding control keys, or evaluating templates. A non-mapping
   root retains its structural diagnostic.
2. **Template Expansion:** The `foreach` and optional `when` keys in the raw
   YAML are evaluated to generate additional target and action entries. Each
   iteration layers the `item` and `index` variables over the manifest's
   globals and any entry-local variables. This is the only stage that owns
   manifest-time condition semantics.
3. **Deserialization:** The expanded document is deserialized into the typed
   [`NetsukeManifest`] AST.
4. **Final Rendering:** Remaining string fields are rendered using Jinja,
   resolving expressions such as `{{ glob('src/*.c') }}`.

This data-first approach avoids a lossy text-rendering pre-pass and keeps YAML
parsing and template evaluation cleanly separated.

### 3.4 Design Decisions

The AST structures are implemented in `src/ast/mod.rs` and derive
`Deserialize`. Unknown fields are rejected to surface user errors early.
`StringOrList` provides a default `Empty` variant, so optional lists are
trivial to represent. The manifest version is parsed using the `semver` crate
to validate that it follows semantic versioning rules. Global and target
variable maps now share the `ManifestMap` alias:

```rust
type ManifestMap = serde_json::Map<String, serde_json::Value>;
```

This alias preserves booleans and sequences needed for Jinja control flow while
presenting a stable public API surface. The `serde_json` library is built with
the `preserve_order` feature so the backing `ManifestMap` retains the insertion
order observed in the YAML manifest. This guarantees that downstream consumers
see keys in a stable sequence after foreach expansion, matching the authoring
intent and keeping diagnostics and serialized output predictable (clause `C-2`,
*Expansion invariants* in section 2.5). Targets also accept optional `phony` and
`always` booleans. They default to `false`, making it explicit when an action
should run regardless of file timestamps. Both flags reach the emitter
unchanged and apply to executable edges: `phony` selects the hidden-output and
alias lowering and `always` makes the edge permanently dirty (§5.4). A
dependency-only aggregate renders as Ninja's built-in `phony` rule with no
recipe, so neither flag changes its statement. Targets listed in the `actions`
section are deserialized using a custom helper so they are always treated as
`phony` tasks. This ensures preparation actions never generate build artefacts.
Convenience functions in `src/manifest/mod.rs` load a manifest from a string or
a file path, returning `anyhow::Result` for straightforward error handling.
Diagnostics now wrap source and manifest identifiers in the `ManifestSource` and
`ManifestName` newtypes, allowing downstream tooling to reuse the strongly
typed strings when producing errors or logs.

The ingestion pipeline now parses the manifest as YAML before any Jinja
evaluation. A dedicated expansion pass handles `foreach` and `when`, and string
fields are rendered only after deserialization, keeping data and templating
concerns clearly separated. Because the expansion pass runs before typed AST
deserialization, `foreach` and `when` are not AST fields, and they must not be
interpreted by IR generation, Ninja generation, or the process runner. Recipe
validation follows rendering of each target's `deps`, so the dependency-only
contract is checked against the resolved dependency list.

### 3.5 Testing

Unit tests in `tests/ast_tests.rs` and behavioural scenarios in
`tests/features/manifest.feature` exercise the deserialization logic. They
assert that manifests fail to parse when unknown fields are present, and that a
minimal manifest round-trips correctly. A collection of sample manifests under
`tests/data` cover both valid and invalid permutations of the schema. These
fixtures are loaded by the tests to ensure real-world YAML files behave as
expected. This suite guards against regressions as the schema evolves.

Environment-dependent tests follow the seam taxonomy in
[ADR-0008](adrs/adr-0008-environment-seam-taxonomy.md): tests inject a
boundary-owned reader or value, while an end-to-end test configures only its
spawned child process. This keeps environment lookup outside the domain
behaviour under test and avoids process-global mutation or synchronization
locks.

## Section 4: Dynamic Builds with the Jinja Templating Engine

To provide the dynamic capabilities and logical expressiveness that make a
build system powerful and "friendly," Netsuke will integrate a Jinja templating
engine. This engine acts as the user's primary tool for scripting and
configuration within the YAML manifest.

### 4.1 Crate Selection: `minijinja`

The recommended templating engine is `minijinja`.

This crate is the ideal choice for several reasons. It is explicitly designed
as a Rust implementation of the Jinja2 template engine, aiming for close
compatibility with its syntax and behaviour.[^15] This is advantageous as
Jinja2 is a mature, well-documented, and widely understood language, reducing
the learning curve for new Netsuke users. Furthermore,

`minijinja` is designed with minimal dependencies, which is beneficial for
keeping Netsuke's compile times and binary size reasonable.[^17] Its API is
well-documented and provides first-class support for adding custom functions
and filters, which is essential for extending its capabilities to suit the
needs of a build system.[^16]

Alternative template engines like Askama are less suitable for this use case.
Askama is a type-safe engine that compiles templates into Rust code at build
time.[^18] This model is incompatible with Netsuke's requirement to load and
parse user-defined manifest files at runtime.

`minijinja`, with its dynamic environment and runtime rendering, is perfectly
aligned with Netsuke's architecture.

### 4.2 The Jinja Environment and Context

Netsuke will construct a single `minijinja::Environment` instance at startup.
This environment will be configured with a set of custom functions and filters
that provide build-specific functionality.

When rendering a user's `Netsukefile` file, the initial context provided to the
template will be constructed from the `vars` section of the manifest. This
allows users to define variables in their YAML and immediately reference them
within Jinja expressions. For example:

YAML

```yaml
vars:
  compiler: gcc
  src_dir: src

targets:
  - name: "{{ compiler }}_output"
    sources: "{{ glob(src_dir ~ '/*.c') }}"
    #...
```

The `vars` mapping is read directly from the raw YAML before any Jinja is
evaluated. This avoids a lenient rendering pass for undefined placeholders and
keeps evaluation deterministic. The values are injected into the environment
prior to rendering.

The parser copies `vars` values into the environment using
`Value::from_serializable`. This preserves native YAML types so Jinja's
`{% if %}` and `{% for %}` constructs can branch on booleans or iterate over
sequences. Keys must be strings; any non-string key causes manifest parsing to
fail. Attempting to iterate over a non-sequence results in a render error
surfaced during manifest loading.

### 4.3 User-Defined Macros

Netsuke allows users to declare reusable Jinja macros directly in the manifest.
These are provided in a top-level `macros` list where each entry defines a
`signature` and a `body` string. The body must use YAML's `|` block syntax so
multi-line macro definitions remain readable. All macros are registered with
the template environment before any other section is rendered.

YAML

```yaml
macros:
  - signature: "greet(name)"
    body: |
      Hello {{ name }}
```

Macros can be invoked in any templated field using normal Jinja call syntax.
For example:

```yaml
rules:
  - name: hello
    command: "echo {{ greet('world') }}"
```

If a macro name matches a built-in function or filter, the macro overrides the
built-in definition. This mirrors Jinja's behaviour and follows `minijinja`
semantics where later definitions shadow earlier ones.

The manifest loader compiles each macro definition into an internal template
and registers a wrapper function that evaluates the macro on demand. The
wrapper constructs a fresh MiniJinja state for every invocation so macro calls
do not depend on the lifetime of the manifest parsing state. This preserves
MiniJinja's argument handling, including keyword parameters and a macro's own
`caller` support, while allowing later macros to override earlier ones.

A `{% call %}` block that targets another manifest macro additionally depends
on definition order. The callee must be defined before the caller: an earlier
callee is captured in the caller's render state, while a later callee is
reached through the fresh-state global fallback, which cannot carry the call
block. Expression-form `when` clauses have no import prelude and therefore
always take the fallback path. The users' guide documents the reorder remedy,
and
[ADR-0092](adrs/adr-0092-manifest-macro-call-blocks-depend-on-definition-order.md)
records the limitation; order-independent binding is deferred to roadmap 7.1.5.

Template rendering and macro invocation are each wrapped in a bounded, redacted
telemetry boundary, kept separate from evaluation so manifest content never
reaches a span or a metric label.
[ADR-0009](adrs/adr-0009-bounded-redacted-telemetry-for-manifest-evaluation.md)
records this decision; see the
[developer's guide](developers-guide.md#manifest-telemetry-template-render-and-macro-invocation)
for the metric names, bounded label vocabulary, and redaction rules. The
separate test-process callsite-interest workaround is recorded in
[ADR-0057](adrs/adr-0057-anchor-tracing-test-callsite-interest-rebuilds.md).

### 4.4 Essential Custom Functions

To transform `minijinja` from a general-purpose templating engine into a
powerful build tool, Netsuke must expose a curated set of custom functions to
the template environment. These functions will be implemented in safe Rust,
providing a secure bridge to the underlying system.

- `env(var_name: &str, default: Option<String>) -> Result<String, Error>`: A
  function that reads an environment variable through an injected `EnvReader` —
  an `Arc`'d `Fn(&str) -> Result<String, VarError>` — rather than the process
  environment directly. `manifest::from_str` supplies the process-backed
  `process_env_reader()`, and `manifest::from_str_with_env` lets a caller
  supply its own, so evaluation need not touch the process environment;
  ownership sits with the caller, and `from_str_named` clones the reader into
  the single `env()` registration site. This allows build configurations to be
  influenced by the external environment (e.g., `PATH`, `CC`). It returns an
  error if the variable is undefined and no `default` is provided, or if the
  variable contains invalid UTF-8.
  [ADR-0026](adrs/adr-0026-keep-project-environment-policy-below-the-operator-ceiling.md)
  bounds this port with `manifest::EnvAccessPolicy`, an exact-name allow and
  block policy the operator configures through `env_allow_var` and
  `env_block_var`; the policy is evaluated at the `env()` registration boundary
  before the reader runs, so a denied name never obtains a process value.
  Automatic project discovery quarantines allow entries throughout the selected
  `.netsuke.toml` `extends` chain, while each shared file occurrence retains
  the authority of the root that reached it. Each lookup, including a refusal,
  is counted once on the bounded `netsuke_manifest_env_lookups_total` series.
  The counter is recorded by
  [ADR-0009](adrs/adr-0009-bounded-redacted-telemetry-for-manifest-evaluation.md),
  which carries only the `outcome` label and never the name or its value. A
  `default=` keyword argument supplies the value to use when the variable is
  absent, which keeps `PATH`-style optional configuration out of the manifest's
  control flow; it is accepted only as a string, and a non-string default
  raises the `manifest.env.default_not_string` detail under the
  `[netsuke::jinja::env::args]` code rather than stringifying the value. The
  default is consulted for a *missing* variable only. An undecodable value is
  still an error, because substituting there would hide a host fault the author
  did not ask to tolerate, and a variable the access policy denies is still
  refused, because a default is a fallback for absence and not a bypass. The
  planned manifest-level `env` block in
  [§2.6](#26-planned-recipe-ergonomics-and-execution-feedback) controls the
  environment Netsuke applies when actions run.

- `glob(pattern: &str) -> Result<Vec<String>, Error>`: Expand filesystem
  patterns (e.g., `src/**/*.c`) into a list of matched paths. Results are
  yielded in lexicographic order by the iterator and returned unchanged. A
  match reached through a symbolic link that escapes the pattern's literal
  directory prefix, or that dangles, is skipped; a symlink loop fails the
  expansion. Matching is case-sensitive on all platforms. `glob_with` enforces
  `require_literal_separator = true` internally, so wildcards do not cross path
  separators unless `**` is used. Callers may use `/` or `\\` in patterns;
  these are normalized to the host platform before matching. Results contain
  only files (directories are ignored). On Windows and other platforms where a
  backslash is a separator, result separators are normalized to `/`; on Unix,
  where a backslash is an ordinary filename character, a literal backslash in a
  matched filename is preserved. Each returned path therefore names exactly the
  file that passed the capability metadata check. Leading-dot entries are
  matched by wildcards. Empty results are represented as `[]`. The manifest
  parse boundary supplies the manifest directory or workspace root to
  `glob_paths(pattern, base)` and internal `expand_glob(pattern, base)`:
  relative patterns, including parent-relative ones, resolve from that root and
  retain their pattern-relative spelling after base stripping, while absolute
  patterns remain absolute. With an injected manifest root, this expansion does
  not read or mutate process-global working-directory state.
  `from_str_with_env` passes `manifest_root: None`, so unbased relative
  patterns resolve from the process working directory. Invalid patterns surface
  as `SyntaxError`; filesystem iteration errors surface as `InvalidOperation`,
  matching minijinja error semantics. On Unix, backslash escapes for glob
  metacharacters (`[`, `]`, `{`, `}`, `*`, `?`) are preserved during separator
  normalization. A backslash before `*` or `?` is kept only when the wildcard
  is trailing or followed by an alphanumeric, `_`, or `-`; otherwise it becomes
  a path separator so `config\*.yml` maps to `config/*.yml`. On Windows,
  backslash escapes are not supported. This provides globbing support not
  available in Ninja itself, which does not support globbing.[^3]

  The Rust query returns those UTF-8 paths unchanged. The Jinja `glob()`
  adapter adds the narrower command-safety boundary: it exposes a result only
  when every path is a portable unquoted shell word made from ASCII letters,
  digits, `/`, `:`, full stop, underscore, or hyphen. The boundary covers both
  POSIX shell syntax and PowerShell argument-mode separators: PowerShell cmdlet
  argument parsing treats a bare comma as an array separator, so a comma is not
  admitted even though it is an ordinary filename character. Other matches fail
  manifest loading rather than entering `foreach` variables and potentially
  reaching command or script recipes as executable shell syntax. The adapter
  rejects such paths rather than encoding them: inserting a quoted value would
  need context-aware quoting at every recipe site, so one reject-and-rename
  boundary preserves the single-argument guarantee instead. A Unix filename
  containing a literal backslash reaches this adapter unchanged and is
  rejected, rather than being rewritten into a directory separator that would
  name a different file. Direct Rust callers receive the exact matched filename
  and remain responsible for quoting it. This private adapter predicate is
  owned by manifest templating; graph-path escaping and direct Rust callers
  must retain their existing, context-specific policies.

  The metadata check that filters directories out of the results runs through a
  capability opened at the pattern's literal directory prefix (`src/` for
  `src/**/*.c`) rather than at an ambient root; the match walk itself remains
  the `glob` crate's own, which traverses the filesystem ambiently.
  [ADR-0010](adrs/adr-0010-scope-the-glob-metadata-capability-to-the-literal-prefix.md)
  records this decision; see the
  [developer's guide](developers-guide.md#capability-scope) for the prefix
  computation and symlink-handling rules.
- `python_version(requirement: &str) -> Result<bool, Error>`: An example of a
  domain-specific helper function that demonstrates the extensibility of this
  architecture. This function would execute `python --version` or
  `python3 --version` using `std::process::Command`,[^24] parse the output
  using the `semver` crate,[^4] and compare it against a user-provided SemVer
  requirement string (e.g., `">=3.8"`). This allows for conditional logic in
  the build based on toolchain versions.

### 4.5 Essential Custom Filters

In addition to functions, custom filters provide a concise, pipe-based syntax
for transforming data within templates.

- `| shell_quote`: A filter that takes a string and encodes it as exactly one
  shell word for a named dialect, so the value survives a shell's word
  splitting as a single argument. This is a non-negotiable security feature to
  prevent command injection vulnerabilities; hand-rolled escaping in a manifest
  is where injection lives, and the manifest author is the party least able to
  verify it. It is implemented once, in `src/shell_word.rs`, over the
  `shell-quote` crate's `sh` encoder and a PowerShell single-quoted encoder,
  and both the IR lowering path and this filter delegate there.[^22] The
  dialect is named by a `dialect` keyword argument taking `sh` or `powershell`,
  defaulting to the dialect implied by the active recipe shell;
  [ADR-0041](adrs/adr-0041-canonical-recipe-shell-quoting-surface.md) records
  why the argument exists, why `bash` is refused, and why the default is the
  surface's one unstable axis. The filter is *not* a licence to stop preferring
  structured `exec` recipes, which need no quoting at all: it serves the
  manifests that still need shell syntax. Its output is correct only in
  unquoted argv position, and it does not detect an author interpolating it
  inside a shell's own double quotes, where the quoter's quotes become data.

- `| shell_join`: A filter that accepts a list of arguments and returns one
  shell-safe command fragment, joining each encoded element with exactly one
  space so the shell re-splits it into the original sequence. Every element
  must be a string, and no element is ever dropped — `['']` renders as one
  empty word, which is why `compact` is a separate filter rather than a flag
  here. It does not flatten nested lists. This is for deliberate shell recipes;
  structured `exec` recipes remain preferred when no shell syntax is needed.
  The joined fragment's encoded length is bounded at 1 MiB. The filter
  accumulates into one buffer rather than materializing an encoded copy of
  every member and then the joined string. Before encoding a member it checks a
  lower bound on that member's encoded size, so a member that provably cannot
  fit is rejected without being encoded; the bound is exact for PowerShell,
  whose encoder is fixed-shape. It is only a lower bound for `Sh`, whose suffix
  quoting can emit up to three bytes per input byte, so there the pre-check can
  pass while the encoded member exceeds the ceiling and the post-encode check
  rejects it, truncating the buffer back to the last accepted member. The 1 MiB
  figure bounds the buffer's encoded length, not total heap allocation or the
  buffer's capacity: a rejected `Sh` encoding can transiently grow it to at
  most three times the ceiling plus one, and the `shell-quote` dependency
  additionally copies the one member being encoded into a scratch vector, which
  is bounded by that member and released when the call returns. A host-supplied
  budget does not participate: the ceiling is a fixed property of the filter,
  so the bound holds identically in `help targets` and in build rendering. The
  rendered *text* is a separate question: the query surface fixes the dialect to
  `Sh` so its values do not depend on the host, while build rendering follows
  the selected recipe shell. A manifest that needs the same text from both must
  pass `dialect` explicitly.

- `| compact`: A collection filter that removes `none`, undefined, and empty
  strings while preserving order. It drops nothing else: `0`, `false`, `[]`,
  `{}`, and a whitespace-only string are all retained, which is what
  distinguishes it from MiniJinja's `select`. It supports patterns such as
  constructing `RUSTFLAGS` from an optional user override without handwritten
  shell tests, which is how the two filters above compose with it.

- `| to_path`: A filter that converts a string into a platform-native path
  representation, handling `/` and `\` separators correctly.

- `| parent`: A filter that takes a path string and returns its parent
  directory.

### 4.6 Jinja as the "Logic Layer"

The integration of Jinja is more than a simple convenience for string
substitution. It effectively serves as the **logic layer** for the entire build
system. Traditional `make` provides powerful but often opaque functions like
`$(shell...)` and `$(wildcard...)`. Netsuke achieves and surpasses this
functionality in a much friendlier and safer way.

By implementing complex or potentially unsafe operations (like filesystem
access or command execution) as custom functions in Rust and exposing them as
simple, declarative primitives in the Jinja environment, Netsuke provides a
powerful yet controlled scripting environment. The user can write a clean,
readable template like `sources: {{ glob("src/*.c") }}`, and the complex,
error-prone logic of traversing the filesystem is handled by secure,
well-tested Rust code. This design pattern is the key to providing both power
and safety, fulfilling the core requirement of a system that is friendlier and
more robust than its predecessors.

### 4.7 Template Standard Library

Netsuke bundles a small "standard library" of Jinja helpers. These tests,
filters, and functions are available to every template and give concise access
to common filesystem queries, path manipulations, collection utilities, and
network operations.

The standard-library registration boundary installs one MiniJinja value
formatter for all helpers. Boolean results interpolated into string fields
retain the historical lowercase `true`/`false` spelling; every non-Boolean
value continues through MiniJinja's `escape_formatter`. This formatter is owned
by standard-library registration and is reused across calls, so helpers must
not introduce per-helper or per-call formatter variants.

#### File-system tests

| Test                                                  | True when the operand…                                         |
| ----------------------------------------------------- | -------------------------------------------------------------- |
| `dir` / `file` / `symlink`                            | …is that object type                                           |
| `pipe` / `block_device` / `char_device` *(Unix-only)* | …is that object type                                           |
| `device` (legacy, Unix-only)                          | …is a block or character device                                |
| `present`                                             | …exists (any type)                                             |
| `owned`                                               | …is owned by the current UID                                   |
| `readable` / `writable` / `executable`                | …has the corresponding permission bit for current user         |
| `empty`                                               | …has size 0 bytes                                              |
| `older_than(value)`                                   | …has `mtime` < given value (seconds, `timedelta`, or file)     |
| `newer_than(value)`                                   | …has `mtime` > given value                                     |
| `contains(substr)`                                    | …file’s text contains **substr**                               |
| `matches(regex)`                                      | …file’s text matches **regex**                                 |
| `type(kind)`                                          | …is of the file-type string supplied (`"file"`, `"dir"`, etc.) |

The `dir`, `file`, and `symlink` tests use `cap_std`'s UTF-8-capable
[`Dir::symlink_metadata`][cap-symlink] with `camino` paths to inspect the
operand's [`FileType`][filetype]. Because this lookup does not follow links,
`symlink` tests never report a file or directory for the same path. On Unix the
`pipe`, `block_device`, `char_device`, and legacy `device` tests also probe the
metadata. On non-Unix targets these predicates are stubbed to always return
`false` so templates remain portable. Missing paths evaluate to `false`, while
I/O errors raise a template error.

[cap-symlink]:
https://docs.rs/cap-std/latest/cap_std/fs_utf8/struct.Dir.html#method.symlink_metadata

[filetype]: https://doc.rust-lang.org/std/fs/struct.FileType.html

#### Path & file filters

| Filter                                     | Purpose                                                            |
| ------------------------------------------ | ------------------------------------------------------------------ |
| `basename`                                 | Return last path component                                         |
| `dirname`                                  | Return parent directory                                            |
| `with_suffix(suffix, n=1, sep='.')`        | Replace last `n` dotted suffix components (`foo.tar.gz → foo.zip`) |
| `relative_to(root)`                        | Make path relative to **root**                                     |
| `realpath`                                 | Resolve symlinks to canonical path                                 |
| `commonpath(other)`                        | Longest common prefix with **other**                               |
| `expanduser`                               | Expand leading `~`                                                 |
| `size`                                     | File size in bytes                                                 |
| `contents(encoding='utf-8')`               | File content as text                                               |
| `linecount`                                | Number of text lines                                               |
| `head(n=10)` / `tail(n=10)`                | First / last *n* lines                                             |
| `mtime` / `ctime`                          | Return timestamp (`datetime`)                                      |
| `age(unit='s')`                            | Seconds (or `m`, `h`, `d`) since `mtime`                           |
| `date(fmt='%Y-%m-%d')`                     | Format `mtime`/`ctime`                                             |
| `owner` / `group`                          | User / group name                                                  |
| `stat`                                     | Full `os.stat()` result as dict                                    |
| `hash(alg='sha256')`                       | Hex digest of file (`md5`, `sha1`, …)                              |
| `digest(n=8, alg='sha256')`                | Truncated digest (e.g. build ID)                                   |
| `base64` / `hex`                           | Encode bytes or string                                             |
| `slugify`                                  | Make filename-safe slug                                            |
| `snake_case` / `camel_case` / `kebab-case` | Rename helpers                                                     |

All built-in filters use `snake_case`. The `camel_case` helper is provided in
place of `camelCase` so naming remains consistent with `snake_case` and
`kebab-case`.

Implementation notes:

- The four file-reading filters (`contents`, `linecount`, `hash`, and
  `digest`) open only through the workspace capability configured on
  `StdlibConfig`; they never fall back to ambient authority or to the process
  working directory. `ReadingRoot` in `src/stdlib/path/reading_root/mod.rs`
  resolves each request first: a relative path is read beneath the workspace
  root, an absolute path is accepted only when it lies lexically beneath that
  root's recorded spelling, and a request that begins by climbing above the
  root is refused. Every other `..` is kept, so the capability open gives it
  the filesystem's own meaning rather than a lexical fold: `alias/../file`
  resolves against whatever directory `alias` names, and `missing/../file`
  fails on a platform that resolves `..` after looking the preceding component
  up. The same open rejects a link in an intermediate component that leaves the
  workspace. Other filters that touch the file system still use ambient
  authority, so callers must ensure that templates granted access to the stdlib
  are trusted.
- `realpath` canonicalizes the parent directory before joining the resolved
  entry so results are absolute and symlink-free.
- `contents` and `linecount` currently support UTF-8 input; other encodings are
  rejected with an explicit error. `contents` streams through the workspace
  capability, never the ambient file system.
- `hash` and `digest` accept `sha256` (default) and `sha512`. Legacy
  algorithms `sha1` and `md5` are cryptographically broken and are disabled by
  default; enabling them requires the `legacy-digests` Cargo feature and should
  only be done for compatibility with existing ecosystems.
- `expanduser` mirrors shell semantics by inspecting `HOME`, `USERPROFILE`,
  and on Windows the `HOMEDRIVE`/`HOMEPATH` or `HOMESHARE` fallbacks.
  Platform-specific forms such as `~user` remain unsupported.
- The sole process-environment read for home resolution lives at the
  registration boundary: `register_expanduser` in `stdlib::path::filters`
  captures a process-backed reader closure once and injects it into the pure
  resolution ladders in `path_utils`. Those ladders never touch the ambient
  environment directly; they only consult whatever reader they are given. Tests
  supply their own readers, exercising the ladders without reaching the process
  environment.
- `with_suffix` removes dotted suffix segments (default `n = 1`) before
  appending the provided suffix.
- `contents`, `linecount`, `hash`, and `digest` share one read boundary, so
  this policy is enforced once rather than re-implemented per filter.
  `ReadingRoot` in `src/stdlib/path/reading_root/mod.rs` owns path resolution
  and the parent-directory capability open; `FileReadLimits` and
  `open_file_checked` in `src/stdlib/path/fs_utils.rs` then decide what may be
  opened; `BoundedRead` and `read_bounded_chunk` in
  `src/stdlib/path/bounded_read/mod.rs` stream the bytes and charge the budget
  as they arrive, so no buffer grows with the length of a line. The charge goes
  through the crate-private `charge_bytes` helper in
  `src/stdlib/resource_bounds/bytes.rs`: a checked addition that refuses both a
  sum above the inclusive limit and a `u64` overflow, with no saturating
  arithmetic. The read window asks for at most one byte past the remaining
  budget; when that sum cannot be represented, the full buffer is the safe cap
  and the charge still enforces the limit. `linecount` validates each admitted
  chunk through `StrictUtf8Decoder` in
  `src/stdlib/path/bounded_read/strict_utf8.rs`, a private adapter over
  `encoding_rs`'s no-replacement streaming UTF-8 decoder that writes decoded
  characters into a fixed scratch buffer and retains only one split scalar. See
  the [developer's guide](developers-guide.md#file-reading-filter-boundary).
- The configured ceiling is `DEFAULT_FILE_MAX_READ_BYTES` (8 MiB) in
  `src/stdlib/config_types.rs`, stored as `FileConfig::max_read_bytes` and set
  through `StdlibConfig::with_file_max_read_bytes`; a zero budget is rejected
  with the `stdlib.config.file_read_limit_positive` diagnostic and the ceiling
  is propagated into filter registration. See
  [Configure file reading limits](users-guide.md#configure-file-reading-limits)
  for operator-facing guidance.
- A per-call `max_bytes` may only narrow that ceiling: a call asking for more
  is clamped to the ceiling, never granted a larger read. `follow_symlinks`
  defaults to `false`, so the final path component is opened without following
  symlinks unless the call opts in.
- On Unix the open carries `O_NONBLOCK` unconditionally, so a FIFO or device
  cannot wedge the render worker inside `open` under either symlink policy;
  `O_NOFOLLOW` is added only by the default policy, which refuses a symlink
  final component. Blocking mode is restored once the opened object is
  confirmed to be a regular file, and the regular-file check runs on the opened
  handle, so special files are rejected without a check-then-open window.
- The Unix refusal is set in two places, and both are required. The
  `open_file_checked` builder also calls `OpenOptionsFollowExt::follow` with
  `FollowSymlinks::No` whenever `follow_symlinks` is false, because cap-std has
  two resolution paths. Linux normally resolves the whole path in `openat2`,
  where the kernel's `O_NOFOLLOW` bit is decisive. macOS, Linux before 5.6, and
  any host whose security policy refuses `openat2` make cap-std's manual
  resolver walk one component at a time, and that resolver dereferences the
  final component from the logical `FollowSymlinks` policy rather than from the
  raw flag bits. Setting only the flag left the policy at its `Yes` default, so
  the manual resolver read the link target despite `follow_symlinks=false`
  (issue #1009). The logical policy is platform-neutral, so the same builder
  states it on Windows too, where the open flags are separate.
- On Windows the default policy asks the open itself not to traverse a reparse
  point and then refuses the opened handle when it carries
  `FILE_ATTRIBUTE_REPARSE_POINT`; that refuses symlinks, junctions, volume
  mount points, and every other tag alike, because the test is on the attribute
  bit rather than on the tag value. The judgement and the read share one
  handle. See
  [ADR-0032](adrs/adr-0032-validate-the-windows-final-component-through-a-same-handle-reparse-point-open.md).
- A request outside the workspace fails with
  `stdlib.path.contents.outside_workspace`, which quotes the requested path and
  names the boundary. Lexical escapes and capability escapes produce this one
  diagnostic, so the message never varies with whether a link or a `..`
  component caused the refusal. The refusal happens before the file is opened,
  so it cannot disclose contents.
- An over-budget read fails with `stdlib.path.contents.file_too_large`, which
  quotes the path and the byte limit. An opened object that is not a regular
  file (a FIFO, a device, or a Windows reparse point refused on the opened
  handle) fails with `stdlib.path.contents.not_regular_file`, which quotes the
  path alone. A Unix symlink refused by `O_NOFOLLOW`, or by the logical
  no-follow policy on the manual resolver, surfaces as the mapped open error
  for the action (the `stdlib.path.io.failed` family) instead of the
  regular-file diagnostic, because the refusal happens while opening.
  `linecount` validates UTF-8 incrementally as it counts, so a file that is not
  text is rejected rather than silently counted as opaque bytes. Validation
  runs on each chunk the budget admitted, so malformed bytes in an earlier
  chunk are reported before a later over-limit read, while a read that would
  itself exceed the budget is rejected without being validated. A leading UTF-8
  byte-order mark is content, a sequence still incomplete at end of file is
  rejected, and a decoder that cannot make progress raises the path-bearing
  `stdlib.path.contents.utf8_decoder_stalled` diagnostic.
- Each of the four filter closures records its call through
  `src/stdlib/path/read_telemetry/mod.rs`: one sample of the bounded counter
  `netsuke_stdlib_file_read_total`, labelled `filter` (`contents`, `linecount`,
  `hash`, or `digest`) and `outcome` (`ok` or `rejected`), plus a
  `stdlib.file_read.read` debug event carrying the same two facts with the
  effective limit and symlink policy. The rejection category is deliberately
  not a label — it is the localized diagnostic the caller already receives —
  and paths and file contents are never recorded, so the series stay bounded
  and safe to export.

#### Executable discovery filter (`which`)

Netsuke ships a cross-platform `which` filter that deterministically resolves
executables inside the MiniJinja environment without breaking the static graph
or purity guarantees of Stages 3 and 4. The filter follows the data-first
template discipline: it is used from string values and keeps all structural
logic in Rust.

- **Usage:** `{{ "gcc" | which(all=false, canonical=false, fresh=false,
  cwd_mode="auto") }}`
- **Alias:** A helper function `which(name, **kwargs)` mirrors the filter so
  manifests can call it directly where piping would be unwieldy.
- **Returns:** A string path when `all` is `false`, or a list of candidate
  paths ordered by `PATH` precedence when `all` is `true`.

The filter accepts four keyword arguments:

- `all` *(bool, default `false`)* — emit every match, similar to `which -a`.
- `canonical` *(bool, default `false`)* — resolve symlinks through a
  capability-bearing `cap_std::fs::Dir` handle after discovery, deduplicating
  on canonical paths while preserving discovery order.
- `fresh` *(bool, default `false`)* — bypass the per-process cache for this
  lookup without flushing previous entries.
- `cwd_mode` *("auto" | "always" | "never" | "workspace-recursive", default
  `"auto"`)* — select the flat and recursive executable search domains.

Semantics honour platform conventions while enforcing predictable behaviour:

- `auto` searches only directories named by a non-empty `PATH`, including empty
  components within it; an empty or unset `PATH` produces no flat directories.
  `always` prepends only the workspace root/current directory, and `never`
  excludes it. Neither mode recursively walks the workspace.
- `workspace-recursive` performs the same flat pass as `auto` and, only after
  a miss, recursively discovers a matching executable below the workspace root.
  This crosses from trusted manifest text into checkout-controlled files, so
  manifests must opt in deliberately.
- On POSIX, names containing `/` skip `PATH` traversal and are validated
  directly. Executability requires a regular file with at least one execute
  bit. Empty `PATH` segments (leading, trailing, or `::`) map to the working
  directory when `cwd_mode` is `"auto"` or `"workspace-recursive"` and PATH
  itself is non-empty.
- On Windows, the lookup respects `PATHEXT` when the command lacks an
  extension. Comparisons are case-insensitive, results normalize both slash
  styles, and `cwd_mode="auto"` defaults to skipping the working directory to
  avoid the platform’s surprise "search CWD first" rule. Opting in via
  `"always"` restores only the flat current-directory search.
- Canonicalization happens after discovery and only when requested so that
  manifests can balance reproducibility against host-specific absolute paths.

The resolver reads `PATH` and `PATHEXT` through an injected `mockable::Env`
provider rather than straight from the process. `EnvSnapshot::capture` is the
production entry point and binds `mockable::DefaultEnv`; `capture_with_env`
takes the provider explicitly so tests drive a whole capture with a `MockEnv`;
and `capture_with_pathext` additionally shadows `PATHEXT`. That last helper is
defined on every platform — off Windows the override is accepted and discarded,
because nothing there consults the extension list — so the resolver keeps a
single capture entry point instead of forking on the target.

Both overrides arrive as configuration rather than as ambient state.
`StdlibConfig::with_path_override` and `StdlibConfig::with_pathext_override`
are copied into `WhichConfig`, which `WhichResolver::new` consumes whole; the
resolver takes the configuration rather than its individual fields so that
adding a further environment seam does not lengthen the constructor again.
Pinning both is what allows a behavioural test to drive `which` and
`command_available` over a temporary directory with a chosen extension list
without mutating the process environment.

The resolver keeps a small LRU cache keyed by the command, a fingerprint of
`PATH`/`PATHEXT`, the working directory, the captured `NETSUKE_WHICH_WORKSPACE`
state, and the cache-relevant options (`all`, `canonical`, `cwd_mode`).
Including the workspace switch keeps a fallback hit cached while the search was
enabled from answering a resolution made with it disabled. Entries are
validated once at insertion; cache reads no longer re-probe executability,
keeping the hot path lean. Because `fresh` only controls bypass behaviour, it
is stripped from the cache key so fresh lookups still repopulate the cache for
subsequent calls. The fingerprint means environment changes invalidate keys
without cloning large strings, and the helper remains pure because all inputs
still derive from the manifest, the stdlib configuration, or the captured
environment. Callers can request a bypass with `fresh=true` when they need to
observe recent toolchain changes during a long session.

Cache capacity defaults to 64 entries, covering typical PATH sizes without
overcommitting memory, and can be tuned via
`StdlibConfig::with_which_cache_capacity` for hosts with unusually large or
tiny search paths. Zero is rejected to keep the cache usable.

Resolver telemetry is bounded. `netsuke_stdlib_which_cache_total` and
`netsuke_stdlib_which_resolution_total` both carry a `cwd_mode` label from the
closed set `auto`, `always`, `never`, and `workspace_recursive`. The label
records the requested search policy, not the domain that produced a result; it
is derived from the options before the lookup runs, so it does not indicate
whether a recursive workspace lookup ran or produced the result. `cwd_mode` is
the telemetry spelling, so the recursive mode is `workspace_recursive` there
while the template value keeps its hyphen as `workspace-recursive`. The cache
counter carries `hit`, `miss`, or `bypass`, and the resolution counter `found`,
`not_found`, or `error`, with a bounded `category` added only on failure. No
command name, path, workspace name, or `PATH`/`PATHEXT` value is recorded.

Errors follow the design’s actionable diagnostic model. Missing executables
raise `netsuke::jinja::which::not_found` with context on how many `PATH`
entries were inspected, a shortened preview of the path list, and a hint to use
`cwd_mode="workspace-recursive"` when an explicit workspace-tree search is
appropriate. Invalid arguments surface as `netsuke::jinja::which::args`.

#### Executable Availability Predicate

Netsuke also exposes a boolean executable probe for conditional manifest
generation:

- **Usage:** `{{ command_available("cargo-nextest", fresh=false,
  cwd_mode="auto") }}`
- **Returns:** `true` when the command resolver finds at least one executable,
  and `false` when the command is absent.
- **Errors:** Invalid arguments still surface as
  `netsuke::jinja::which::args`; command absence is not an error.

`command_available` reuses the `which` resolver and cache so manifests can
write complementary manifest-time branches without forcing authors through the
impure `shell()` filter. It is intended for `when` clauses such as selecting a
`cargo-nextest` action when `cargo-nextest` is installed and a legacy
`cargo test` action otherwise.

The resolver returns an internal typed result that separates absence from
misuse and infrastructure failure. The MiniJinja registration boundary maps
that result in two ways: `which` converts every resolver error into the existing
`minijinja::Error` diagnostics, while `command_available` converts only search
misses and direct-path misses to `false`. Argument, canonicalization,
workspace, and current-directory failures still become errors. This keeps
absence detection in the resolver port and prevents manifest, AST, IR, Ninja,
or CLI layers from matching user-visible diagnostic text.

| Kwarg       | Default | Resolver effect                                                                                                 |
| ----------- | ------- | --------------------------------------------------------------------------------------------------------------- |
| `all`       | `false` | Collects every match for `which`; accepted by the predicate but the bool only records whether any match exists. |
| `canonical` | `false` | Canonicalizes and de-duplicates matches before returning them.                                                  |
| `fresh`     | `false` | Bypasses the cache for this lookup and stores the refreshed result.                                             |
| `cwd_mode`  | `auto`  | Selects `auto`, `always`, `never`, or explicitly opt-in `workspace-recursive` search.                           |

Only `cwd_mode="workspace-recursive"` may use the bounded workspace search
described below, after its flat `PATH` pass misses. If that search cannot find
a match, the predicate returns `false`; the analogous `which` call raises
`netsuke::jinja::which::not_found`. The no-place-to-search case is
intentionally treated as absence for the predicate, matching the `-NOTFOUND`/
`.found()` contracts used by comparable build systems. ADR-0005 records this
typed-result boundary and absence policy.

Unit tests cover POSIX and Windows specifics, canonical deduplication, cache
reuse, and list-all semantics. Behavioural MiniJinja fixtures exercise the
filter in Stage 3/4 renders to prove determinism across repeated invocations
with identical environments.

Explicit workspace-recursive traversals are bounded to a depth of six, skip
heavy directories such as `.git`, `target`, `node_modules`, `dist`, and
`build`, and honour the `NETSUKE_WHICH_WORKSPACE` environment variable (set to
`0`/`false`/ `off` to disable) to avoid surprising latency on large trees.

Sequence of the resolver when falling back to the workspace:

```mermaid
sequenceDiagram
    participant "Caller" as "Caller"
    participant "WhichResolver" as "WhichResolver"
    participant "EnvSnapshot" as "EnvSnapshot"
    participant "Lookup" as "lookup() in lookup.rs"
    participant "HandleMiss" as "handle_miss()"
    participant "SearchWorkspace" as "search_workspace()"

    "Caller"->>"WhichResolver": "resolve(command, options)"
    "WhichResolver"->>"EnvSnapshot": "capture_with_pathext(cwd_override, path_override, pathext_override)"
    "EnvSnapshot"-->>"WhichResolver": "EnvSnapshot { cwd, raw_path, raw_pathext }"
    "WhichResolver"->>"Lookup": "lookup(env, command, options)"
    "Lookup"->>"Lookup": "search PATH directories for matches"
    alt "matches found"
        "Lookup"-->>"WhichResolver": "Vec<Utf8PathBuf> (maybe canonicalized)"
        "WhichResolver"-->>"Caller": "Ok(matches)"
    else "no matches in PATH"
        "Lookup"->>"HandleMiss": "handle_miss(env, command, options, dirs)"
        alt "cwd_mode == 'WorkspaceRecursive'"
            "HandleMiss"->>"SearchWorkspace": "search_workspace(env.cwd, command, options.all, skip_dirs)"
            "SearchWorkspace"->>"SearchWorkspace": "walk workspace with 'WalkDir' and filter executables"
            "SearchWorkspace"-->>"HandleMiss": "discovered paths (possibly empty)"
            alt "discovered not empty"
                alt "options.canonical is true"
                    "HandleMiss"->>"HandleMiss": "canonicalize(discovered)"
                    "HandleMiss"-->>"Lookup": "canonical paths"
                else "options.canonical is false"
                    "HandleMiss"-->>"Lookup": "discovered paths"
                end
                "Lookup"-->>"WhichResolver": "Vec<Utf8PathBuf> from workspace"
                "WhichResolver"-->>"Caller": "Ok(matches)"
            else "discovered empty"
                "HandleMiss"-->>"Lookup": "Error(not_found_error)"
                "Lookup"-->>"WhichResolver": "Error"
                "WhichResolver"-->>"Caller": "Err(not_found)"
            end
        else "other cwd_mode"
            "HandleMiss"-->>"Lookup": "Error(not_found_error)"
            "Lookup"-->>"WhichResolver": "Error"
            "WhichResolver"-->>"Caller": "Err(not_found)"
        end
    end
```

Figure: `cwd_mode` selects a flat PATH or current-directory search, while only
`workspace-recursive` performs a bounded workspace walk after a PATH miss.

```mermaid
flowchart TD
    accTitle: Executable discovery by cwd_mode
    accDescr {
        Auto searches PATH only; always prepends the workspace root;
        never excludes empty PATH entries; and workspace-recursive searches
        PATH before a bounded recursive workspace search after a miss.
    }
    A["which or command_available"] --> B{"cwd_mode"}
    B -->|auto| C["Search PATH only"]
    B -->|always| D["Search workspace root, then PATH"]
    B -->|never| E["Search non-empty PATH entries"]
    B -->|workspace-recursive| F["Search PATH first"]
    F --> G{"PATH miss?"}
    G -->|yes| H["search_workspace"]
    G -->|no| I["Return PATH match"]
    C --> J["Missing command remains absent"]
    D --> J
    E --> J
    H --> K["Return bounded workspace match or not_found"]
```

Workspace traversal honours a configurable skip list to avoid expensive scans
of tool caches and IDE metadata. The default skips `.git`, `target`,
`node_modules`, `.idea`, and `.vscode`, and callers can replace the list via
`StdlibConfig::with_workspace_skip_dirs`. Entries are normalized
case-insensitively on Windows so users can pass either casing without surprises.

Structural view of the which module and configuration wiring:

```mermaid
classDiagram
    class StdlibConfig {
        +workspace_root_path() -> OptionalPath
        +workspace_skip_dirs() -> StringList
        +which_cache_capacity() -> NonZeroUsize
        +with_path_override(path: OsString) -> StdlibConfig
        +with_pathext_override(pathext: OsString) -> StdlibConfig
    }

    class Environment {
        +register_with_config(config: StdlibConfig)
    }

    class WhichModule {
        +register(env: Environment, config: WhichConfig)
    }

    class WhichResolver {
        -cache: LruCache
        -cwd_override: OptionalPath
        -path_override: OptionalOsString
        -pathext_override: OptionalOsString
        -workspace_skips: WorkspaceSkipList
        +new(config: WhichConfig) -> WhichResolver
        +resolve(command: String, options: WhichOptions) -> Result
    }

    class EnvSnapshot {
        +cwd: Utf8PathBuf
        +raw_path: OptionalString
        +raw_pathext: OptionalOsString
        +capture(cwd: OptionalPath, path: OptionalOsStr) -> Result
        +capture_with_env(cwd: OptionalPath, path: OptionalOsStr, env: Env) -> Result
        +capture_with_pathext(cwd: OptionalPath, path: OptionalOsStr, pathext: OptionalOsStr) -> Result
    }

    class Env {
        <<interface>>
        +os_string(key: String) -> OptionalOsString
        +raw(key: String) -> Result
    }

    class DefaultEnv {
        +os_string(key: String) -> OptionalOsString
    }

    class WhichOptions {
        +cwd_mode: CwdMode
        +canonical: bool
        +all: bool
        +fresh: bool
    }

    class WhichConfig {
        +cwd_override: OptionalPath
        +path_override: OptionalOsString
        +pathext_override: OptionalOsString
        +new(cwd: OptionalPath, path: OptionalOsString, skips: WorkspaceSkipList, capacity: NonZeroUsize) -> WhichConfig
        +with_pathext_override(pathext: OptionalOsString) -> WhichConfig
    }

    class WorkspaceSkipList {
        +default() -> WorkspaceSkipList
        +from_names(names: StringList) -> WorkspaceSkipList
    }

    class CwdMode {
        <<enumeration>>
        +Auto
        +Always
        +Never
        +WorkspaceRecursive
    }

    Environment --> StdlibConfig : uses
    Environment --> WhichModule : calls register
    StdlibConfig --> WhichConfig : copies PATH and PATHEXT overrides
    StdlibConfig --> WhichModule : provides workspace_root_path, skip dirs, cache capacity
    WhichModule --> WhichResolver : constructs via new(config)
    WhichResolver --> EnvSnapshot : calls capture_with_pathext(cwd, path, pathext)
    EnvSnapshot --> Env : reads PATH and PATHEXT through the provider
    DefaultEnv ..|> Env : production adapter bound by capture
    WhichResolver --> WhichOptions : reads lookup options
    WhichResolver --> WorkspaceSkipList : reads traversal filters
    WhichOptions --> CwdMode : uses cwd_mode
```

### Cucumber execution flow

```mermaid
sequenceDiagram
    actor "Developer" as "Developer"
    participant "TestRunner" as "Rust test binary"
    participant "CliWorld" as "CliWorld"
    participant "Cucumber" as "Cucumber runner"
    participant "FS" as "Feature files under 'tests/features'"

    "Developer"->>"TestRunner": "run 'cargo test' (including cucumber tests)"
    "TestRunner"->>"CliWorld": "create world instance"
    "CliWorld"->>"CliWorld": "configure via 'cucumber()'"
    "CliWorld"->>"Cucumber": "builder with 'max_concurrent_scenarios(1)'"
    "Cucumber"->>"FS": "discover '.feature' files in 'tests/features'"
    "Cucumber"->>"CliWorld": "execute scenarios sequentially (max 1)"
    "CliWorld"-->>"Cucumber": "scenario results (stdout, stderr, exit codes)"
    "Cucumber"-->>"TestRunner": "aggregate results and 'run_and_exit'"
    "TestRunner"-->>"Developer": "process exit code and output with improved diagnostics"
```

Figure: Which resolver control flow with cache lookups and workspace fallback.

```mermaid
sequenceDiagram
    participant Caller
    participant WhichResolver
    participant Cache
    participant EnvSnapshot
    participant Env as "mockable::Env (DefaultEnv in production)"
    participant Lookup
    participant Workspace

    Caller->>WhichResolver: resolve(command, options)
    activate WhichResolver

    WhichResolver->>EnvSnapshot: capture_with_pathext(cwd_override, path_override, pathext_override)
    activate EnvSnapshot
    EnvSnapshot->>Env: os_string("PATH"), os_string("PATHEXT")
    Env-->>EnvSnapshot: values (overrides shadow the provider)
    EnvSnapshot-->>WhichResolver: env snapshot
    deactivate EnvSnapshot

    WhichResolver->>Cache: compute key (command, fingerprint, cwd, options)

    alt cache hit (unless fresh=true)
        Cache-->>WhichResolver: cached matches
    else cache miss or fresh
        WhichResolver->>Lookup: lookup(command, env, options)
        activate Lookup

        alt direct path
            Lookup->>Lookup: resolve_direct(command, env, options)
        else PATH search
            Lookup->>Lookup: iterate resolved_dirs, collect candidates
        end

        alt found
            Lookup-->>WhichResolver: matches
        else not found in PATH
            Lookup->>Workspace: fallback search (if enabled)
            activate Workspace
            Workspace-->>Lookup: candidates from workspace
            deactivate Workspace
            Lookup-->>WhichResolver: matches or not_found error
        end
        deactivate Lookup

        WhichResolver->>Cache: store(key, matches)
    end

    WhichResolver-->>Caller: Result<Vec<Utf8PathBuf>, Error>
    deactivate WhichResolver
```

#### Generic collection filters

| Filter                            | Purpose                                    |
| --------------------------------- | ------------------------------------------ |
| `uniq`                            | De-duplicate list (preserve order)         |
| `flatten`                         | Deep flatten of arbitrarily nested lists   |
| `group_by(attr)`                  | Dict keyed on `attr` of list items         |
| `zip(other)`                      | Pairwise tuples of two lists               |
| `version_compare(other, op='>=')` | SemVer comparison (`'<'`, `'<=', '==', …`) |

Implementation notes for collection filters:

- `uniq` stores values in an `IndexSet` so duplicates are removed with `O(n)`
  complexity while preserving the original order according to MiniJinja's
  equality semantics.
- `uniq` is unchanged by the canonical value work: it still stores values in an
  `IndexSet` and still compares them through MiniJinja's own equality. The
  canonical key and equality relation below is a separate foundation that
  standard-library helpers may adopt, and no existing filter was migrated to it.
- `uniq` and `group_by` validate each candidate key with the bounded walk in
  `src/stdlib/collections/key/` before a native hash table sees it. The walk
  mirrors `MiniJinja`'s pair enumeration, charges every occurrence (including
  repeated shared descendants, map keys and values, and synthetic sequence
  indices), string and byte payload lengths, and depth, and refuses beyond
  100,000 occurrences, depth 128, or 8 MiB per call. A value the engine marks
  invalid is refused before hashing. A grouped-result lookup uses a fresh
  budget under the same limits and returns no match on refusal. `GroupedValues`
  stores each group as a sequence `Value` and enumerates key/value pairs
  directly, so hashing the result does not re-hash its keys through `get_value`.
- `flatten` recurses through nested sequences and iterables; scalars raise an
  `InvalidOperation` error to avoid silently iterating over strings or other
  unintended inputs.
- `flatten` carries one traversal allowance, owned by
  `src/stdlib/collections/flatten/mod.rs` as `FlattenLimits` and
  `FlattenBudget`. The traversal charges every yielded item (containers
  included) as a visit, every retained leaf, and the depth of each item, and it
  checks each ceiling before descending or appending. The defaults are
  1,000,000 visits, 100,000 retained leaves, and a nesting depth of 128. A
  breach is a localized `InvalidOperation` error naming the ceiling.
- `collections::register_filters` creates one `FlattenBudget` and the registered
  filter captures it, so the visit and leaf ceilings are **shared by every call
  on that environment**, not per call. An environment is built once per
  manifest load, which matches the scope `ManifestBudget` uses, so a template
  loop cannot multiply the native work by its iteration count. Depth is checked
  per traversal. The budget is a value captured by the filter closure: it is
  neither global process state nor object-identity tracking, and a fresh
  environment starts a fresh budget.
- The allowance sits outside `ManifestBudgetLimits` deliberately.
  [ADR-0050](adrs/adr-0050-bound-manifest-template-evaluation.md) bounds
  engine-observable work: fuel, rendered output, accounted source, and
  expansion entries. MiniJinja fuel counts engine instructions and does not
  meter the native loop inside a filter, while the budget types contain only
  accounting data with adapter-owned diagnostics. `FlattenBudget` is a fixed
  traversal-safety bound with no operator surface, so it belongs to the filter
  that owns the traversal. The visit ceiling equals `DEFAULT_EVALUATION_FUEL`,
  so all native filter calls on one environment cannot outvisit the engine's
  default instruction allowance for a whole evaluation.
- The filter's private `admit_unit` checks one visit or leaf against its
  inclusive ceiling on each atomic update attempt. Overflow and refusal leave
  that counter unchanged. A refused leaf still costs the visit already made.
  The Loom test shares this decision with production and models two contenders
  for one unit. It does not model traversal or byte accounting.
- The budget detects a shared or self-nesting graph by counting visits and
  depth rather than by recognizing a cycle. The public MiniJinja API exposes no
  stable identity for a host object, so there is no descendant identity to
  compare.
- Full manifest rendering, discovery, and the manifest-query surface all
  register collection filters through `collections::register_filters`, so they
  apply the same allowance; no second registration path exists.
- `group_by` returns an insertion-order-preserving mapping keyed by the
  original value so lookups via attribute names and bracket syntax remain in
  sync. Empty attribute names and items without the attribute surface an
  `InvalidOperation` error so templates fail loudly rather than mis-grouping
  data.

#### Network & command functions / filters

| Name                                    | Kind         | Purpose                                                          |
| --------------------------------------- | ------------ | ---------------------------------------------------------------- |
| `fetch(url, cache=False)`               | **function** | Retrieve URL, return content (str/bytes)                         |
| `http_head(url)`                        | function     | Return headers dict                                              |
| `download(url, dest)`                   | function     | Idempotent file download (returns **dest**)                      |
| `shell(cmd)`                            | **filter**   | Pipe value to arbitrary shell command; marks template **impure** |
| `grep`, `sed`, `awk`, `cut`, `wc`, `tr` | filters      | Canonical wrappers implemented via `shell()` for convenience     |

Using `shell()` marks the template as *impure* and disables caching of the
rendered YAML between Stage 2 and Stage 3. This avoids accidental reuse of
results that depend on external commands.

Implementation details:

- `fetch` issues HTTP requests through the `ureq` client. When caching is
  enabled a SHA-256 digest of the URL becomes the cache key and responses are
  written beneath `.netsuke/fetch` inside the workspace. Directories are opened
  via capability-restricted handles from `StdlibConfig`. Templates can no
  longer override the cache path, ensuring caches remain bounded by the
  workspace. Remote fetches and cache writes mark the stdlib state as impure so
  callers can discard memoized renders, while cache hits remain pure and
  preserve memoized renders.
- `fetch` enforces a configurable response limit (default 8 MiB) and streams
  cached downloads directly to disk. The limit counts bytes and is inclusive:
  an empty body and a body exactly at the limit are accepted, one byte more is
  refused, and every positive `u64`, including `u64::MAX`, is valid. Exceeding
  the budget aborts the request with an error that quotes the configured byte
  cap so template authors can adjust their expectations. Each chunk is charged
  through the shared checked `charge_bytes` helper in
  `src/stdlib/resource_bounds/bytes.rs` before it is appended or written, and a
  `u64` overflow is the same refusal as passing the cap, so the accounting
  never saturates or wraps and a refused chunk never becomes accepted
  truncation. Cache reads reuse the same guard, preventing stale oversized
  entries from leaking unbounded data back into the renderer. A cache read caps
  its bytes with `take(limit)` and, when that cap is reached, probes the
  underlying handle for exactly one byte, so reaching the cap is not treated as
  end of file. Metadata is inspected first, and growth observed during the read
  is refused. Cache reads are not snapshots; an entry can change between the
  metadata inspection and the read.
- `fetch` validates URLs against a policy that allows only `https://` by
  default. Operators can expand the allowlist with
  `--fetch-allow-scheme <SCHEME>`, declare explicit host allowlists via
  `--fetch-allow-host <HOST>` and `--fetch-default-deny`, and block individual
  hosts through `--fetch-block-host <HOST>`. Rejecting the caller-supplied URL
  aborts before any network call and leaves the template marked pure. Redirect
  handling applies the same policy before every outbound hop. A redirect target
  that fails policy is therefore rejected only after the initial hop has been
  dispatched, which already marks the template impure. The decision, including
  bounded redirect handling and cache identity, is recorded in
  [ADR-0023](adrs/adr-0023-revalidate-every-fetch-redirect.md).

For screen readers: `fetch` dispatches the current hop until it receives a
non-redirect response. For a redirect, the adapter resolves the `Location`
header and rejects a missing or invalid location before the chain sees a
target. The chain then applies four checks in order: the five-hop limit,
cross-origin credential removal, the loop check, and policy evaluation. A
target that fails any check is rejected; only one that passes all four becomes
the next current hop. The header parse is the adapter's, not the chain's: a
`Location` header is an HTTP response fact, so the chain receives only an
already-resolved target.
[ADR-0023](adrs/adr-0023-revalidate-every-fetch-redirect.md) records the
boundary and its addendum.

```mermaid
stateDiagram-v2
    [*] --> CurrentHop
    CurrentHop --> FinalResponse: non-redirect response
    CurrentHop --> ResolveLocation: redirect response
    ResolveLocation --> Reject: missing or invalid Location
    ResolveLocation --> CheckHopLimit: resolved target
    CheckHopLimit --> Reject: five-hop limit reached
    CheckHopLimit --> RemoveCredentials: within the limit
    RemoveCredentials --> Reject: credentials not removable
    RemoveCredentials --> CheckLoop: credentials removed or same-origin
    CheckLoop --> Reject: repeated target
    CheckLoop --> CheckPolicy: unseen target
    CheckPolicy --> Reject: NetworkPolicy rejects
    CheckPolicy --> CurrentHop: allowed unseen target
    FinalResponse --> [*]
    Reject --> [*]
```

*Figure: Policy-checked `fetch` redirect state transitions.*

- `manifest::from_path` derives the workspace root from the manifest file's
  directory before registering the stdlib. This keeps caches scoped to the
  manifest tree even when the CLI evaluates a manifest from another working
  directory.
- `shell` and `grep` spawn the platform shell (`sh` or `cmd.exe`) with POSIX
  single-quoted arguments emitted via `shell-quote`. The stdlib registers a
  shared `StdlibState` that flips an `impure` flag whenever these helpers
  execute so callers can detect templates that interacted with the outside
  world.
- `shell` and `grep` enforce a configurable stdout capture limit (default
  1 MiB) via `StdlibConfig::with_command_max_output_bytes`. Exceeding the limit
  raises an error that quotes the configured budget so manifests can adjust.
  Templates can request streaming by passing `{'mode': 'tempfile'}` as the
  second filter argument. Streaming writes stdout to a temporary file guarded by
  `StdlibConfig::with_command_max_stream_bytes`, which defaults to 64 MiB to
  prevent runaway disk usage while still tolerating deliberate large outputs.
- The command helpers manage pipe budgets using a `PipeSpec`/`PipeLimit`
  tracker. Each pipe spawns a dedicated reader thread that records how many
  bytes were drained and aborts once the configured limit is exceeded,
  surfacing an `OutputLimit` diagnostic that names the stream and mode. When
  streaming is requested the reader persists data to a temporary file, keeping
  the limit in place so exceptionally large outputs are rejected before the
  filesystem fills up. The `StdlibConfig::into_components` helper consumes the
  builder and hands owned network/command configurations to the registration
  routines, avoiding needless cloning of the capability handles.

```mermaid
classDiagram
    class read_pipe {
        +read_pipe<R>(reader: R, spec: PipeSpec): Result<PipeOutcome, CommandFailure>
    }
    class read_pipe_capture {
        +read_pipe_capture<R>(reader: R, limit: PipeLimit): Result<PipeOutcome, CommandFailure>
    }
    class read_pipe_tempfile {
        +read_pipe_tempfile<R>(reader: R, limit: PipeLimit): Result<PipeOutcome, CommandFailure>
    }
    read_pipe --> read_pipe_capture : calls
    read_pipe --> read_pipe_tempfile : calls
    class PipeSpec {
        +into_limit(): PipeLimit
        +mode(): OutputMode
    }
    class PipeOutcome {
        <<enum>>
        Bytes(Vec<u8>)
        Tempfile(Utf8PathBuf)
    }
    class CommandFailure {
        <<enum>>
        Io
        StreamPathNotUtf8
    }
    class PipeLimit {
        +record(read: usize): Result<(), CommandFailure>
    }
    class OutputMode {
        <<enum>>
        Capture
        Tempfile
    }
    read_pipe ..> PipeSpec : uses
    read_pipe_capture ..> PipeLimit : uses
    read_pipe_tempfile ..> PipeLimit : uses
    read_pipe_capture ..> PipeOutcome : returns
    read_pipe_tempfile ..> PipeOutcome : returns
    read_pipe_capture ..> CommandFailure : error
    read_pipe_tempfile ..> CommandFailure : error
```

Custom external commands can be registered as additional filters. Those should
be marked `pure` if safe for caching or `impure` otherwise.

#### Time helpers

| Name                  | Kind     | Purpose                                   |
| --------------------- | -------- | ----------------------------------------- |
| `now()`               | function | Current `datetime` (UTC by default)       |
| `timedelta(**kwargs)` | function | Convenience creator for `age` comparisons |

The `now()` helper produces an object that renders as an ISO&nbsp;8601
timestamp and exposes `iso8601`, `unix_timestamp`, and `offset` accessors so
templates can serialize or compare values without string parsing. It defaults
to UTC but accepts an `offset="+HH:MM"` keyword argument that re-bases the
captured time on another fixed offset. Time is captured lazily when the helper
executes so behaviour remains deterministic during a render.

`timedelta(**kwargs)` constructs a duration object that renders using the
ISO&nbsp;8601 duration grammar (for example, `P1DT2H30M5.75025S`). The helper
accepts integer keyword arguments `weeks`, `days`, `hours`, `minutes`,
`seconds`, `milliseconds`, `microseconds`, and `nanoseconds`, allowing callers
to describe durations at nanosecond precision. Arguments may be negative, but
overflow or non-integer inputs raise `InvalidOperation` errors so templates
cannot silently wrap. The resulting object exposes `.iso8601`, `.seconds`, and
`.nanoseconds` attributes for downstream predicates.

##### Example usage

```jinja
{% if "config.yaml" is file and "config.yaml" is readable %}
  {{ "config.yaml" | contents | grep("version") }}
{% endif %}

{{ "src/app.c" | basename | with_suffix(".o") }}
{{ fetch('https://example.com/data.csv', cache=True) | head(5) }}
```

#### Canonical value key and equality relation

Comparing template values is otherwise entangled with MiniJinja's internal
equality, which is not a stable, serializable contract: two values that agree
semantically can differ in a host object's iteration order, and a helper that
wanted deterministic output had no shared rule to appeal to.

Netsuke derives a **canonical key** for a value by serializing it under RFC
8785 (JSON Canonicalization Scheme, JCS) through the repository's existing
canonicalizer. Two values are **equal** exactly when their canonical keys are
byte-identical, and deduplication retains the first representative of each key
in input order.

The public surface is six names, re-exported from `src/stdlib` as Rust library
items rather than template names:

| Name                  | Role                                                           |
| --------------------- | -------------------------------------------------------------- |
| `CanonicalKey`        | The canonical byte string, as a newtype                        |
| `CanonicalValueError` | Typed refusal for values outside the supported domain          |
| `CanonicalResource`   | The depth, node, or byte ceiling a refusal exhausted           |
| `canonical_key`       | Derive the key for a value, or refuse                          |
| `canonical_eq`        | Compare two values by canonical key, or refuse                 |
| `stable_deduplicate`  | Retain first representatives by key, in first-appearance order |

Four properties of this contract matter to readers of the design, because each
is a deliberate limit rather than an oversight:

- **Equality inherits JCS number semantics, not source-integer identity.**
  Numbers outside the range JCS represents exactly can share a key: `2^53 + 1`
  and `2^53` serialize alike, as do negative and positive zero. No
  arbitrary-precision integer-injectivity claim is made, and the module
  documents the boundary rather than papering over it.
- **Map key order is normalized, sequence order is not.** Keying a map sorts its
  property names, so `{"a":1,"b":2}` and `{"b":2,"a":1}` share a key and the
  second is a duplicate. Keying a sequence preserves element order, so `[1,2]`
  and `[2,1]` are distinct values.
- **The caller supplies a precondition.** Keying relies on the host object being
  finite, stable, and acyclic. A host object that mutates between traversal
  steps, or that contains a cycle, is outside the contract; the adapter does
  not detect either condition. This is an explicit precondition on the caller,
  not a runtime check.
- **Admission is bounded per occurrence, not per object.** Values are
  reference-counted, so a compact host graph can share one descendant between
  many parents and expand to far more occurrences than it holds objects.
  Admission therefore charges depth, snapshot nodes, and admitted string bytes
  against one budget per public operation, with defaults of 128 edges, 100,000
  nodes, and 8 MiB
  ([ADR-0085](adrs/adr-0085-bound-canonical-admission-resources.md)). An input
  beyond a ceiling is refused with `ResourceLimitExceeded` before the
  overflowing subtree is allocated. Because the budget is per operation,
  `canonical_eq` can refuse two operands that each pass `canonical_key` on
  their own.

Nothing in this subsection registers a template helper. The existing `uniq` and
`unique` behaviour is unchanged and no manifest-visible behaviour changes at
this stage; later helpers decide their own bounds, diagnostics, and integration.

#### Resource bounds

Every standard-library helper that parses untrusted input, enumerates a
combinatorial space, scans text for matches, or materializes output **must**
refuse unreasonable expansion **before** allocating.
`src/stdlib/resource_bounds/` is the module that decision is written in, so a
ceiling is stated once and each consumer inherits the same value, the same
arithmetic, and the same refusal vocabulary.

This is a requirement on integration, not a description of current behaviour:
no standard-library helper calls the public ceiling API yet. This change
supplies the shared API, its kernels, and its evidence. The helpers adopt it as
their own tasks land (6.1.4 for the domain-error scaffolding, then the
combinatorial and collecting filters), and until a helper does, that helper's
expansion is bounded exactly as it was before. The crate-private `bytes` module
is a narrower seam: `charge_bytes` carries no ceiling or diagnostic and is used
by the bounded file reader, fetch response loop, and rendered-value writer. The
helper uses `bytebudget::ByteCount` for checked logical-byte arithmetic. Buffer
capacity and allocator overhead are outside these limits. The writer checks the
candidate against its current length, charges the aggregate under the manifest
lock, then appends. A refused charge changes neither the aggregate nor the
buffer. A second mutable byte counter would require rollback on aggregate
refusal. It does not make those helpers consumers of the public
bounded-materialization API.

The ceilings are the RFC 0006 table 3 defaults, plus the output-content bound
that six accepted child RFCs require, recorded in
[ADR-0087](adrs/adr-0087-shared-resource-bounds-for-stdlib-helpers.md):

| Constant                    | Value  | Applies to                                            |
| --------------------------- | ------ | ----------------------------------------------------- |
| `INPUT_LENGTH_CEILING`      | 8 MiB  | parsers and decoders, measured in bytes               |
| `NESTING_DEPTH_CEILING`     | 128    | containers enclosing the current value                |
| `OUTPUT_TUPLE_CEILING`      | 100000 | `product` and `combinations` output tuples            |
| `PERMUTATION_TUPLE_CEILING` | 10000  | `permutations` output tuples                          |
| `MATCH_COUNT_CEILING`       | 100000 | match counts from regular-expression helpers          |
| `OUTPUT_BYTES_CEILING`      | 8 MiB  | materialized helper output, counted as it is produced |

*Table: Resource-bounds ceilings owned by the stdlib module.*

Three rules decide which refusal a request receives, and their order matters:

1. **Overflow is reported before excess.** A cardinality that cannot be
   represented in `u64` is `CardinalityError::Overflow`, even when it would
   also exceed the ceiling. The ceiling is carried in the refusal so a reader
   can see what the request was measured against; no computed cardinality is
   invented.
2. **A ceiling is inclusive.** A request exactly at its ceiling is admitted; the
   first refusal is the first value above it. Every refusal names the ceiling
   it enforced, and reports the observed value wherever one is available — the
   exceptions are `CardinalityError::Overflow`, whose count does not fit in
   `u64`, and `StreamLimitExceeded`, which names the `StreamKind` that passed
   its ceiling.
3. **Identity and zero are exact, in that order.** `product` with
   `repeat == 0` yields one empty tuple, whatever the operands are. Otherwise a
   zero-length operand yields zero tuples. Both are answered before any ceiling
   comparison, because neither can grow; `repeat == 0` is checked first, so it
   wins when both conditions hold at once.

The ownership boundary follows from the module's purpose. It owns the
constants, the checked arithmetic, the depth and running-total state machines,
and the refusal types. It does not own diagnostics: refusals are typed, `Copy`,
and English-only, and each consumer maps them to the module code RFC 0006
assigns to that helper. Localized messages, Fluent keys, and `minijinja::Error`
conversion arrive with the consumer that can trigger them (roadmap 6.1.4 and
the child helpers), never with this module.

The module is also where the mathematical claim lives. `verus/resource_bounds/`
mirrors the arithmetic kernel in Verus, and the seven `#[kani::proof]`
harnesses in `src/stdlib/resource_bounds/verification.rs` drive the production
kernels over bounded symbolic inputs; both are described in the
[developer's guide](developers-guide.md#resource-bounds-for-template-helpers).

## Section 5: The Bridge to Ninja: Intermediate Representation and Code Generation

After the user's manifest has been deserialized into the AST and remaining
string fields have been rendered by Jinja, the next phase is to transform this
high-level representation into a format suitable for the Ninja backend. This is
accomplished via a two-step process: converting the AST into a canonical
Intermediate Representation (IR), and then synthesizing the final `build.ninja`
file from that IR.

### 5.1 The Role of the Intermediate Representation (IR)

The Intermediate Representation is a critical architectural component that
serves as the static, fully resolved, and validated representation of the
entire build graph. It is the bridge between the user-facing front-end (the
YAML schema and its corresponding AST) and the machine-facing back-end (the
Ninja file format).

The primary purpose of the IR is to create a decoupling layer. This abstraction
barrier allows the front-end and back-end to evolve independently. For example,
the YAML schema could be significantly redesigned in a future version of
Netsuke, but as long as the transformation logic is updated to produce the same
stable IR, the Ninja generation back-end would require no changes. Conversely,
if the decision were made to support an alternative execution back-end (e.g., a
distributed build system), only a new generator module (`IR -> NewBackend`)
would need to be written, leaving the entire front-end parsing and validation
logic untouched.

The IR keeps recipe and command data free of Ninja-specific syntax. Netsuke
markers such as `{{ ins }}` and `{{ outs }}` are resolved to plain lists of
file paths, and command strings are expanded before hashing.
`EdgeOutputVisibility` carries an edge's request for immediate or normally
buffered output without naming a backend mechanism. Each backend maps that
request to its own scheduling and forwarding behaviour. Recipe and command data
therefore provide a stable contract that future back-ends--distributed
builders, remote executors, or otherwise--can consume without modification.

Furthermore, the IR is the ideal stage at which to perform graph-level analysis
and optimizations, such as detecting circular dependencies, pruning unused
build targets, or identifying duplicate build actions.

### 5.2 IR Data Structures (`ir.rs`)

The IR data structures are designed to closely mirror the conceptual model of
the Ninja build system, which consists of "Action" nodes (commands) and
"Target" nodes (files).[^7] This close mapping simplifies the final code
generation step.

The authoritative live IR contract is
[src/ir/graph/mod.rs](../src/ir/graph/mod.rs), re-exported through
[src/ir/mod.rs](../src/ir/mod.rs). There is no top-level IR file in the current
codebase. Fields and types marked `FUTURE` in the snippet below are
forward-looking IR sketches rather than implemented Rust definitions.
`Action.env`, `EnvBinding`, and the `Exec` recipe variant capture the intended
lowering target for roadmap tasks `3.14.9` and `3.14.10`.

Rust

```rust
// In src/ir/graph/mod.rs

use std::collections::HashMap;
use camino::Utf8PathBuf;
#[cfg(kani)]
pub type EdgeArena<T> = IrVec<T>;

#[cfg(not(kani))]
pub type EdgeArena<T> = Vec<T>;

pub struct EdgeId(usize);

/// The complete, static build graph.
pub struct BuildGraph {
    /// A map of all unique actions (rules) in the build.
    /// The key is a hash of a canonical JSON serialization of the action's
    /// properties to enable deduplication.
    pub actions: HashMap<String, Action>,

    /// Canonical build edges, each owned exactly once.
    edges: EdgeArena<BuildEdge>,

    /// An output-path index pointing to a canonical edge.
    targets: HashMap<Utf8PathBuf, EdgeId>,

    /// A list of targets to build by default.
    pub default_targets: Vec<Utf8PathBuf>,
}

/// Represents a reusable command, analogous to a Ninja 'rule'.
pub struct Action {
    pub recipe: Recipe,
    pub description: Option<String>,
    // FUTURE: planned Action.env extension; not present in src/ir/graph/mod.rs yet.
    pub env: HashMap<String, EnvBinding>,
    pub depfile: Option<String>, // Template for the .d file path, e.g., "$out.d"
    pub deps_format: Option<String>, // "gcc" or "msvc"
    pub pool: Option<String>,
    pub restat: bool,
}

/// FUTURE: A resolved environment operation for one action invocation.
pub enum EnvBinding {
    // FUTURE: these variants are planned, not part of the live IR contract.
    Set(String),
    Default(String),
    Prepend(String),
    Append(String),
    Unset,
}

/// Desired output visibility, translated by each backend.
pub enum EdgeOutputVisibility {
    Buffered,
    Immediate,
}

/// Represents a single build statement, analogous to a Ninja 'build' edge.
/// It connects a set of inputs to a set of outputs via an Action. On an
/// executable edge, the `phony` flag marks a logical operation, lowered to a
/// `phony` alias over a hidden output, and `always` marks work that must run
/// whenever the edge is reached. A dependency-only edge already renders as
/// Ninja's `phony` rule, so neither flag changes its statement.
pub struct BuildEdge {
    /// The unique identifier of the Action used for this edge.
    pub action_id: String,

    /// Explicit recipe inputs that, when changed, trigger a rebuild.
    pub inputs: Vec<Utf8PathBuf>,

    /// Implicit dependencies that must be built first and trigger rebuilds.
    /// Maps to Ninja's '|' syntax and remains separate from `$in` / `{{ ins }}`.
    pub implicit_deps: Vec<Utf8PathBuf>,

    /// Ordering policy applied to `implicit_deps` from a manifest `deps` list.
    pub dependency_order: DependencyOrder,

    /// Outputs explicitly generated by the command.
    pub explicit_outputs: Vec<Utf8PathBuf>,

    /// Outputs implicitly generated by the command. Maps to Ninja's '|' syntax.
    pub implicit_outputs: Vec<Utf8PathBuf>,

    /// Dependencies that must be built first but do not trigger a rebuild on
    /// change.
    /// Maps to Ninja's '||' syntax.
    pub order_only_deps: Vec<Utf8PathBuf>,

    /// Run this edge when requested even if the output file already exists.
    pub phony: bool,

    /// Run this edge on every invocation regardless of timestamps.
    pub always: bool,

    /// Backend-neutral request for immediate or buffered output.
    pub output_visibility: EdgeOutputVisibility,
}
```

Figure 5.2: Canonical build-edge ownership and output indexing.

For screen readers: `BuildGraph` owns each `BuildEdge` in one arena and maps
each output alias to an `EdgeId`; the identifier selects its producing edge.

```mermaid
classDiagram
    class BuildGraph {
        +HashMap<String, Action> actions
        +EdgeArena<BuildEdge> edges
        +HashMap<Utf8PathBuf, EdgeId> targets
        +Vec<Utf8PathBuf> default_targets
    }
     class Action {
         +Recipe recipe
         +Option<String> description
         +HashMap<String, EnvBinding> env
         +Option<String> depfile
         +Option<String> deps_format
         +Option<String> pool
         +bool restat
    }
    class BuildEdge {
        +String action_id
        +Vec<Utf8PathBuf> inputs
        +Vec<Utf8PathBuf> implicit_deps
        +DependencyOrder dependency_order
        +Vec<Utf8PathBuf> explicit_outputs
        +Vec<Utf8PathBuf> implicit_outputs
        +Vec<Utf8PathBuf> order_only_deps
        +bool phony
        +bool always
        +EdgeOutputVisibility output_visibility
    }
    class EdgeId {
        +usize index
    }
    class Recipe {
         <<enum>>
         Command
         Script
         Rule
         Exec
     }
    class ninja_gen {
        +generate_bundle(graph: &BuildGraph) Result<GeneratedNinja, NinjaGenError>
    }
    BuildGraph "1" o-- "many" Action : actions
    BuildGraph "1" o-- "many" BuildEdge : edges
    BuildGraph "1" o-- "many" EdgeId : output index
    EdgeId --> BuildEdge : arena index
    Action "1" o-- "1" Recipe
    BuildEdge "1" --> "1" Action : action_id
    ninja_gen ..> BuildGraph : uses
    ninja_gen ..> Action : uses
    ninja_gen ..> BuildEdge : uses
    ninja_gen ..> Recipe : uses
```

### 5.3 The Transformation Process: AST to IR

The core logic of the validation stage is a function, `ir::from_manifest`, that
consumes a `NetsukeManifest` (the AST) and produces a `BuildGraph` (the IR).
This transformation involves several steps:

1. **Rule Collection:** Insert each entry in `manifest.rules` into a
   `HashMap` keyed by its name. Rules are stored as templates and are not
   deduplicated at this stage.

2. **Target Expansion:** Iterate through the `manifest.targets` and the optional
   `manifest.actions`. Entries in `actions` are treated identically to targets
   but with `phony` defaulting to `true`. The `targets` collection has already
   had manifest-time `foreach` and `when` clauses expanded before
   deserialization, and `actions` participate in the same expansion pass. The
   IR stage receives only selected target and action entries. For each item,
   resolve all strings into `Utf8PathBuf`s and resolve all dependency names
   against other targets. An action or target with the internal dependency-only
   marker registers a dependency-only action and carries its non-empty `deps`
   list as implicit dependencies; it has no executable command of its own.

3. **Action Registration and Edge Creation:**

   Current behaviour:

   For each expanded target, resolve the referenced rule template, merge
   rule-level and target-level execution metadata, and interpolate every
   command entry with the target's input and output paths. Direct target and
   action commands use the same path. Register the resulting scalar or ordered
   `StringOrList` recipe in the `ir::Action` map. Actions are hashed on the
   fully resolved recipe and file set, so identical rule templates yield
   distinct actions when their paths differ. Create a corresponding
   `ir::BuildEdge` linking the target to the action identifier and transfer the
   `phony` and `always` flags. Lower the manifest `console` option to
   `EdgeOutputVisibility::Immediate` or `Buffered`; this edge-level request
   does not change action hashing or rule sharing. `sources` are lowered into
   the edge's explicit input list so recipe interpolation and Ninja `$in` see
   only material inputs. `deps` are lowered into a separate `implicit_deps`
   list, which maps to Ninja's implicit dependency syntax (`|`) so Ninja orders
   and rebuilds them without exposing them as recipe arguments;
   `order_only_deps` remains separate and maps to Ninja's `||` class. The edge
   enters the arena once; every explicit output is then indexed to its stable
   `EdgeId`. Duplicate outputs are rejected before this mutation, so each alias
   resolves to one canonical edge without copying its output vector.

   FUTURE:

   Roadmap task `3.14.9` will extend `ir::Action`, action registration, and the
   `actions` map with target-level `env` behaviour. Target-level `description`
   remains discovery-only metadata: it is not part of the IR and does not
   replace the referenced rule's description for Ninja progress. Env-aware
   action hashing will include resolved environment bindings alongside the
   recipe and file set so otherwise identical actions remain distinct when
   their execution environment differs.

4. **Graph Validation:** As the graph is constructed, perform validation checks.
   This includes ensuring that every rule selector names exactly one rule and
   that the rule is declared in the rule map, and running a cycle detection
   algorithm (e.g., a depth-first search maintaining a visitation state) on the
   dependency graph to fail early on circular dependencies.

   The implemented algorithm performs a depth-first traversal of the complete
   target graph and maintains a recursion stack. `sources`, `deps`, and
   `order_only_deps` all participate: each prerequisite must be ready before
   its dependent can run, even though order-only dependencies do not affect
   freshness. Explicit and implicit output aliases resolve through the output
   index to their one producing edge. Traversal state is keyed by that
   canonical edge identity, so an edge with several aliases is expanded once
   per analysis pass rather than once per alias, and its dependency lists are
   scanned only on that first expansion. Encountering an already visiting edge
   indicates a cycle. The recursion stack records the alias by which each edge
   was entered, so a back edge requesting alias `b` of an active edge yields
   the witness `[b, later entry aliases…, b]`: the requested alias, the aliases
   entered below the target edge, and the requested alias again. The witness is
   rotated so the lexicographically smallest node appears first, ensuring
   deterministic error messages, and returned in
   `IrGenError::CircularDependency` for improved debugging. The whole-manifest
   scope and the separate scheduling-only role of `dependency_order` are
   recorded in
   [ADR-0068](adrs/adr-0068-detect-cycles-across-all-prerequisite-kinds.md).

   Traversal state is implemented in the dedicated `ir::cycle` module. Its
   `CycleDetector` helper exposes a `detect` API and owns the recursion stack
   and visitation map. It borrows target keys from the canonical output index
   so traversal leaves the input graph untouched without cloning keys. A
   dependency absent from the output index is recorded once per examined entry,
   under the alias that entered the dependent edge, so the retained
   `(dependent, missing_dependency)` pairs stay proportional to the declared
   dependency entries rather than to the alias count. Retention also stops once
   the next record would push the retained path bytes beyond twice the path
   bytes examined so far plus 1 KiB of headroom; those bytes are counted during
   the traversal's single dependency scan, so the budget adds no extra pass.
   Truncation is sticky: once a record does not fit, later records are not
   retained, and a truncated report logs a warning. Missing dependencies are
   returned alongside any cycle to aid diagnostics. Without a cycle, the IR
   builder logs the retained count and the truncation flag at info level.

#### Structured-command shell selection vocabulary

`shell_selection` is a public, data-only vocabulary for the shell intent that
RFC 0011 adds to structured commands. It sits outside the manifest AST and
execution IR so configuration, resolution, and later manifest lowering can
share the types without depending on one another. This milestone does not
resolve an executable, inspect `PATH`, or launch a shell.

`ShellName` retains a validated spelling matching `[a-z][a-z0-9_-]{0,62}`.
Parsing is exact: it neither trims nor changes case. The eight lower-case YAML
Boolean words are reserved even when quoted: `true`, `false`, `yes`, `no`, `y`,
`n`, `on`, and `off`. Other YAML-like names, including `null`, remain valid
when they satisfy the name grammar. A finite `BuiltInShell` table describes
`sh`, `bash`, `pwsh`, and `powershell`; it records host support, executable
form, and fixed arguments without looking up or running those programs.
`HostFamily` makes the Unix-like/Windows choice explicit so the table can be
checked independently of the build host.

`ShellSelection` preserves exactly three intents: `false` is `Direct`, `true` is
`PlatformDefault`, and a valid string is `Named`. `ShellSelection::default()`
is `Direct`, so a containing field marked `#[serde(default)]` decodes a missing
mapping key as `Direct`. Manifest and AST lowering for roadmap task 11.3.1 must
preserve that field annotation. Explicit null, numbers, sequences, mappings,
and invalid names fail. Serialization writes the matching Boolean or name, so a
named value round-trips through JSON and YAML.

The manifest frontend first parses YAML 1.1 scalars into `serde_json::Value`.
The Boolean coercion is part of the existing manifest-wide compatibility
contract, so this vocabulary records it rather than changing parser options.
The spelling groups below summarize the pinned selector cases; the tests also
cover mixed and upper-case examples.

| Unquoted spelling         | Parsed selector   |
| ------------------------- | ----------------- |
| `false`, `no`, `n`, `off` | `Direct`          |
| `true`, `yes`, `y`, `on`  | `PlatformDefault` |

Quoted Boolean words are strings and still fail the reserved-name rule. The
compatibility tests separately pin YAML tags: `!!str bash` selects `bash`,
`!!str true` is rejected, and `!custom yes` follows the parser's Boolean
interpretation. `!!bool true` cannot be deserialized by the current direct
tagged-scalar path, while `.inf` fails the initial generic-value parse; neither
path accepts either value as a shell selection. These parser-specific outcomes
are evidence for the later YAML contract review, not new coercion rules.

#### Trusted shell resolution

`src/trusted_shell/` turns a shell selection, the operator's definitions, and
the host's own environment into a complete execution value or one typed
failure. It is crate-private and has no production caller until roadmap task
11.3.1; nothing in the manifest, IR, Ninja generator, runner, MiniJinja
helpers, legacy recipe shells, shebang handling, or general executable
discovery uses it.

The module separates a pure domain from adapters:

- Domain modules — `search_path`, `registry`, `resolver`, `resolved`, and
  `error` — import only `std`, `camino`, `indexmap`, `thiserror`, and
  `crate::shell_selection`.
- Adapters — `config`, `environment`, `filesystem`, and `diagnostic` — import
  the outside world on the domain's behalf: the CLI configuration types, the
  `mockable::Env` seam, the sanctioned executable probe and the trusted Windows
  PowerShell locator, and `miette` plus the localization registry.

`TrustedEnvironment` owns the raw `PATH` value and, on Windows, the raw
`PATHEXT` value, captured once. Its `Debug` implementation reports presence
only. `SearchPath` records the admissible directories in order and every
skipped component by index and kind; an `AdmittedDirectory` can only be built
by admission, so confinement is structural rather than a convention.
`ShellResolver::new` consumes the captured environment and the translated
definitions and fails only as misconfigured; `resolve` is total over the
selection and cannot fail for configuration reasons. `ResolvedShell` carries
the name as an owned string, one absolute executable, and the fixed arguments,
with read-only accessors and no serialization; the persisted form belongs to
the action-plan codec.

Resolution order is fixed. `Direct` returns immediately. `PlatformDefault`
becomes the host default built-in. A named selection is looked up among the
built-ins and then among the configured entries. An unsupported built-in fails
before the environment is consulted. A bare name validates `PATHEXT` on
Windows, admits the search path, applies the unsafe-name rule, and inspects the
candidate grid in directory-major, extension-minor order. An absolute
executable is inspected exactly as spelled. `powershell` calls the trusted
locator and inspects nothing.

#### Resolution model and invariants

The resolution model is a grid of `kept` directories by extension columns,
scanned row-major, with each cell mapped by an arbitrary probe to hit, miss, or
fault. Admission is a partition of the component sequence; the search is a scan
for the least decisive cell; a faulted extension input returns before any
inspection. The Verus kernel `verus/trusted_shell/` proves, over unbounded
sequence lengths:

- the kept and skipped index lists partition the input, ascending, and admit
  exactly the admissible components (`L-ADMIT-FILTER`);
- the search reports `Found` exactly at the least decisive hit, `Faulted`
  exactly at the least decisive fault, and `Exhausted` exactly when every cell
  misses (`L-SEARCH-EXACT`, with `L-SEARCH-UNIQUE`);
- the inspected trace is strictly ascending and is exactly the row-major prefix
  up to and including the decision (`L-SEARCH-TRACE`);
- a faulted extension input implies an empty trace, whatever the components
  hold (`L-CLOSED`);
- every inspected cell indexes a kept directory whose component admission
  accepted (`L-CONFINE`);
- an exhausted search reports the admission's own skipped list (`L-REPORT`).

Property tests check admission, extension normalization, and the join against
independent oracles, and exhaustive enumeration runs every probe assignment on
every grid up to three by three over the shipped traversal. The `PATHEXT`
grammar is checked by property against a regular-expression oracle rather than
proved, and classification by an exhaustive table.

The model's classifier is a parameter, so the partition proof does not restate
the production predicate; the production predicate is pinned by tables for both
families. `AXIOM-ENV`, `AXIOM-OSSTR`, `AXIOM-META`, `AXIOM-LOCATOR`,
`AXIOM-PROBE`, and `AXIOM-MERGE` are the trusted boundary and are exercised by
the adapter tests.

Residual gaps: the proof covers the model, not the compiled traversal;
correspondence beyond the enumerated bounds is sampled; the file system can
change between inspection and launch; and launch behaviour, including the
Windows `.exe` substitution and batch-file quoting hazards, is outside this
task.

#### API consequences driven by the proof

Admission must partition the whole component sequence before the search starts,
so skipped entries can be reported and the partition lemma can be stated; a
lazy combined iterator cannot satisfy `L-REPORT`. A fault must be an outcome
rather than a miss, or `L-SEARCH-EXACT` is false; the filesystem adapter
classifies permission-denied candidates as unusable before the model sees them.
The extension columns are a non-empty sequence distinct from the entries, so an
already extended name is one empty suffix while the entries are still
validated. Confinement needs the join invariant, which is why candidate joining
stays private to `search_path` and why `AdmittedDirectory` has no other
constructor.

#### Legacy recipe shell selection

`RecipeShell` is the backend boundary for completed legacy recipe text. The
host default is POSIX shell text on Unix and Windows PowerShell on Windows.
PowerShell recipes are encoded as UTF-16LE Base64 and emitted as a quoted
absolute interpreter followed by
`-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand …`,
so neither the shell that launched Netsuke nor Windows executable search
selects the recipe interpreter. On Windows, the parent is always
`<System>\WindowsPowerShell\v1.0\powershell.exe`, built from the Known Folder
API's system directory by `src/power_shell_location/mod.rs`. The lookup reads
no environment variable, does not consult `PATH` or the current directory, does
not select `pwsh.exe`, and never launches a candidate as a probe; the runner
uses that locator for Windows PowerShell. The renderer also accepts any
`InterpreterExecutable` that an embedder constructs from an absolute, NUL-free
path, so embedders own the trust decision for bindings they supply. The binding
authenticates location, not content: no Authenticode check runs, and the
resolution-to-launch race remains documented in ADR-0071. On Windows,
`NETSUKE_WINDOWS_SHELL=bash` selects the explicit Bash compatibility route.
Before a build or Ninja-tool operation, the runner searches the injected `PATH`
entries from left to right, resolves the selected `bash.exe` to an absolute
path, and probes that exact executable with `--version`. The runner passes the
same path to Ninja command rendering, preventing process launch from selecting
a different application- or system-directory executable. A failed probe reports
the selected path, exit status, and bounded, sanitized child output; the path
and output remain outside telemetry labels. `generate` resolves the same
binding and writes the absolute Bash path; when no runtime resolves, it fails
with a missing-runtime diagnostic and writes no plan. Target discovery is
query-only and renders no Ninja plan; the renderer keeps an inspection-only
mode that emits logical names for renderer tests and future query-only callers,
and no executing Ninja run consumes one. A build plan binds the path selected
for that operation.

The PowerShell route gives each scalar command and script a fresh process. A
shared command list uses one process and checks `$LASTEXITCODE` immediately
after each generated list entry. An isolated list starts a fresh
`powershell.exe` per entry from the action's working-directory and environment
baseline. Both modes stop on the first non-zero status. A successful PowerShell
`exit` ends only an isolated child, while it ends the shared process. On POSIX
and Bash, a successful `exit` or direct `exec` ends only an isolated entry,
while it ends the shared chain; `exec` has no POSIX meaning on the PowerShell
route. Shared PowerShell recipes retain their existing `Stop` preference;
isolated entries keep cmdlet errors fail-fast while native stderr remains
informational. Multiple native commands inside one entry are not individually
instrumented. POSIX and Bash use the same brace-group and `eval` wrapper:
shared groups carry current-shell state, while isolated groups run in
subshells. The background-job and `exec` validation rules apply to both POSIX
modes. Target discovery does not execute recipes and does not require the
optional Bash runtime; `generate` resolves the selected runtime before graph
generation and, when resolution fails, stops with a missing-runtime diagnostic
instead of writing a plan.

PowerShell recipes that fit within the 32,766-character Windows command-line
limit use `-EncodedCommand`. The check counts the complete unescaped command in
UTF-16 code units, bound executable and arguments before the Base64 payload,
and Ninja escaping is applied only after the length decision. Each isolated
child command line is checked against that same limit, with an error naming the
one-based entry and measured length. The 1 MiB bound applies to the complete
parent script, including its encoded child payloads. Larger parent recipes use
Ninja's per-edge `rspfile` and `rspfile_content` bindings instead: Ninja writes
the unique `$out`-derived `.ps1` response file immediately before the action.
It contains an ASCII PowerShell bootstrap and the Base64 UTF-16LE recipe
payload. The command invokes it with the same bound absolute executable
followed by `-File "$rspfile"`; a response-file parent that would itself exceed
32,766 UTF-16 code units is rejected during generation. PowerShell decodes the
payload, and the bootstrap removes its own `$PSCommandPath` in a `finally`
block after the recipe succeeds or fails. The per-edge name isolates concurrent
actions in the build working directory; generation and target-discovery queries
create no response files.

### 5.4 Ninja file synthesis (`src/ninja_gen/mod.rs`)

The final step is to synthesize the `build.ninja` file from the `BuildGraph`
IR. This process is a straightforward, mechanical translation from the IR data
structures to the Ninja file syntax.

1. **Write Variables:** Any global variables that need to be passed to Ninja can
   be written at the top of the file (e.g., `msvc_deps_prefix` for Windows

2. **Write Rules:** Sort `graph.actions` by action ID and write a corresponding
   Ninja `rule` statement for each executable `ir::Action`. Dependency-only
   actions are omitted because they have no command to execute. Their edges
   select Ninja's built-in `phony` rule. Every action identifier — each
   `graph.actions` key and every `BuildEdge.action_id` — must match Ninja's
   `ReadIdent` rule-name grammar `[a-zA-Z0-9_.-]+`. The generator validates the
   whole graph before writing any output and rejects a non-conforming
   identifier with `NinjaGenError::InvalidActionId`. Identifiers are validated
   rather than escaped because Ninja has no escape syntax for rule names. An
   executable action keyed `phony` also returns `InvalidActionId`, because
   Ninja predeclares that built-in rule and would reject the generated
   declaration as a duplicate. A dependency-only `phony` action remains valid:
   it emits no rule, and its edges select the built-in one. Manifest lowering
   generates lowercase SHA-256 hash keys that conform, while a caller
   constructing `BuildGraph` directly must supply conforming identifiers. The
   IR already contains ordinary command text: its input and output paths have
   replaced Netsuke's `{{ ins }}`/ `{{ outs }}` markers during lowering. Scalar
   commands remain unwrapped. List commands are emitted as the brace-group,
   `eval`, and `&&` chain described in §2.3, including the bounded failure
   marker for each one-based entry.

   When an action's `recipe` is a script, the generated rule wraps the script
   in the configured platform-specific interpreter. Unix uses `/bin/sh -e -c`,
   while Windows defaults to the trusted absolute Windows PowerShell binding
   described in §2.3 with `-EncodedCommand`; an explicit manifest `interpreter`
   overrides the platform default. On the POSIX and Bash routes the script
   reaches that interpreter through the layered transport described under
   *POSIX script transport encoding* below.

   Command and script text must be converted from IR text to backend text at
   this stage. After Netsuke placeholders have been resolved, remaining literal
   dollar signs are escaped as `$$` for Ninja so shell variables survive to the
   shell. The conversion rejects newline, carriage-return, and NUL characters
   and will accept a completed shell-text value once. Structured `exec` recipes
   are rendered by quoting each argv element as one argument for the selected
   backend. Metadata fields are escaped at their Ninja emission boundary, while
   the IR remains backend-neutral.

   Resolved environment bindings are emitted as backend-specific command
   prefixes or generated wrapper script assignments. The implementation must
   avoid exposing Ninja variables as the user-facing environment API.

   Code snippet

   ```ninja
   # Generated from an ir::Action
   rule cc
     command = gcc -c -o $out $in
     description = CC $out
   ```

   The planned `deps_from` manifest field will populate `ir::Action.depfile` and
   `ir::Action.deps_format`, allowing this rule writer to emit Ninja's
   `depfile` and `deps` attributes without overloading target prerequisites.

3. **Write Build Edges:** Iterate the canonical arena edges returned by
   `BuildGraph::edges()`. For each `ir::BuildEdge`, write a corresponding Ninja
   `build` statement. A multi-output edge is emitted as a single `build`
   statement carrying all of its output aliases. This involves formatting the
   lists of explicit outputs, implicit outputs, inputs, implicit dependencies,
   and order-only dependencies using the correct Ninja syntax (`:`, `|`, and
   `||`).[^7]

   Code snippet

   ```ninja
   # Generated from an ir::BuildEdge
   build foo.o: cc foo.c
   build bar.o: cc bar.c
   build my_app: link foo.o bar.o | lib_dependency.a
   ```

   The `phony` and `always` flags then decide the statement shape:

   - A dependency-only action selects Ninja's built-in `phony` rule with its
     implicit dependencies as inputs, and produces no recipe statement.
   - An executable edge whose `phony` flag is set carries its recipe on a
     hidden, content-addressed output beneath `.netsuke/phony`, and the
     declared names become a native `phony` alias over that output. Progress
     metadata stays on the hidden statement; `restat` is suppressed there
     because the hidden path is never written. A recipe-written depfile can
     only name the declared output, so when the action binds no `deps` of its
     own the hidden statement gains `deps = gcc`, which records the depfile's
     inputs against the hidden output in Ninja's dependency log. An action that
     sets `ir::Action.names_hidden_output` adds one edge-level `command` to that
     hidden statement: the recipe with a prelude that exports the hidden path as
     `NETSUKE_PHONY_OUT`, so the recipe can name the path Ninja compares
     against. The rule itself keeps the plain recipe, so it stays shared. See
     [ADR-0084](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md)
     and
     [ADR-0088](adrs/adr-0088-name-an-executable-phony-hidden-output-from-its-recipe.md).
   - A non-phony edge whose `always` flag is set keeps its declared output and
     gains the shared `.netsuke/phony/force` node as an implicit dependency, so
     the recipe runs whenever execution reaches the edge while the retained
     `restat` still prunes downstream work when the output is unchanged. An
     `always` target outside the selected graph is not reached, so it does not
     run on that invocation.

   The force statement `build .netsuke/phony/force: phony` is written once,
   after the rules and before the first edge, and only when a rendered edge
   consumes it. Neither the force node nor a hidden output is added to the
   default targets.

   Code snippet

   ```ninja
   rule check
     command = cargo test

   build .netsuke/phony/force: phony

   build .netsuke/phony/edge-<digest>: check | .netsuke/phony/force
   build test: phony .netsuke/phony/edge-<digest>
   ```

   An edge whose action opts in adds the override to the hidden statement. The
   prelude is shell text inside the payload, not Ninja syntax, because Ninja
   evaluates edge bindings in file scope and because the encoded PowerShell
   payload never reaches Ninja's parser. The recipe's own dollar is still
   doubled: it must reach the shell as a variable reference, not expand as
   Ninja syntax, so a recipe naming the variable appears here as
   `$$NETSUKE_PHONY_OUT`.

   ```ninja
   build .netsuke/phony/edge-<digest>: check | .netsuke/phony/force
     command = NETSUKE_PHONY_OUT='.netsuke/phony/edge-<digest>'; export NETSUKE_PHONY_OUT; check --write-depfile "$$NETSUKE_PHONY_OUT"
     description = Building <test>
   ```

#### POSIX script transport encoding

A `script` recipe may span many lines, while a Ninja `command` binding must
remain on one line. The POSIX and Bash renderers therefore carry the script
through a transport that reconstructs it when Ninja runs the rule:

```ninja
command = /bin/sh -e -c "printf %b '<encoded>' | /bin/sh -e"
```

Three parsers sit between the original script and the final interpreter: the
outer shell's double-quoted word, the inner shell's single-quoted `%b` operand,
and `printf %b`, which decodes backslash escapes back into script text. The
encoder gives each parser exactly one layer and composes the layers from the
innermost outwards, in this fixed order:

| Layer | Parser it satisfies  | Transformation                              |
| ----- | -------------------- | ------------------------------------------- |
| 1     | `printf %b` operand  | `\` becomes `\\`; a line feed becomes `\n`  |
| 2     | Single-quoted word   | `'` becomes `'\''`                          |
| 3     | Double-quoted string | prefix `\`, `$`, `"`, and backtick with `\` |

The order is load-bearing rather than stylistic. A backslash added by an outer
layer is itself script data to every layer inside it. Encoding the outer
double-quoted layer first, or flattening the layers into one replacement chain,
lets the outer shell consume a backslash that layer 1 still needs; `printf %b`
then reinterprets the surviving characters, and argument data such as `\047`
reaches the interpreter as a quote. Composing from the innermost layer outwards
keeps each layer's protection visible to exactly the parser it targets, so a
source script reaches `/bin/sh -e` byte for byte.

Ninja's own `$$` doubling for literal dollars is applied once, after the whole
transport has been encoded, by `escape_ninja_value`. It belongs to no layer:
the three parsers above are shell parsers, while `$$` belongs to Ninja's lexer.
The transport refuses carriage-return and NUL script bytes, which no layer can
represent within one binding.

Writing the script to a file beside the build would avoid the transport, but
the generator cannot publish that file. Generation is an effect-free query
whose output a caller may save, copy, or run much later, so a path embedded in
the binding would have no owner guaranteeing the file exists at execution time.
The transport keeps generated Ninja self-contained at the cost of one linear
encoding pass per script.

#### Serial dependency ordering and generated bundles

   A `BuildEdge` whose `dependency_order` is `serial` and has more than one
   implicit dependency is an exception to this direct rendering. The generator
   lowers it into staged phony gates, with one content-addressed Ninja dyndep
   sidecar per dependency. A gate reveals exactly one *relay* phony, and that
   relay carries the real dependency; the gate edge associated with the next
   sidecar depends on the preceding gate. This makes each later dependency
   unavailable to Ninja until the previous one succeeds, while preserving one
   Ninja scheduler and its shared-work memoization. The runner materializes
   every sidecar file before Ninja starts; no Ninja edge produces sidecar
   content.

   A sidecar reveals a relay rather than the dependency itself because of an
   upstream Ninja scheduler defect
   ([ninja-build/ninja#2662](https://github.com/ninja-build/ninja/issues/2662)).
   Loading a sidecar appends an edge to the revealed node's out-edge vector,
   and Ninja does that while iterating the same vector when the revealed node
   is already scheduled — reachable when a user edge is an order-only
   dependency of a node a later sidecar reveals. Revealing a relay means the
   append belongs to a node created for the purpose, which no user edge names,
   so no iteration is ever in progress over it. See
   [ADR-0058](adrs/adr-0058-reveal-a-relay-phony-to-avoid-the-ninja-out-edge-reallocation-crash.md).

   The generated result is a bundle, not merely a string: generation is an
   effect-free query that returns the main Ninja text and its `.netsuke/dyndep`
   sidecars. Each runner command then materializes those sidecars through an
   injected effective-working-directory capability before it writes or runs the
   main file. The main file declares `ninja_required_version = 1.10` only when
   it contains such staged serial ordering. `.netsuke/serial`,
   `.netsuke/dyndep`, and `.netsuke/phony` are reserved for generated state.
   `serial` applies only to direct implicit dependencies; it does not delay an
   independently reachable node elsewhere in the graph.

Figure: Runner-owned serial dyndep bundle generation and execution.

```mermaid
sequenceDiagram
    accTitle: Runner-owned serial dependency generation and execution
    accDescr {
      The runner generates a Ninja bundle and materializes its dyndep sidecars.
      Generate writes the manifest without invoking Ninja. Build invokes Ninja
      for execution, and clean invokes Ninja in clean tool mode.
    }
    actor User
    participant Runner as runner.generate_ninja
    participant NinjaGen as ninja_gen.generate_bundle
    participant Dyndep as runner.materialize_dyndep_bundle
    participant Ninja

    User->>Runner: netsuke build / clean / generate
    Runner->>NinjaGen: generate_bundle(graph)
    NinjaGen-->>Runner: GeneratedNinja (build_file, dyndep_files)
    Runner->>Runner: refuse_reserved_declarations(workspace, declared)
    Runner->>Dyndep: materialize_dyndep_bundle(workspace, reservation, bundle)
    Dyndep-->>Runner: dyndep sidecars materialized
    alt generate
        Runner-->>User: write generated Ninja manifest without invoking Ninja
    else build
        Runner->>Ninja: invoke with bundle.build_file()
        Ninja-->>User: serial deps run in order, parallel elsewhere
    else clean
        Runner->>Ninja: invoke with bundle.build_file() in clean tool mode
        Ninja-->>User: clean completed
    end
```

The runner holds a capability-scoped exclusive lease on the dyndep directory
from sidecar materialization through Ninja consumption or generated-output
consumption. While the lease is held, stale `.tmp` files are removed and
retention preserves the current bundle plus at most 32 obsolete `.dd` files and
1 MiB of obsolete `.dd` bytes. `build` and `generate` prune after
materialization; `clean` prunes only after successful `ninja -t clean` and not
on failure. Sidecars remain immutable and content-addressed. Consequently, an
older arbitrary `generate --output` manifest may lose its sidecars after a
later command and must be regenerated.

The generated-state directory is established through a verified handle rather
than resolved through the workspace capability. `.netsuke` and
`.netsuke/dyndep` are project-controlled, so either may be a symbolic link or a
Windows junction; following one would let retention delete unrelated workspace
files. The runner walks the two components one at a time, refuses any entry
that is not a real directory, and addresses publication, locking, and retention
by bare entry name through the resulting handle. The lease remains advisory and
coordinates only cooperating Netsuke processes. See
[ADR-0012](adrs/adr-0012-bound-dyndep-sidecar-retention.md) for this policy.

Before it publishes a sidecar, prunes an obsolete one, or clears the force
node, every command refuses any path that resolves into reserved generated
state. Generation rejects the spellings it can judge lexically; the command
resolves every declared path and the selected `--file` manifest against the
canonical working directory, so an absolute path, a `..` spelling, a
symbolic-link alias, and a dangling alias are judged too. The refusal returns a
proof value that dyndep publication, pruning, and the force-node reset all
require and re-verify, so no step that writes or removes generated state can
run without the check. The reset itself runs before Ninja for `build` and not
for `generate`: writing the plan never removes the node. For `build`, dyndep
publication and pruning sit between the refusal and the reset, sequenced by
`refuse_publish_prune_and_reset` in `src/runner/generated_state.rs`, which
`execute_build` in `src/runner/mod.rs` calls once; `execute_generate` and the
Ninja tool path run the same refusal before they publish. The same resolved
workspace supplies `NinjaProcessOptions.working_dir` for `build` and the tool
path, so the child process starts in the directory the refusal judged even when
the `-C` spelling is a link retargeted after resolution. See
[ADR-0084](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md)
and its amendments for the rationale.

4\. **Write Defaults:** Finally, write the `default` statement, listing all
paths from `graph.default_targets`.

```ninja
default my_app
```

### 5.5 Design Decisions

The live IR structures defined in
[src/ir/graph/mod.rs](../src/ir/graph/mod.rs), and re-exported through
[src/ir/mod.rs](../src/ir/mod.rs), are minimal containers that mirror Ninja's
conceptual model while keeping most scheduling data backend-agnostic.
`BuildGraph` collects actions in a hash map, canonical edges in an
insertion-ordered arena, and a map from `Utf8PathBuf` to `EdgeId` for output
aliases. Actions hold the parsed `Recipe` and optional execution metadata.
`BuildEdge` connects inputs to outputs using an action identifier and carries
the `phony` and `always` flags from the manifest. Its `EdgeOutputVisibility`
field expresses the desired output behaviour without exposing a Ninja pool
name. The Ninja adapter maps `Immediate` to its console pool. A `Buffered` edge
retains its action's custom pool, because rule bindings are inherited: the
renderer emits an empty edge-level `pool =` only when the shared rule declares
`console`, so `Action.pool = "compile"`, for example, stays in effect. This
edge-level choice does not affect action identity.

- The `phony` and `always` flags change the generated statement shape rather
  than the IR: a phony executable edge moves its recipe onto a hidden output
  under the reserved `.netsuke/phony` namespace and republishes its name as a
  native `phony` alias, while an `always` edge keeps its output and gains a
  shared permanently dirty node. Nothing in the graph, action identity, or
  manifest schema changes, so every consumer of the IR sees the same values it
  always did. See
  [ADR-0084](adrs/adr-0084-declare-phony-and-always-work-permanently-dirty.md).
- Actions are deduplicated using a SHA-256 hash of a canonical JSON
  serialization of the parsed action — its recipe, description, and execution
  metadata — so two targets share an identifier only when every hashed field
  agrees. A recipe that refers to `ins` or `outs` additionally embeds
  shell-quoted file paths once interpolated, so its text differs with the
  target's file sets; a recipe that uses only `ins` can therefore still share
  an action across different outputs. A command with no placeholder acquires no
  path text at all, so two targets whose command has no marker share one action
  whatever their outputs — but only when the action's remaining hashed fields
  agree as well: the description, `depfile`, `deps_format`, `pool`, and
  `restat`. The lowercase hex hash conforms to Ninja's rule-name grammar, so
  manifest lowering never produces an identifier the Ninja writer must reject.
  A caller that constructs `BuildGraph` directly must supply action keys and
  `BuildEdge.action_id` values matching `[a-zA-Z0-9_.-]+`; the generator
  validates them before emitting any output and rejects non-conforming ones with
  `NinjaGenError::InvalidActionId`. An executable action keyed `phony` is also
  rejected with `InvalidActionId` because it would duplicate Ninja's built-in
  rule; a dependency-only action keyed `phony` remains valid because it emits
  no rule of its own.
- Multiple rule references in a single target are not yet supported. The IR
  generator reports `IrGenError::MultipleRules` when encountered, carrying at
  most the eight lexically smallest supplied names in ascending order and
  stating how many it omitted, so a rejected selector is diagnosed in one
  linear pass rather than by sorting the whole list.
- Duplicate output files are rejected. Attempting to define the same output
  path twice results in `IrGenError::DuplicateOutput`. IR generation reports
  every colliding occurrence in sorted order and validates a target's outputs
  with expected linear membership work plus `O(m log m)` comparisons to sort
  `m` collisions.
- An entry that selects a rule through `rule:` selects exactly one rule, and of
  several rules declared under one name the last declaration is the rule
  wholly, recipe and description together. Selecting a rule whose own recipe is
  `rule:` is not yet a typed lowering error: lowering passes the recipe through
  unresolved, and emission rejects it. Roadmap task 26.2.2 replaces that path
  with `IrGenError::RuleDelegationUnsupported`. The policies, their error
  precedence, and their compatibility consequences are recorded in
  [ADR-0089](adrs/adr-0089-select-one-rule-and-reject-delegation-during-lowering.md);
  the observed and intended behaviour of every case is pinned by
  `tests/recipe_characterization_tests`.
- The Ninja generator sorts canonical arena edges before output. Output indexing
  no longer requires generator-side value recovery or deduplication. Sorting
  uses the joined path strings to keep ordering stable across platforms, which
  is the insertion-order invariant behind the guarantee
  [ADR-030](adrs/adr-0030-ninja-emission-determinism-contract.md) publishes.
  Actions and default targets are sorted the same way, and each of the three
  sorts is the mutation target its property is validated against. Small macros
  reduce formatting boilerplate when writing optional key-value pairs or flags,
  keeping the generator easy to scan.
- Integration tests snapshot the generated Ninja file with `insta` and
  execute the Ninja binary to validate structure and no-op behaviour.
  Serial-ordering tests additionally use real Ninja to prove declaration order,
  failure short-circuiting, shared-work reuse, and unrelated-branch concurrency.
  [ADR-0011](adrs/adr-0011-use-ninja-dyndep-for-serial-dependency-ordering.md)
  records why staged dyndep is used instead of order-only gates, pools, or
  recursive Ninja invocations.
- Backend integration tests can opt into `NETSUKE_REQUIRE_NINJA=1`; in that
  mode the shared test harness treats an unavailable `ninja` executable as a
  failure instead of skipping an integration scenario. CI enables the mode.

## Section 6: Process Management and Secure Execution

The final stage of a Netsuke build involves executing commands. While Netsuke
delegates the core task scheduling and execution to the Ninja binary, it
remains responsible for invoking Ninja correctly and, most importantly, for
ensuring that the commands it generates for Ninja to run are constructed
securely.

### Structured command working directories

RFC 0009 gives structured commands an explicit, capability-checked working
directory. The sequence below shows that resolution and validation happen
before the child process receives its `current_dir`.

For screen readers: The compiler provides a process specification with a
working directory to the action runner. The runner asks the workspace
capability to resolve and validate that directory, receives a
capability-relative directory, spawns the child process with that directory as
its current directory, and receives the process result.

```mermaid
sequenceDiagram
    participant Compiler
    participant ActionRunner
    participant WorkspaceCapability
    participant ChildProcess

    Compiler->>ActionRunner: provide ProcessSpec with cwd
    ActionRunner->>WorkspaceCapability: resolve and validate cwd
    WorkspaceCapability-->>ActionRunner: capability-relative directory
    ActionRunner->>ChildProcess: spawn with current_dir(cwd)
    ChildProcess-->>ActionRunner: process result
```

Figure: Capability-checked working-directory resolution for a structured
command.

### 6.1 Invoking Ninja

Netsuke uses Rust's standard library `std::process::Command` API to configure
and spawn the `ninja` process.[^24] This provides fine-grained control over the
child process's execution environment.

Every invocation is described by a borrowed request bundle rather than a long
parameter list: `NinjaBuildRequest` for a build and `NinjaToolRequest` for
`ninja -t <tool>`. Each names the UTF-8 resolved program, `NinjaProcessOptions`
(an optional UTF-8 working directory and job count), the UTF-8 generated build
file, the targets or tool, a `&CommandEnv` describing the child's environment,
and the `stderr_mode: StderrMode` policy field. `run_ninja_with` and
`run_ninja_tool_with` consume these; the convenience wrappers `run_ninja` and
`run_ninja_tool` live in `runner::ninja::process_adapter`, translate `Cli`
state at the runner boundary, call them with `CommandEnv::inherit()`, and
derive the `stderr_mode` policy from the CLI via
`StderrMode::from_json_enabled(cli.json)`, which is production behaviour.
Process requests never import `Cli`; callers without parser state construct
`NinjaProcessOptions` directly. The CLI parser rejects a non-UTF-8 `--file` or
`--directory` value with a localized diagnostic before configuration merging or
runner setup. The adapter therefore preserves the UTF-8 path values unchanged;
only the `std::process::Command` calls narrow them to `std::path::Path`.

The private `run_ninja_internal` helper takes a `NinjaInternalRequest`, a
clock, and a `configure` closure. The request groups the resolved program,
stderr policy, optional status observer, operation label, and failure-output
capture setting before the closure configures the command.

The command construction follows this pattern:

1. A new `Command` is created via `Command::new(request.program)`. The program
   is *resolved before* the request is built — from the `ninja` default, from
   the `NETSUKE_NINJA` override, or from a path an embedder supplies — and is
   handed to `Command::new` exactly as given. A bare relative name such as
   `ninja` is therefore looked up in the *child's* `PATH`, so a caller that
   must not let an injected `PATH` choose the executable passes an absolute or
   otherwise resolved path.

2. Netsuke-owned Ninja options are followed by a literal `--` before every
   selected build target. For example, a `netsuke build my_target` command
   results in an argument sequence ending
   `-f <generated-build-file> -- my_target`. The terminator keeps configured
   and explicit target names from being parsed as Ninja options; see
   [ADR-0018](adrs/adr-0018-terminate-ninja-options-before-build-targets.md).
   When no targets are selected, the command ends with the generated build file
   and omits the terminator. Flags like `-j` for parallelism are Netsuke-owned
   options.[^8]

3. The working directory for the Ninja process is set using `.current_dir()`.
   When the user supplies a `-C` flag, Netsuke canonicalizes the path and
   applies it via `current_dir` rather than forwarding the flag to Ninja.

4. The request's `CommandEnv` is applied. Overrides are **additive**: each pair
   is written with `Command::env` and nothing is cleared, because Ninja needs
   the ambient environment to function and `env_clear` would make a test
   environment diverge from production in ways unrelated to what the test pins.
   `CommandEnv::inherit()` sets nothing at all, so production spawns exactly
   the environment Netsuke itself received. This is the only supported way to
   vary a child's environment: Netsuke never mutates its own process
   environment to influence a subprocess.

5. Standard I/O streams (`stdin`, `stdout`, `stderr`) are configured using
   `.stdout(Stdio::piped())` and `.stderr(Stdio::piped())`.[^24] This allows
   Netsuke to capture the real-time output from Ninja, which is then streamed
   to the user's console, potentially with additional formatting or status
   updates from Netsuke itself.

Stream routing follows the `stderr_mode` policy carried by the request. Outside
JSON mode (`StderrMode::Forward`) the child's standard output and error are
piped and forwarded to Netsuke's own streams concurrently: stdout is drained on
the main thread while a separate thread forwards stderr, so users see Ninja's
messages as it produces them. No relative ordering is guaranteed between the
two streams. In JSON diagnostics mode the request carries
`StderrMode::Suppress`, which drains both streams to `io::sink()`: stdout
carries only the versioned result document and stderr only the diagnostic
document, keeping both machine-readable. The runner derives the policy from the
CLI's JSON setting via `StderrMode::from_json_enabled(cli.json)`; the process
layer consumes the request's `stderr_mode` field and never re-derives it.

A non-zero exit status or a failure to spawn the process is classified at the
operation that produced it. The process core returns
`NinjaInvocationError::{Spawn, Exit, Io}` to the runner, which maps a spawn or
exit failure to its own diagnostic and attaches invocation context only to the
unclassified I/O case. An `io::ErrorKind` cannot separate a failed launch from
another `NotFound` source, which is why the classification is made where the
operation is known rather than reconstructed from the error kind.

The public process helpers keep their `io::Result` contracts by converting the
typed failure back: a spawn failure returns its original error, so `kind()` and
`raw_os_error()` are unchanged, and an exit failure keeps the legacy
`ninja exited with …` text. The runner's diagnostics are distinct for the two
faults. A launch failure names the program Netsuke tried to run and offers the
installation and `NETSUKE_NINJA` remedies. An exit failure reports Ninja's
status and names the tool when the operation was not `build`. Neither summary
repeats the temporary build file, because that path identifies Netsuke's own
implementation detail rather than the fault.

The exit summary renders the status through the command layer's existing
`stdlib.command.exit_status_suffix` and `stdlib.command.signal_suffix`
catalogue entries rather than embedding `ExitStatus`'s `Display`. That text is
English-only and platform-defined — Unix says "exit status" and Windows says
"exit code" — so echoing it would leave an untranslated fragment inside every
localized summary and word it differently per platform. The raw status text
survives in the cause chain, where the legacy `ninja exited with …` wording is
preserved.

The `ninja_subprocess` span and its spawn and exit events carry
`env_override_count` and `path_overridden`, derived from the prepared
`Command`, so an environment-caused failure is diagnosable from the logs alone.
Neither field names a variable or discloses a value, because overrides may
carry secrets; `CommandEnv`'s own `Debug` output honours the same contract.
Whether an override *is* `PATH` follows the target's naming rules — exact on
Unix, where `Path` is a different variable, and case-insensitive on Windows,
where it is not — and `CommandEnv` replaces same-key overrides by the same
rule, so its view of the environment always matches the child's.

The developers' guide documents the module layout and the `PATH` composition
helper under "Module: `runner::process::environment`".

Integration-test support finds the already-built `netsuke` executable before
spawning it. Its locator derives an ordered candidate list from the test
executable's layout and injected `CARGO_TARGET_DIR`, then selects the first
existing candidate. The property tests construct the filesystem layout and the
expected result independently, so they validate both successful selection and
the diagnostic that records every attempted candidate.

For screen readers: The following sequence shows a property test creating
candidate paths, asking the locator to inspect them in order, and comparing the
result with its independently reconstructed expectation. When a candidate
exists, the locator returns the first matching path. When none exists, it
returns a diagnostic listing every candidate it checked.

```mermaid
sequenceDiagram
    participant PropertyTest
    participant Locator
    participant Filesystem
    participant Diagnostic

    PropertyTest->>Filesystem: create candidate paths from generated layout
    PropertyTest->>Locator: netsuke_executable_from()
    Locator->>Filesystem: check candidates in lookup order
    Filesystem-->>Locator: candidate presence
    alt executable candidate exists
        Locator-->>PropertyTest: first matching path
    else no candidate exists
        Locator->>Diagnostic: build missing-candidate diagnostic
        Diagnostic-->>PropertyTest: missing diagnostic
    end
    PropertyTest->>PropertyTest: verify independently reconstructed result
```

Figure: Property-based test support resolves the first executable candidate or
reports every missing candidate.

### 6.2 The Criticality of Shell Escaping

A primary security responsibility for Netsuke is the prevention of command
injection attacks. The `command` strings defined in a user's `Netsukefile` are
templates. When Netsuke substitutes variables like file paths into these
templates, it is imperative that these substituted values are treated as
single, literal arguments by the shell that Ninja ultimately uses to execute
the command.

Without proper escaping, a malicious or even accidental filename like
`"my file; rm -rf /;.c"` could be interpreted as multiple commands, leading to
catastrophic consequences.

For this critical task, the recommended crate is `shell-quote` for POSIX and
explicit Windows Bash routes. It offers a more robust and flexible API than
other crates such as `shlex` for producing shell-safe arguments.[^22] Those
routes use its `QuoteRefExt::quoted` method with `Sh` mode, producing
POSIX-compatible quoted path arguments before the command is hashed. The
default Windows PowerShell route instead emits paths as PowerShell
single-quoted literals and doubles embedded apostrophes. This automatic quoting
applies only to Netsuke-owned `{{ ins }}` and `{{ outs }}` substitutions;
arbitrary Jinja values and handwritten shell fragments remain the manifest
author's responsibility. Unmatched-backtick checks and `shlex` command
validation apply only to POSIX and Bash routes. PowerShell backticks are escape
characters, so a marker immediately after one is rejected.

### 6.3 Implementation Strategy

The command interpolation logic in `src/ir/cmd_interpolate/mod.rs` prepares one
quoted input/output binding set per recipe and applies it to each scalar or
list entry. The first rendering stage converts delayed `{{ ins }}` and
`{{ outs }}` markers into the `INS_TOKEN` and `OUTS_TOKEN` internal tokens. The
later interpolation stage lowers those internal tokens everywhere. `$in`,
`$out`, `$ins`, and `$outs` are shell variables in every recipe and remain
unchanged until Ninja escaping. Command lowering encodes POSIX path text for
its active quote context and rejects markers in backticks or command
substitutions. PowerShell command and script lowering share the
`SubstitutionTraversal`, which permits markers only at unquoted sites and
rejects markers in quoted strings, here-strings, `$()`, or immediately after a
backtick. PowerShell scripts do not treat comments as inert regions: plain
line-comment text leaves later markers eligible for interpolation, while
scanner-sensitive syntax after a comment boundary or any mid-token `#` can make
later markers fail closed. This includes a block-comment opener, quotes,
backticks, or substitution syntax; a compact comment after a static member
access such as `[string]::Empty#` counts as a mid-token hash. In particular, an
apostrophe in a comment may make a later marker fail closed. POSIX and Bash
script lowering retains comments and multiline shell syntax and uses the
script-only `ScriptSubstitutionTraversal`; it encodes markers for unquoted,
single-quoted, and double-quoted sites while rejecting protected command
substitutions. The PowerShell comment-boundary recognizer keeps binary and
hexadecimal radix prefixes paired with their digit bases in a private enum
owned by the numeric literal scanner. Only that scanner selects the enum when
validating a token; the type is not a shared shell API, and scanner callers
compose character boundaries rather than passing arbitrary prefix/base strings.
PowerShell also rejects markers in raw native-command arguments after an
unquoted `--%` until a newline or pipeline; a semicolon does not end that
region. Pipeline detection models ASCII double quotes only; a single quote,
backtick, or typographic quote in the raw region makes later markers fail
closed. The private `PowerShellLexicalState` in
`src/ir/cmd_interpolate/substitution/powershell/lexical/mod.rs` tracks
here-string bodies, block-comment state, and typographic-quote fail-closed
state, while `PowerShellStopParsingState` tracks raw native-command arguments.
These helpers are not a general PowerShell parser or a shared shell API. Longer
identifiers such as `$input` and non-placeholder text inside backticks remain
unchanged.

A shared PowerShell `command:` list is scanned as the one script PowerShell
parses, not as independent entries. Each entry must end at a neutral lexical
boundary, so an entry that leaves a quoted string, here-string, block comment,
or `$()` substitution open, or that ends in a backtick escape, is rejected
before its successor's path literal can be reclassified inside that region. The
diagnostic names the entry and the region code, and it points the author at
closing the region or merging the entry with its successor. Isolated entries
are already separate scripts and keep their per-entry interpolation, but
isolation does not repair an incomplete entry: each isolated entry must be
syntactically complete on its own. Because PowerShell starts a block comment
only where a token can begin, a `<#` inside an argument token is literal text,
and the scanner fails closed rather than hiding the quoted sections around it.
Escape state participates in that boundary: a backtick keeps the character
after it inside the current argument token, so a `<#` after an escaped
separator is not a comment opener and likewise fails closed. A `<` that a
backtick escapes is copied as argument text, and a `#` after an escaped
separator starts no line comment, so the text after either remains argument
text. A completed block comment counts as whitespace, so a `#` or `<#`
immediately after `#>` starts a comment of that kind. The check is deliberately
a boundary check over the regions the scanner models, not a complete PowerShell
parser; RFC 0036 carries the longer-term harmonization under version-matched
grammar.

In `command:` recipes on the POSIX and Bash routes, unbalanced backticks or
command text that `shlex` cannot parse produce an IR error before an action is
hashed; `script:` recipes and the PowerShell route are outside that check.
Ninja generation then receives fully expanded command text and is responsible
only for preserving the scalar form or constructing the list-entry shell
boundaries.

[ADR-0027](adrs/adr-0027-command-placeholder-contract.md) settles which parts
of this behaviour are promises: the marker invariant is contractual, the
odd-backtick parity check is a conservative check that may widen without that
being a breaking change, and the `shlex` accepted set is not a stability
commitment. `{{ ins }}` and `{{ outs }}` are the only markers, identically in
both recipe kinds, following
[ADR-0034](adrs/adr-0034-preserve-script-in-and-out-as-shell-variables.md).

### 6.4 Automatic Security as a "Friendliness" Feature

The concept of being "friendlier" than `make` extends beyond syntactic sugar to
encompass safety and reliability. A tool that is easy to use but exposes the
user to trivial security vulnerabilities is fundamentally unfriendly. In many
build systems, the burden of correct shell quoting falls on the user, an
error-prone task that requires specialized knowledge.

Netsuke's design makes identified path substitution safe by default. Netsuke
applies shell-specific quoting to Netsuke-owned `{{ ins }}` and `{{ outs }}`
marker substitutions before action hashing and Ninja synthesis; PowerShell
markers are accepted only at unquoted sites. Arbitrary Jinja values and
handwritten shell fragments remain the manifest author's responsibility. POSIX
and explicit Bash routes use `shell-quote` during IR command lowering, while
the default Windows PowerShell route uses single-quoted path literals with
doubled apostrophes. This protects users from a common and dangerous class of
errors by default. The approach embodies a deeper form of user-friendliness:
one that anticipates and mitigates risks on the user's behalf.

## Section 7: A Framework for Friendly and Actionable Error Reporting

A key differentiator for a "friendly" tool is how it communicates failure.
Cryptic, unhelpful error messages are a major source of frustration for
developers. Netsuke's error handling framework is designed to provide messages
that are clear, contextual, and actionable.

### 7.1 Error Handling Philosophy

Errors are not exceptional events; they are an expected part of the development
workflow. Every error reported by Netsuke to the user must strive to answer
three fundamental questions:

1. **What** went wrong? A concise summary of the failure (e.g., "YAML parsing
   failed," "Build configuration is invalid").

2. **Where** did it go wrong? Precise location information, including the file,
   line number, and column where applicable (e.g., "in `Netsukefile` at line
   15, column 3").

3. **Why** did it go wrong, and what can be done about it? The underlying cause
   of the error and a concrete suggestion for how to fix it (e.g., "Cause:
   Found a tab character, which is not allowed. Hint: Use spaces for
   indentation instead.").

### 7.2 Crate Selection and Strategy: `anyhow`, `thiserror`, and `miette`

Netsuke uses a two-tier error architecture:

1. `anyhow` captures internal context as errors propagate through the
   application.
2. `miette` renders user-facing diagnostics and **is not optional**. All
   surface errors must implement `miette::Diagnostic` so the CLI can present
   spans, annotated source, and helpful suggestions.

This hybrid strategy is common in the Rust ecosystem and provides both rich
context and polished user output.[^27]

- `thiserror`: This crate is used *within* Netsuke's internal library modules
  (e.g., `parser`, `ir`, `ninja_gen`) to define specific, structured error
  types. The `#[derive(Error)]` macro reduces boilerplate and allows for the
  creation of rich, semantic errors.[^29]

Rust

```rust
// In src/ir/graph/error.rs use thiserror::Error; use camino::Utf8PathBuf;

#[derive(Debug, Error)]
pub enum IrGenError {
    #[error("rule '{rule_name}' referenced by target '{target_name}' was not found")]
    RuleNotFound { target_name: String, rule_name: String },

    #[error("multiple rules for target '{target_name}': {rules:?}")]
    MultipleRules { target_name: String, rules: Vec<String> },

    #[error("No rules specified for target {target_name}")]
    EmptyRule { target_name: String },

    #[error("duplicate target outputs: {outputs:?}")]
    DuplicateOutput { outputs: Vec<String> },

    #[error("circular dependency detected: {cycle:?}")]
    CircularDependency {
        cycle: Vec<Utf8PathBuf>,
        missing_dependencies: Vec<(Utf8PathBuf, Utf8PathBuf)>,
    },

    #[error("failed to serialize action: {0}")]
    ActionSerialisation(#[from] serde_json::Error), }
```

- `anyhow`: Used in the main application logic (`main.rs`) and at the
  boundaries between modules. `anyhow::Result` wraps any error implementing
  `std::error::Error`.[^30] The `?` operator provides clean propagation, while
  `.context()` and `.with_context()` attach high-level explanations as errors
  bubble up.[^31]

- `miette`: Presents human-friendly diagnostics, highlighting exact error
  locations with computed spans. Every diagnostic must retain `miette`'s
  `Diagnostic` implementation as it travels through `anyhow`.

#### Canonical pattern: `YamlDiagnostic`

`YamlDiagnostic` is the reference implementation of a Netsuke diagnostic. It
wraps `yaml-rust` errors with annotated source, spans, and optional help text:

```rust
#[derive(Debug, Error, Diagnostic)]
#[error("{message}")]
#[diagnostic(code(netsuke::yaml::parse))]
pub struct YamlDiagnostic {
    #[source_code]
    src: NamedSource<String>,
    #[label("parse error here")]
    span: Option<SourceSpan>,
    #[help]
    help: Option<String>,
    #[source]
    source: YamlError,
    message: String,
}

#[derive(Debug, Error, Diagnostic)]
pub enum ManifestError {
    #[error("manifest parse error")]
    #[diagnostic(code(netsuke::manifest::parse))]
    Parse {
        #[source]
        #[diagnostic_source]
        source: Box<dyn Diagnostic + Send + Sync + 'static>,
    },
}
```

`ManifestError::Parse` boxes the diagnostic to preserve the rich error so
`miette` can show the offending YAML snippet. All new user-facing errors with
source context must follow this model.

Common use cases requiring `miette` diagnostics include:

- YAML parsing errors.
- Jinja template rendering failures with line numbers and context.
- Any scenario where highlighting spans or providing structured help benefits
  the user.

Although `src/diagnostics.rs` is currently unused, it contains prototypes for
`miette` patterns and remains a valuable reference. Future diagnostics should
mirror the `YamlDiagnostic` approach by implementing `Diagnostic`, providing a
`NamedSource`, a `SourceSpan`, and actionable help text.

### 7.3 Error Handling Flow

The flow of an error from its origin to the user follows a clear path of
enrichment:

1. A specific, low-level error occurs within a module. For instance, the IR
   generator detects a missing rule and creates an `IrGenError::RuleNotFound`.
   Likewise, the Ninja generator returns `NinjaGenError::MissingAction` when a
   build edge references an undefined action, preventing panics during file
   generation.

2. The function where the error occurred returns
   `Err(IrGenError::RuleNotFound {... }.into())`. The `.into()` call converts
   the specific `thiserror` enum variant into a generic `anyhow::Error` object,
   preserving the original error as its source.

3. A higher-level function in the call stack, which called the failing function,
   receives this `Err` value. It uses the `.with_context()` method to wrap the
   error with more application-level context. For example:
   `ir::from_manifest(ast)`
   `.with_context(|| "Failed to build the internal build graph from the manifest")?`
    .

4. This process of propagation and contextualization repeats as the error
   bubbles up towards `main`. Use `anyhow::Context` to add detail, but never
   convert a `miette::Diagnostic` into a plain `anyhow::Error`--doing so would
   discard spans and help text.

5. Finally, the `main` function receives the `Err` result and hands it to
   `human_diagnostics::handle_failure`, which is the single human-mode
   reporting boundary. It selects the most specific diagnostic the chain
   contains — a `RunnerError`, then the first `ManifestError`, then a
   `miette::Report` — and renders that one with `miette`'s graphical handler:
   the diagnostic's own message, code, cause chain, help text, and — where it
   supplies one — its rule-reference URL. A rendered diagnostic replaces the
   contextual summary rather than following it when it renders a labelled
   snippet of the file, because the snippet names the artefact and printing
   both repeats it.

   Both a source and a label are required. `miette` returns from
   `render_snippets` without drawing anything when a diagnostic supplies no
   label, so a `#[source_code]` alone never prints its file name; the predicate
   is "has a source and at least one label", searched down the
   `diagnostic_source` chain because `ManifestError::Parse` is the selected
   wrapper and the labelled `YamlDiagnostic` sits beneath it. Judging on the
   source alone would drop the context line for a diagnostic that never showed
   the path, leaving the failure naming no file. The predicate is structural
   rather than textual, so the decision does not depend on a localized string.

   A schema-version rejection supplies neither half: its message names the
   declaration and the supported schema but never the file, so it keeps the
   contextual summary above it and a refusal stays attributable in a project
   with several manifests. A failure carrying no selected diagnostic keeps its
   `anyhow` context line and adds the ordinary causes beneath it. That is the
   graph, rejected interpolation, and Ninja-synthesis path: those errors carry
   no `miette` diagnostic. The fallback renders `err.chain().skip(1)` as a
   private `CauseChain` diagnostic, using each cause's `Display` text rather
   than the alternate `{:#}` form and exposing the next cause through
   `source()`, so `miette` draws the same chain it draws for a diagnostic that
   declares its own source. A cause equal to the outer message or to its
   predecessor is dropped, so one fault yields one line and a restated summary
   adds nothing. JSON mode already reports those messages in `causes`, and both
   modes therefore agree at the same depth; `IrGenError` and `NinjaGenError`
   gain no selection branch.

   The fallback widens how much human output shows, not what any one message
   may contain. It renders the same causes JSON mode reports, so the two modes
   agree at the same depth and the disclosure boundary is the message text
   itself. That matters because `env()` runs while the manifest is rendered:
   any cause that quoted a rendered recipe could carry a value the operator
   permitted. Interpolation rejections therefore name the failed syntax — an
   unmatched backtick, a marker in a protected region, an unmodelled heredoc
   delimiter — and never quote the command. `IrGenError::InvalidCommand`
   retains the rejected command for callers that inspect it. Its static English
   `reason` remains a fixed programmatic field, while the displayed cause is a
   variable-free Fluent message rendered with the outer localizer. `Display`
   uses that localized message alone; the rejected command is never a message
   argument and cannot reach either output mode. A resource budget rejects with
   a constant-size `RunnerError` before a report is built, and a blocked
   `env()` lookup reports a fixed message without the variable's name or value.
   A missing manifest is itself a `RunnerError`, so it prints its diagnostic
   code and recovery help rather than a bare context line. A
   circular-dependency failure keeps a separate branch that prints the bounded
   cycle rendering and logs a fixed `error_kind` category, so manifest target
   names stay out of tracing events.

   Links are disabled in the graphical handler even though every
   `netsuke check` finding supplies a URL: `miette` emits OSC 8 hyperlinks
   whenever a diagnostic supplies one, and that happens under a monochrome
   theme too, which would put terminal control sequences into redirected
   `stderr`. The URL is still printed as plain text after the code.

   The glyph theme is derived from the already-resolved `OutputPrefs` rather
   than read from the process environment, so the human path selects the same
   Unicode or ASCII glyph set as the rest of the CLI and stays callable from an
   in-process test.

For automation use cases, Netsuke supports a root `--json` flag layered through
OrthoConfig as `--json`, `NETSUKE_JSON`, and `json = true`. When enabled, every
invocation emits exactly one versioned JSON document: on success, a result
document on `stdout`; on failure, a diagnostic document on `stderr`. Both
documents share `schema_version = 1` and a `generator` object of `name` and
`version`:

- The success result document carries a `result` object of `command` and
  (optionally) `content`--the generated artefact, such as the Ninja text from
  `generate`, when the command would otherwise write it to stdout.
- The failure diagnostic document carries a `diagnostics` array of entries
  containing `message`, `code`, `severity`, `help`, `url`, `causes`, `source`,
  `primary_span`, `labels`, and `related`. The JSON adapter shares one 256 KiB
  snippet allowance across related errors and across passing check findings. It
  charges each occurrence before JSON escaping, caps each at 1024 bytes on a
  UTF-8 boundary, and shares primary text through Serde’s `rc` support within
  the synchronous renderer. Only the last readable primary appears in
  `primary_span`. Replacing it releases the charge for its duplicate. The
  original still appears in `labels`. The allowance excludes messages, label
  names, source names, structural JSON overhead and the final output buffer.

The adapter borrows the covered text when calculating end positions, so this
calculation needs no temporary copy of the full span. The snippet allowance
applies after `SourceCode::read_span`. Miette 7.6.0's `String` implementation
scans the source prefix and lends the resulting bytes. Other source providers
may allocate or scan differently. The allowance does not bound those reads or
the cost of validating and walking the labelled text. The
[check renderer](netsuke-linter-design.md) indexes the manifest once and shares
borrowed source measurements across adjacent identical labels.

Design decisions for this mode:

- Netsuke owns the schema rather than exposing `miette`'s raw JSON formatter,
  so compatibility can be documented and guarded by snapshot tests.
- JSON mode reserves its output stream for one machine-readable document only.
  Progress updates, verbose timing summaries, emoji prefixes, and tracing logs
  are suppressed while the mode is active.
- Outside JSON mode, `stdout` semantics do not change. Commands such as
  `generate` keep streaming their normal artefacts to `stdout`; in JSON mode
  that generated content is carried in the success result document's `content`
  field instead.
- Early startup failures honour only the CLI flag and environment variable.
  Configuration files cannot request JSON for errors raised while those same
  files are still being located or parsed.

### 7.4 Table: Transforming Errors into User-Friendly Messages

This table provides a specification for the desired output of Netsuke's error
reporting system, contrasting raw, unhelpful messages with the friendly,
actionable output that the implementation should produce.

| Error Type | Poor Message (Default)                                                               | Netsuke's Friendly Message (Goal)                                                                                                                                               |
| ---------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| YAML Parse | (line 15, column 3): Found a tab character where indentation is expected             | Error: Failed to parse 'Netsukefile'. Caused by: Found a tab character. Hint: Use spaces for indentation instead of tabs.                                                       |
| Validation | thread 'main' panicked at 'Rule not found'                                           | Error: Build configuration is invalid. Caused by: Target 'my_program' uses a rule named 'link-program' which is not defined in the 'rules' section.                             |
| Execution  | ninja: error: 'main.o', needed by 'my_program', missing and no known rule to make it | Error: Build failed during execution. Caused by: Ninja could not build target 'my_program' because its dependency 'main.o' is missing. Hint: Ensure a target produces 'main.o'. |

## Section 8: Command-Line Interface (CLI) Design

The command-line interface is the user's entry point to Netsuke. A
well-designed CLI is essential for a good user experience. It should be
intuitive, self-documenting, and consistent with the conventions of modern
command-line tools.

### 8.1 Crate Selection: `clap`

The CLI for Netsuke will be built using the `clap` (Command Line Argument
Parser) crate, specifically leveraging its `derive` feature. `clap` is the de-
facto standard for building rich, professional CLIs in Rust. It automatically
generates parsing logic, help messages, version information, and shell
completions from simple struct definitions. Its integration with error handling
frameworks like `anyhow` is seamless, making it the ideal choice.[^32]

### 8.2 CLI Structure and Commands

The CLI's structure will be defined using a set of structs annotated with
`clap`'s derive macros. This provides a single, clear source of truth for the
entire CLI specification.

`Cli.file` and `Cli.directory` accept only UTF-8 paths. Non-UTF-8 CLI values
fail during parsing before configuration merge or runner setup.

Rust

```rust
use camino::Utf8PathBuf;
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli { /// Path to the Netsuke manifest file to use.
    #[arg(short, long, value_name = "FILE", default_value = "Netsukefile")]
    file: Utf8PathBuf,

    /// Change to this directory before doing anything.
    #[arg(short = 'C', long, value_name = "DIR")]
    directory: Option<Utf8PathBuf>,

    /// Set the number of parallel build jobs.
    #[arg(short, long, value_name = "N")]
    jobs: Option<usize>,

    /// Enable verbose diagnostic logging and completion timing summaries.
    #[arg(short, long)]
    verbose: bool,

    #[command(subcommand)]
    command: Option<Commands>, }

#[derive(Subcommand)]
enum Commands { /// Build specified targets (or default targets if none are
given). /// This is the default subcommand. Build(BuildArgs),

    /// Remove build artefacts and intermediate files. Clean,

    /// Display the build dependency graph in DOT format for visualization.
    Graph,

    /// Write the Ninja manifest to `FILE` without invoking Ninja.
    ///
    /// Use `-` to write the generated Ninja file to stdout instead of
    /// persisting it to disk.
    Manifest {
    /// Output path for the generated Ninja file.
        #[arg(value_name = "FILE")]
        file: PathBuf, }, }

#[derive(Args)]
struct BuildArgs { /// Write the generated Ninja manifest to this path and
retain it.
    #[arg(long, value_name = "FILE")]
    emit: Option<PathBuf>,

    /// A list of specific targets to build. targets: Vec<String>, }
```

*Note: The* `Build` *command is wrapped in an* `Option<Commands>` *and will be
treated as the default subcommand if none is provided, allowing for the common*
`Netsuke [targets...]` *invocation.*

### 8.3 Command Behaviour

The behaviour of each subcommand is clearly defined:

- `Netsuke build [--emit FILE] [targets...]`: This is the primary and default
command. It executes the full six-stage pipeline: Manifest Ingestion, Initial
YAML Parsing, Template Expansion, Deserialization & Final Rendering, IR
Generation & Validation, and Ninja Synthesis & Execution. By default the
generated Ninja file is written to a securely created temporary location and
removed after the build completes. Supplying `--emit FILE` writes the Ninja
file to `FILE` and retains it. If no targets are provided on the command line,
the targets listed in the `defaults` section of the manifest are built.

- `Netsuke clean`: This command provides a convenient way to clean the build
  directory. It will invoke the Ninja backend with the appropriate flags, such
  as `ninja -t clean`, to remove the outputs of the build rules.

- `Netsuke graph [--html] [--output FILE]`: This command is an introspection
  and debugging tool. It executes the manifest pipeline up to and including IR
  generation and then renders the build graph in-process. With no flags it
  writes a Graphviz DOT document to stdout. `--output FILE` writes the artefact
  to disk; the `-` sentinel selects stdout explicitly. `--html` produces a
  self-contained, offline-safe HTML document with a server-rendered SVG, an
  accessible textual outline, and a `<noscript>` fallback. The renderer
  adapters consume a canonical [`GraphView`](../src/graph_view/mod.rs)
  projection of [`BuildGraph`](../src/ir/graph/mod.rs); the command uses the
  crate-internal borrowed `CommandGraphView` over the same sorted contract,
  while library callers keep the owned `GraphView`. Deterministic output is
  guaranteed because the projection sorts every collection at the IR boundary.
  Projection and publication are bounded: the dependency/output cross product
  is measured before it is expanded and refused above fixed edge, reference,
  and byte ceilings, and rendered DOT, HTML, and JSON artefacts are buffered
  under fixed byte ceilings. The ceilings bound the expanded allocation rather
  than remove it: a manifest below them may still materialize many edges, but
  never an unbounded graph or artefact. `HtmlRenderer` applies the same edge
  and reference limits before layout to the view it is given, so they also bind
  library callers that render a `GraphView` directly. It counts what the view
  holds, whereas the command counts the projection before duplicates are
  merged, so the command can refuse a graph whose finished view is small enough
  to render. The text and artefact byte ceilings apply only to the command.
  Ninja is not invoked.

- `netsuke generate`: This command performs the pipeline up to Ninja synthesis
  and writes the resulting Ninja file to stdout without invoking Ninja.
  Supplying `--output FILE` writes the generated Ninja file to `FILE` instead.

### 8.4 Design Decisions

The parser-facing `Cli` type is now defined in `src/cli/command.rs`, with the
localisation-aware parsing entry point in `src/cli/parser/mod.rs` and the
runtime preference accessors in `src/cli/preferences.rs`, while layered
configuration lives in a dedicated `CliConfig` struct derived with OrthoConfig
in `src/cli/config/mod.rs`. The top-level `src/cli/mod.rs` module re-exports
that public CLI surface. This separation keeps parsing, configuration
discovery, and runtime command selection as distinct concerns while preserving
the existing command syntax. Invoking `netsuke` with no explicit subcommand
still resolves to `build`, and the `build` command can now take default `emit`
and `targets` values from `[cmds.build]` in configuration files or
`NETSUKE_CMDS__BUILD__*` environment variables. Explicit CLI targets or
`--emit` values still override those defaults.

Configuration is layered in the order defaults -> configuration files ->
environment variables -> CLI overrides. Explicit discovery honours
`NETSUKE_CONFIG`; environment variables use the `NETSUKE_` prefix with `__` as
a nesting separator. The schema now explicitly covers verbosity, locale, fetch
policy, and build defaults alongside four typed output policies: `color` (auto
| always | never), `emoji` (auto | always | never), `progress` (auto | always |
never), and `accessibility` (auto | on | off). Each policy is validated during
configuration merge, so an unrecognized enum value from any layer is rejected
early rather than silently ignored. The `json` setting selects machine-readable
output: each invocation emits one versioned result document on success or one
versioned diagnostic document on failure.

#### Configuration observability

Configuration loading remains a plain query. The application-owned recorder
boundary in `src/observability/mod.rs` composes instrumentation at the CLI
root, around the diagnostic-mode resolution and full-merge queries;
configuration loading itself does not install a recorder or emit metrics. The
process-wide recorder is installed by the application after tracing is ready,
while tests use local recorders.

The metric vocabulary keeps labels bounded: `config_load_total` uses only
`phase` (`diag_mode` or `merge`) and `outcome` (`success` or `failure`), while
`config_load_duration_seconds` uses only `phase`. Paths, configuration values,
and error text are not metric labels. At command completion, a verbose
human-mode run drains and logs an aggregate `metrics snapshot`. After a
successful configuration merge, merged verbosity gates that snapshot; a
pre-merge failure uses parsed CLI verbosity. JSON mode suppresses tracing,
including the snapshot, so its diagnostic document remains uncorrupted.

Deferred configuration-discovery tracing retains only correlation hashes and
presence bits for path metadata so events can be replayed after discovery.
Those deferred trace events never retain or emit filenames or raw paths.

The application-owned `MergeObserver` seam receives bounded `MergeEvent` values
returned alongside the merge result by
`merge_with_cached_file_layers_with_observer`. Production replays those events
through `TracingMergeObserver` from `config_load::resolve_configuration`;
callers that use the ordinary `merge_with_config*` or
`merge_with_cached_file_layers` query APIs receive no observation effects.
Callers that need merge events may replay them through their own observer, but
the event surface excludes raw configuration values and paths. CLI events
contain override keys only; file-layer events use bounded path hashes;
validation events use fixed `key` and `reason` fields. The application adjusts
its tracing filter before this merge and turns it off for JSON diagnostics,
preserving machine-readable stderr.

CLI help and clap errors are localized via Fluent resources; locale resolution
is handled in `src/locale/resolution.rs` in two phases. Before the
configuration merge, `startup_localizer` (`src/main.rs`) resolves the locale
used for help and clap errors, with the precedence `--locale` ->
`NETSUKE_LOCALE` -> system locale -> `en-US`; configuration cannot take part
here because it has not been read yet. After the merge, `configure_runtime`
resolves the locale again, this time for runtime diagnostics and progress, and
this phase can honour a configuration file's `locale` setting. System locale
strings are normalized by stripping encoding suffixes (such as `.UTF-8`),
removing variant suffixes (such as `@latin`), and replacing underscores with
hyphens before validation.

Startup diagnostics are buffered rather than written. The locale is resolved
before the command line is parsed, so a fallback can be reported before the
effective diagnostic mode is known, and the JSON diagnostic document is written
to stderr — an eagerly emitted warning could corrupt it. `StartupWriter` in
`src/startup_tracing/mod.rs` therefore holds startup tracing until the mode is
settled. `settle_startup_diagnostics` in `src/main.rs` then releases the buffer
to stderr in human mode, or discards it in JSON mode so that stderr carries a
single diagnostic document. Settlement happens after the JSON mode is resolved
but before the configuration merge, so a human-mode warning still precedes any
configuration processing, and on the paths where clap terminates the process it
happens before that exit. The buffer is bounded: it keeps the earliest bytes,
appends a truncation marker once, and drops the remainder, so its size never
depends on how much a run emits.

Configuration-load observability belongs to the application composition root;
this decision is recorded in
[ADR-0013](adrs/adr-0013-application-owned-configuration-observability.md).
`config_load::resolve_configuration` owns the startup-attempt measurement: it
resolves diagnostic mode with `cli::resolve_json_and_layers_outcome_with_env`,
then replays the outcome's deferred diagnostics and passes the cached layers to
`cli::merge_with_cached_file_layers_with_observer`. That query returns bounded
merge events alongside the result, which `config_load::resolve_configuration`
replays through `cli::TracingMergeObserver`. The ordinary query functions do
not install a recorder or emit tracing. `src/observability/mod.rs` owns the
phase recorder and bounded phase/outcome vocabulary, while
`src/config_load/mod.rs` owns the startup-attempt series. The application
installs an in-process `DebuggingRecorder`; it does not open a metrics listener
as a side effect of a command invocation.

Metric labels are closed sets: phase-level series use `diag_mode` or `merge`,
and both phase-level and startup-attempt counters use `success` or `failure`.
Recorder-snapshot tests assert these labels through the same closed phase and
outcome vocabulary. The startup-attempt duration has no labels. Paths,
configuration values, and formatted source errors remain in user-facing
diagnostics where appropriate; they must not become metric labels. When a run
reaches configuration loading, the recorder emits its aggregate snapshot only
for verbose runs, after command completion or a configuration-load exit. The
full metric names, phase boundaries, and test-recorder rules are documented in
the configuration-load observability section of the
[developer's guide](developers-guide.md).

`src/locale/catalogues.rs` is the authoritative registry of shipped catalogues.
A `define_locales!` macro embeds `locales/<tag>/messages.ftl` for each declared
tag, so a registry entry without a catalogue fails to compile. Every other
surface reads that registry rather than repeating the list: the build-time
audit, the `cargo:rerun-if-changed` directives, and the packaging smoke test.
`Cargo.toml`'s `package.metadata.ortho_config.locales` array is a place the
list is necessarily duplicated, because Cargo metadata cannot call into Rust;
the build audit therefore compares it against the registry and fails on drift.
`tests/locale_registry_tests.rs` is the deliberate exception: its
`EXPECTED_SHIPPED_TAGS` constant writes out the shipped locale set by hand
rather than deriving it from the registry, because a test that reads the
registry and asserts the registry against itself can only confirm the registry
agrees with itself — it cannot catch an accidental addition or removal. That
list is therefore an independent statement of intent, kept in step with the
registry by deliberate edit.

Catalogue selection matches the exact BCP 47 tag first. When no catalogue
carries that tag, resolution consults the per-language fallback rules recorded
in the registry, then the sole catalogue for that language, and finally
`en-US`. The rules exist so that variants which differ in substance stay
distinct rather than collapsing onto a generic language catalogue: `es-419`
serves Latin American regions while `es-ES` serves Spain, `pt-BR` and `pt-PT`
never share, and `zh-Hans` and `zh-Hant` are selected by script or by the
script a region conventionally uses. English outside the United States prefers
the `en-GB` copy, and the bare `no` macrolanguage tag resolves to `nb`. The
[translator guide](translators-guide.md) states the same policy for translators.

Runtime diagnostics (for example manifest parsing, stdlib template errors, and
runner failures) use the same Fluent localizer so the locale selection is
consistent across user-facing output. The build-time audit in
`build_l10n_audit/` validates every declared locale: it rejects catalogues that
omit a declared key, carry a key beyond the declared set, or interpolate a
different set of variables from the English source catalogue. Missing or
drifted strings therefore fail CI before release. CLI execution and dispatch
live in `src/runner/mod.rs`, keeping `main.rs` focused on parsing. Process
management and Ninja invocation live in the process module; argument redaction
is implemented in `src/runner/process/redaction.rs`, and temporary-file helpers
are in `src/runner/process/file_io.rs`. The `src/runner/process/mod.rs` module
owns the process-module composition boundary and re-exports selected APIs,
allowing the runner entry point to delegate low-level concerns. The working
directory flag mirrors Ninja's `-C` option but is resolved internally: Netsuke
runs Ninja with a configured working directory and resolves relative output
paths (for example `generate --output`) under the same directory so behaviour
matches a real directory change. Error scenarios are validated using clap's
`ErrorKind` enumeration in unit tests and via rstest-bdd behavioural
steps/scenarios.

Real-time stage reporting now uses a six-stage model in `src/status/mod.rs`
backed by `indicatif::MultiProgress` for standard terminals. The reporter keeps
one persistent summary line per stage and updates each line through localized
state labels (`pending`, `in progress`, `done`, `failed`) plus localized stage
text. During Stage 6, Netsuke parses Ninja status lines of the form
`[current/total] ...` and emits localized task progress updates. It retains a
fixed, bounded number of bytes for each candidate line. An oversized line is
ignored for progress purposes until its newline, while every byte continues to
the user's standard output; parsing resumes on the next line. The parser
recognizes Ninja's default `[current/total] description` status shape.
Customized templates that preserve that shape update progress; unsupported
shapes degrade to no task-progress updates. Parsed updates are monotonic:
malformed lines, regressive counts, and total-mismatch lines are ignored to
avoid noisy or inconsistent progress state. Task updates fall back to textual
output when stdout is not a teletype terminal (TTY), ensuring deterministic
continuous integration (CI) logs; accessible mode always uses textual output.
Accessible output remains text-first and static; it does not animate. The
standard reporter is configurable through OrthoConfig layering via
`progress: ProgressPolicy` (auto, always, or never), resolved from `--progress`,
`NETSUKE_PROGRESS`, or a config file, with accessible mode taking precedence
when enabled. Verbose mode (`--verbose` through OrthoConfig layers) wraps the
resolved reporter with a timing recorder that emits a localized completion
summary on successful runs:

- `Stage timing summary:`
- one line per completed stage (`- Stage N/6: ...: 12ms`)
- `Total pipeline time: ...`

Timing summaries are completion diagnostics. They are suppressed when verbose
mode is off and also suppressed on failed runs so failures do not imply a
successful pipeline completion.

Theme resolution for CLI output is centralized in `src/theme/mod.rs`. Netsuke
derives an internal theme preference from the `--emoji` policy
(`emoji = always` selects Unicode, `never` selects ASCII, and `auto` falls back
to the mode default) and hands the resulting symbol and spacing tokens to
reporters through the `OutputPrefs` compatibility façade. This keeps reporter
code focused on status semantics rather than glyph choice, preserves `no_emoji`
as a legacy ASCII-forcing alias when no explicit emoji policy is supplied, and
gives later roadmap items a stable snapshot surface for validating ASCII and
Unicode renderings without duplicating formatting rules. Colour policy is
resolved alongside theme and output-mode detection so `--color never` behaves
like an internal `NO_COLOR`, while `always` bypasses `NO_COLOR` auto-detection.
The pure `src/output/plan/mod.rs` core combines these policies with captured
`TerminalFacts` to produce one `DisplayPlan`. The application entry point reads
environment signals and terminal status once, then passes that plan to the
status reporter, tracing formatter, diagnostic hook, and Clap help renderer.
Those adapters apply the plan and do not re-read `NO_COLOR`, `TERM`, or
terminal status.
[ADR-0072](adrs/adr-0072-display-policy-contract-and-terminal-verification.md)
records the contract and verification strategy. Build dispatch also consults
OrthoConfig `[cmds.build]` defaults before falling back to manifest `defaults`,
letting operators set user- or workspace-level build defaults without editing
the manifest itself. Accessible reporter output, timing summaries, and the
semantic prefix surface are guarded by `insta` snapshots so spacing, prefix
alignment, and wrapping regressions fail with reviewable diffs instead of
drifting silently. The terminal-rendering PTY suite checks emitted bytes, and
four `display_plan_contract` snapshots pin the pure policy projections on every
platform.

The Advanced Usage chapter in `docs/users-guide.md` is validated by behavioural
tests in `tests/features/advanced_usage.feature`. Netsuke treats those
scenarios as executable documentation for the `clean`, `graph`, and `generate`
subcommands, configuration layering, and JSON diagnostics so the guide stays
synchronized with runtime behaviour rather than drifting behind it.

For screen readers: The following flowchart shows how the build script audits
every registered locale's Fluent catalogue. It first checks that the Cargo
metadata matches the locale registry; a mismatch is reported on its own and
fails the build immediately, without examining any catalogue. Otherwise it
reads the declared keys and the English source catalogue, then loops over each
registered locale comparing keys and interpolation variables, collecting that
locale's findings before moving to the next. Once every locale has been
examined, any collected finding fails the build.

```mermaid
flowchart TD
    A_Start["Start build.rs"] --> B_Metadata
    B_Metadata{"Cargo.toml locales<br/>match the registry?"} -->|No| N_Drift
    N_Drift["Report the metadata drift"] --> M_Fail
    B_Metadata -->|Yes| C_ReadKeys
    C_ReadKeys["extract_key_constants<br/>from every localization key module"] --> D_ReadSource
    D_ReadSource["parse_catalogue<br/>from locales/en-US/messages.ftl"] --> E_Loop

    E_Loop["For each locale in<br/>SUPPORTED_LOCALES"] --> F_Parse
    F_Parse["parse_catalogue<br/>from locales/&lt;tag&gt;/messages.ftl"] --> G_Compare
    G_Compare["Compare keys and<br/>interpolation variables<br/>against the source"] --> I_Check

    I_Check{"Missing, orphaned,<br/>or mismatched?"} -->|No| J_Next
    I_Check -->|Yes| H_Error["Collect findings<br/>for this locale"]
    H_Error --> J_Next

    J_Next{"More locales?"} -->|Yes| E_Loop
    J_Next -->|No| K_Verdict

    K_Verdict{"Any findings?"} -->|No| L_Success["Audit passes<br/>continue build"]
    K_Verdict -->|Yes| M_Fail["Report the failures<br/>and fail the build"]
```

Figure: Build script localization audit flow across every registered locale.

The key set the audit reads is declared across three tables — a general table
for CLI and diagnostic messages, a table for `netsuke check` rule prose, and a
table for clap's own error rendering — because Whitaker caps a module at 400
raw lines. The audit parses all three as one set, so a key that is missing from
a catalogue, orphaned in one, or declared twice fails the build identically
whichever table declares it. Callers are unaffected: `keys::ALL_KEYS` is
assembled at compile time from the three per-table slices and keeps its
`&'static [&'static str]` type. See
[ADR-0069](adrs/adr-0069-split-the-localization-key-tables.md) for the
alternatives considered and the consequences for future key families.

The Ninja executable may be overridden via the `NETSUKE_NINJA` environment
variable. For example, `NETSUKE_NINJA=/opt/ninja/bin/ninja netsuke build`
forces Netsuke to execute the specified binary while preserving the default
when the variable is unset, empty, or non-UTF-8.

### 8.4.1 Configuration File Discovery

**Figure: Configuration Discovery and Merge Flow** — This diagram illustrates
the cached single-pass configuration flow. Netsuke parses the CLI and directory
option, then either loads an explicit selection or runs OrthoConfig discovery
rooted by that directory, with an optional project-scope fallback. The
`DiscoveryOutcome` retains layers and diagnostics for replay before
`into_layers()` hands the cached layers to the full merge via
`merge_with_cached_file_layers_with_observer()`. Accessible text description
follows below.

```mermaid
flowchart LR
  A[Start Netsuke] --> B["Parse CLI and --directory"]
  B --> C[Resolve JSON mode and DiscoveryOutcome]
  C --> D{Explicit config selector?}

  D -->|Yes| E[Load explicit config]
  D -->|No| F["Run OrthoConfig discovery rooted by --directory"]

  F --> G{Project-scope layer already included?}
  G -->|Yes| H[Retain discovered layers]
  G -->|No| I[Append project-scope file only when omitted]
  I --> H
  E --> H

  H --> J[Retain DiscoveryOutcome layers, errors, and diagnostics]
  J --> K[Configure tracing]
  K --> L["emit_diagnostics()"]
  L --> M["into_layers()"]
  M --> N["merge_with_cached_file_layers_with_observer()"]
  N --> O[Run Netsuke with final behaviour]
```

Netsuke configuration discovery is implemented in `src/cli/discovery/mod.rs`.
Explicit file selection is handled by `selector::resolve_config_selector(...)`,
which applies the precedence `--config` > `NETSUKE_CONFIG`.
`discover_file_layers(...)` performs one overall discovery pass, applying the
`-C/--directory` flag as the project-discovery root. Its automatic path first
runs the OrthoConfig scan, then loads the project-scope file as a second pass
when the scan did not include it. The function returns a `DiscoveryOutcome`; its
`DiscoveredLayers` owns the discovered layers, discovery errors, and bounded
deferred diagnostics.

Diagnostic-mode resolution uses
`resolve_json_and_layers_outcome_with_env(...)`, which returns
`(OrthoResult<bool>, DiscoveryOutcome)` without emitting diagnostics. The
composition boundary calls `DiscoveryOutcome::emit_diagnostics()` after tracing
is configured, replaying the retained diagnostics without repeating environment
or filesystem access.
`collect_file_layers_with_normalizer_and_trace(directory,
normalizer, env_source)`
performs the underlying discovery scan with the path normalizer and
environment source, retaining bounded project-scope trace metadata. The
normalizer canonicalizes comparison keys so equivalent project path spellings
de-duplicate to one layer. `DiscoveryOutcome::into_layers()` transfers the same
discovered layers to `merge_with_cached_file_layers_with_observer(...)`, which
returns bounded merge events alongside the full merge result and prevents a
second discovery pass. The standalone `merge_with_config_and_env(...)` path
performs discovery and delegates to the ordinary merge query, which discards
its collected events; it does not replay retained diagnostics or emit merge
tracing. The application startup boundary replays the diagnostics and the
returned merge events through `TracingMergeObserver` explicitly.

Deferred bounded discovery diagnostics are retained only for replay after the
startup tracing boundary is configured. They do not contain raw paths or file
names and replay does not repeat environment or filesystem access. Discovery
and configuration errors remain separate: diagnostic-mode resolution returns
its discovery or JSON-validation error, while the full merge caller handles the
retained discovery errors together with merge errors.

**Figure: Explicit Config Selector Resolution** — This diagram shows how
Netsuke chooses the configuration file before automatic discovery. Netsuke
first checks `--config`, then `NETSUKE_CONFIG`. The first explicit selector
found is loaded directly; if that file is missing or invalid, Netsuke reports
the explicit-file error instead of falling back to discovery. Only when no
explicit selector is present does Netsuke run its cached configuration
discovery pass and then proceed with the merged configuration.

```mermaid
flowchart TD
  Start(["Start netsuke invocation"])
  HasCliConfig{"CLI flag<br/>--config set?"}
  HasEnvConfig{"Env NETSUKE_CONFIG<br/>set?"}
  UseCliConfig[["Use CLI --config path<br/>as config file"]]
  UseEnvConfig[["Use NETSUKE_CONFIG path<br/>as config file"]]
  RunDiscovery[["Run one cached<br/>config discovery pass"]]
  LoadConfig[["Load selected config<br/>into merge pipeline"]]
  ErrorMissing[["Error: explicit config<br/>file missing or invalid"]]

  Start --> HasCliConfig
  HasCliConfig -- Yes --> UseCliConfig
  HasCliConfig -- No --> HasEnvConfig

  HasEnvConfig -- Yes --> UseEnvConfig
  HasEnvConfig -- No --> RunDiscovery

  UseCliConfig --> CheckCliFile{"File exists<br/>and parses?"}
  CheckCliFile -- Yes --> LoadConfig
  CheckCliFile -- No --> ErrorMissing

  UseEnvConfig --> CheckEnvFile{"File exists<br/>and parses?"}
  CheckEnvFile -- Yes --> LoadConfig
  CheckEnvFile -- No --> ErrorMissing
  RunDiscovery --> LoadConfig
  LoadConfig --> End(["Proceed with merged config"])
  ErrorMissing --> End
```

#### Discovery scopes and layered merging

Automatic configuration discovery first runs a Netsuke-owned user-scope pass
over the injected environment. That pass checks every user location in
preference order and stops at the first file it can load; a user file that
exists but cannot be loaded is an error rather than a reason to continue, and a
candidate that resolves to the project file is refused so the pass does not
adopt a file the project controls. A candidate is refused on the same ground
while the project file's identity is ambiguous, because none can then be ruled
out as the project file. Only when the pass adopts no chain does discovery ask
OrthoConfig's `ConfigDiscovery` for its candidate paths, then load each
candidate's `extends` chain with `load_config_file_as_chain()`, retaining the
first chain that exists. That loader bounds one chain at
`ortho_config::MAX_EXTENDS_DEPTH` files, counting the file that starts it, and
reports a deeper chain as `OrthoError::ExtendsDepthExceeded` before reading the
file that would exceed the limit. The walk itself, `first_automatic_chain` in
`src/cli/discovery/layers/automatic.rs`, skips a candidate that both matches
the project configuration file and is one of the user locations the pass
derived, because the dependency lists the `XDG_CONFIG_HOME` base before every
system directory: when that base is the project directory, the scan would
otherwise return the file the user pass just refused and the system layers
would never load. A project file reached only through a project root is still
returned, since it cannot outrank a system candidate, and the project second
pass appends the skipped chain with project quarantine. A candidate that
neither resolves nor literally spells the project path is treated as
unresolved: it stays in the walk, but the chain it supplies is loaded without
operator authority, so an identity that cannot be established never grants
trust. It does not call `compose_layers()`, because that call returns a
flattened layer list without reporting which candidate root supplied it, and
root provenance is what decides whether an occurrence may declare executable
policy. The restricted walk registers no selector environment variable and
injects no explicit path, so every candidate it visits is an operator-location
candidate or the project root; explicit `--config` and `NETSUKE_CONFIG`
selection remains on its own untrusted path. If the retained chain does not
include the project-scope file, a second pass loads that file directly and
appends its layers. Thus, this walk does not merge every scope, and it does not
by itself establish project/user/system precedence. Environment variables and
CLI arguments then override the file layers.

The user pass exists because OrthoConfig 0.12.0 probes `XDG_CONFIG_DIRS` before
its home fallbacks, so a valid system file would otherwise suppress a user file
whenever `XDG_CONFIG_HOME` does not name that user file directly. Netsuke
therefore owns the user-before-system ordering; see
[ADR-0048](adrs/adr-0048-explicit-config-selection-outside-orthoconfig.md). A
user candidate that is present but unreadable, unparsable, or unresolvable
through its `extends` chain fails discovery instead of falling through to a
later candidate, so a broken user file cannot silently re-enable the system
policy it was meant to override.

OrthoConfig resolves a candidate through a capability on its parent directory,
so it reports a link whose target does not resolve exactly as it reports a file
that is not installed. Netsuke therefore inspects the candidate entry itself,
without following a link at its final component: an absent entry continues to
the next candidate, while a dangling link, or an entry the loader produced no
layer for, fails discovery. That inspection is the only part of the rule that
reads the directory entry directly, and it is reached through a narrow probe
seam so both fail-closed branches, and a probe that itself errors, can be
exercised without staging a filesystem that happens to break the loader first.

Definition authority is recorded per occurrence at discovery time, before any
flattening, so it survives quarantine and cached replay. A candidate root is
trusted only when it is a system, XDG, or home location and is not the
project-scope file. Every occurrence loaded from an untrusted root, and every
inherited parent of a project or explicitly selected chain, is untrusted. The
project-scope file is untrusted even when an operator candidate supplied it,
because a project can influence that file wherever it is read from. A project
file that exists but cannot be path-normalized cannot be proven distinct from a
candidate, so discovery fails closed and withholds operator authority for that
candidate; a missing project file cannot appear as an occurrence and keeps it.
An occurrence with no recorded path has unknown provenance and is untrusted.
Only a trusted occurrence may declare the `shells` key, and that key is
rejected from environment ingress by its normalized top-level spelling.

Authority is fixed when the root is selected and carried with the chain it
loads. The project-scope path is a mutable alias, so the candidate's absolute
lexical spelling identifies it as well as resolution does: a target observed
after selection cannot prove that the candidate names a different file.
Classifying a candidate resolves it exactly once, before the chain loads, and a
later comparison may only withhold authority. A root that is neither the
project spelling nor a resolved distinct file is unresolved and loads with
project scope, so grant-bearing fields are quarantined alongside executable
authority. This replaces the earlier rule that reconstructed authority from a
post-load path comparison and promoted an unmatched occurrence to operator
scope.

1. **Explicit override**: `--config <PATH>` and `NETSUKE_CONFIG` are evaluated
   in that precedence order before discovery. These explicit selectors bypass
   automatic discovery. A relative explicit selector resolves from the process
   working directory and is not rebased by `-C/--directory`; an absolute
   selector remains unchanged. The `-C/--directory` project-root anchor applies
   to manifest lookup and automatic project configuration discovery.

   Fetch-policy authority follows each file occurrence. If an explicit selector
   chooses the matching project `.netsuke.toml`, that occurrence and its
   inherited `extends` parents are project-scoped for grant-bearing fetch
   fields. An unrelated explicit configuration chain remains operator-scoped.
   If a file is also reached from an operator root, its separate operator
   occurrence retains that authority.

2. **Project scope**: Configuration files in the current working directory (or
   the directory specified via `-C/--directory`):
   - `.netsuke.toml` (dotfile in project root)
   - Additional formats when features are enabled: `.netsuke.json`,
     `.netsuke.json5`, `.netsuke.yaml`, `.netsuke.yml`

   For fetch policy, the selected project configuration and every file in its
   `extends` chain are project requests. By default, their allowlist grants are
   quarantined, and their trust setting cannot authorize those grants.
   Project-chain `trust_project_fetch_policy` and `env_allow_var` are
   discarded; only system, user, environment, or CLI configuration can enable
   fetch trust. Requests combine dependency-first, with the primary file last;
   allowlists append in that order and the last present default-deny value
   applies. Project-chain `fetch_block_host` and `env_block_var` remain
   cumulative.

3. **User scope**: Configuration files in user-specific directories, checked
   before any system location, in this order:
   - `$XDG_CONFIG_HOME/netsuke/config.toml` (XDG (X Desktop Group) Base
     Directory config home, typically `~/.config/netsuke/config.toml`)
   - `$XDG_CONFIG_HOME/.netsuke.toml`
   - `%APPDATA%\netsuke\config.toml`
   - `%APPDATA%\.netsuke.toml`
   - `%LOCALAPPDATA%\netsuke\config.toml`
   - `%LOCALAPPDATA%\.netsuke.toml`
   - `$HOME/.config/netsuke/config.toml`
   - `$HOME/.config/.netsuke.toml`
   - `$HOME/.netsuke.toml` (user home dotfile)

   Every variable is consulted on every platform, so a host that sets both
   families follows this single order. An undefined variable is skipped, as is
   one whose value is empty or not absolute: a relative base would resolve
   against the working directory and load a file from wherever the tool
   happened to run. On Windows the same rule excludes a rooted value without a
   drive, such as `\config`, which would resolve on whichever drive the process
   runs from. `HOME` supplies the home directory when it is set to an absolute
   value; otherwise `USERPROFILE` does. The same predicate governs the
   dependency's own scan, which filters only empty values: it receives an
   environment view in which a rejected base reads as unset, so a relative
   value cannot return as a working-directory relative candidate through the
   system-scope fallback.

4. **System scope**: System-wide configuration directories, consulted only when
   the user pass supplies no chain — when no user file exists, or when the
   first candidate that loads is refused because it is the project
   configuration file, or because the project file's identity is ambiguous:
   - **Unix-like systems**:
     - Each directory in `$XDG_CONFIG_DIRS`, looking for
       `netsuke/config.toml` and `.netsuke.toml` (XDG Base Directory system
       config directories, defaulting to `/etc/xdg` when `XDG_CONFIG_DIRS` is
       unset)

   A refused candidate is not adopted; the dependency's scan then runs in its
   own order and reports whether the root it selects may donate policy
   authority.

The Netsuke-owned user pass decides which user file is retained first, and the
candidate order `ConfigDiscovery` generates decides only when that pass adopts
no chain — because no user file exists, or because it refused the first one it
could load. The `-C/--directory` flag anchors the project-scope fallback to the
specified directory while leaving the user- and system-scope lookups unchanged.

A user candidate that exists but does not load stops discovery instead of
continuing to a lower-priority file or to system scope. That covers malformed
TOML, an `extends` parent that does not exist, and a symbolic link whose target
is missing, and the reported error names the user file. `ortho_config` resolves
a candidate through its parent directory and reports a target that does not
resolve as an absent file, so the pass also inspects each candidate entry
without following a link at its final component: an entry that exists but does
not resolve is rejected, while a genuinely absent entry is skipped and a link
whose target loads selects that target. Rejecting the candidate produces an
`OrthoError::File` whose source carries the closed failure reason, so the
existing `netsuke_cli_config_discovery_total` series counts the pass under
`outcome="error"`, and the discovery span records a bounded `error_category`
naming the branch that fired: `dangling_link`, `present_without_layer`, or
`probe_failed`. A plain file error with no such marker keeps the generic `file`
category. A broken user file is thus observable as a failed discovery, and
distinguishable in traces from a malformed or unreadable one, rather than as a
silent success that loaded system policy.

#### Manifest resource budget precedence

One `ManifestBudget` spans expansion, `when`, macro invocation, normal field
rendering, manifest-query rendering, and the `compact` collection filter.
`MiniJinja` fuel counts instructions; Netsuke charges template-plus-import
source bytes, rendered bytes, `foreach` values, expanded target/action entries,
the modelled bytes that expanded entries retain, and members examined by
`compact`. Defaults are 1,000,000 instructions per evaluation, 100,000,000 per
manifest, 1 MiB per value, 16 MiB rendered bytes, 4 MiB source bytes, 10,000
iterator values, 50,000 expanded entries, 268,435,456 bytes (256 MiB) of
retained expansion bytes, 100,000 collection members per call, and 1,000,000
collection members per manifest. The retained-byte ceiling is charged as a
structural estimate taken before each `foreach` clone, and the collection
ceilings are fixed rather than configurable. Each evaluation reserves at most
the per-evaluation fuel limit; successful expressions, macro calls, and renders
refund unused fuel to the aggregate manifest allowance, while exhausted
evaluations do not.

The rendered-byte ceiling also governs delayed path-placeholder expansion,
which runs after manifest evaluation. `src/ir/cmd_interpolate/budget.rs` owns
one `RecipeExpansionBudget` per graph-construction call, initialized from
`rendered_manifest_bytes`. Each `{{ ins }}` or `{{ outs }}` binding append is
charged before the bytes are written, and the same counter spans every command,
target, and action in the call. Only binding bytes are charged; literal recipe
text was bounded during rendering. The charge is taken before action
deduplication, so equivalent actions pay separately. Exhaustion becomes the
same redacted runner diagnostic with stage `graph_construction`. The per-value
and expanded-entry limits still bound the per-target template copies that carry
the markers.

Budget configuration follows the normal precedence ladder, except that the
project-owned configuration chain is a monotonic-narrowing layer: values from
the project file and its `extends` parents may lower any effective ceiling but
may not raise one established by a more-trusted source. That rule covers
`manifest_expanded_bytes` as well as the fuel, rendered-byte, source-byte,
cardinality, and entry ceilings. Invalid budget values are rejected during
configuration merge instead of being silently discarded. Exhaustion returns a
localized redacted diagnostic and closed-vocabulary telemetry for full loads;
manifest-query loading suppresses the budget-exhaustion metric at the loading
boundary. Other instrumentation remains owned by the boundaries that invoke it.
This loader-level contract complements the independent
[fetch and shell helper limits](#network--command-functions--filters), which
bound external I/O rather than manifest evaluation work.

**Layer merge precedence** (lowest to highest):

1. Application defaults (hardcoded in `Cli::default()`)
2. Selected configuration file layer (explicit or discovered)
3. Environment variables (prefixed with `NETSUKE_`, e.g., `NETSUKE_JOBS=4`)
4. Command-line arguments (e.g., `--jobs 8`)

This layered merge model ensures that explicit user intent (CLI flags) always
wins, environment-based automation (CI/CD scripts) can override configuration
files, and configuration files provide persistent defaults without requiring
manual flag repetition.

**Implementation notes**:

- `selector::resolve_config_selector(...)` resolves explicit config selectors
  before automatic discovery so missing or invalid explicit files remain hard
  errors.
- The `merge_with_config_and_env()` function in `src/cli/merge.rs` performs
  discovery and delegates to the ordinary merge query, which discards its
  collected events. The application startup boundary replays retained bounded
  diagnostics and calls `merge_with_cached_file_layers_with_observer(...)` to
  merge defaults, discovered layers, environment variables via Figment and CLI
  overrides extracted from `ArgMatches`, then replays its returned events
  through `TracingMergeObserver`.
- The `config_discovery()` function uses OrthoConfig's builder API with the
  application name, injected discovery environment, and optional project-root
  anchor, relying on OrthoConfig's platform-specific defaults for standard
  directory resolution.
- Netsuke-owned environment reads for explicit config selection and early JSON
  resolution take an injected `&impl ConfigEnvProvider` in the public
  `*_with_env` entry points. Production wrappers supply `ConfigStdEnvProvider`;
  tests supply an in-memory `ConfigEnvProvider` without mutating the process
  environment. Startup obtains a `DiscoveryOutcome` from
  `resolve_json_and_layers_outcome_with_env`, emits its deferred diagnostics,
  then passes `into_layers()` to `merge_with_cached_file_layers_with_observer`,
  replaying its returned events through `TracingMergeObserver`, so file
  discovery and loading happen once while merge observation stays at the
  application boundary. OrthoConfig discovery remains an external boundary and
  may still read platform environment variables directly.
- Configuration files use TOML format by default. JSON5 (`.json`, `.json5`) and
  YAML (`.yaml`, `.yml`) formats are supported when the corresponding Cargo
  features are enabled.
- Explicit config selection is handled outside OrthoConfig's built-in discovery
  override surface so Netsuke keeps its custom project-over-user precedence for
  automatic discovery. If an explicit selector is set, the selected file is
  loaded directly and bypasses discovery, but still participates in the normal
  precedence ladder: defaults < file < environment < CLI.
- Relative paths passed to `--config` (and `NETSUKE_CONFIG`) resolve from the
  process working directory independently of `-C/--directory`. Absolute
  selectors retain their original spelling. `-C` continues to anchor project
  discovery and manifest lookup. Pass an absolute path when the selector must
  not depend on the invoking directory (see ADR-0048).

#### Trusted shell definitions

A trusted occurrence is validated field by field before merging, so a malformed
definition is reported as `shells[index].name`, `shells[index].executable`, or
`shells[index].args` and startup stops before any manifest is read. The merged
registry is the concatenation of the trusted occurrences in merge order;
nothing is replaced, keyed, or deduplicated, and an empty higher layer
contributes nothing. `validate_composition` then rejects a built-in spelling
and any name declared twice, including an identical repeat, and reports the
first fault, so a failure yields no partial registry. Field types validate as
they deserialize, so a definition that exists is already locally valid; the
same deserializers check a single occurrence and the merged vector. Nothing in
this path executes a configured program.

#### Addendum (2026-12-04): OrthoConfig 0.12.0 `extends` depth bound

The migration to `ortho_config` 0.12.0 accepts the upstream bound on one
`extends` chain, recorded as `D10` in the migration ExecPlan. The upstream
source is `ortho_config::MAX_EXTENDS_DEPTH` and
`OrthoError::ExtendsDepthExceeded`, introduced in the release documented by
`docs/ortho-config/v0-12-0-migration-guide.md`. A chain may name at most 64
files, counting the file that starts it, and the loader stops before reading
the file that would exceed the limit, so a chain that 0.10.0 loaded can now
fail. The acceptance is recorded because evading the bound would mean
reimplementing a tested dependency loader, and the bound also makes the walk
iterative and bounds reads; the maintainer's merge decision is the acceptance
of this exception. The boundary is pinned by the named 64- and 65-file cases
and the deterministic depth sweep in `src/cli/discovery/unit_tests.rs` and by
`tests/config_discovery_e2e_tests.rs` at the binary boundary. This addendum is
dated rather than folded into the section above so the original design text
keeps its historical meaning.

### 8.5 Manual Pages

The CLI definition doubles as the source for user documentation. Release
automation now calls `cargo-orthohelp` explicitly through
`scripts/generate-release-help.sh`; ordinary Cargo builds do not supply the
release manual page or PowerShell help. `cargo-orthohelp` remains the release
source for those artefacts. Separately, `build.rs` generates Bash, Elvish,
Fish, PowerShell, and Zsh completion assets from `Cli::command()`. The
completion files are staged as portable shell-completion sidecars under
`completions/<shell>/` in release archives. The build script also performs the
localization key audit against Fluent bundles.

`ReleaseHelpCli` is the sole release-help metadata composition site.
`CliConfig` supplies the configuration fields, their layered configuration
sources, help keys, value types and defaults. The CLI shape of each of those
fields comes from `configured_command(None)`, the command users actually run,
because the derive synthesizes flag spellings from Rust field names and omits
fields marked `skip_cli`. `Cli::command()` remains the source for parser-only
metadata: the `-C/--directory` and `--config` selectors and documented
subcommands. Reading the declared command there preserves the selector order
`configured_command` would otherwise change. `ReleaseHelpCli` projects existing
CLI Fluent keys onto published configuration fields, omits the structural
`cmds` container, and adds both selectors as help-only metadata with no
environment or file source. It must not add selector precedence, configuration
loading, or discovery policy to OrthoConfig. Bidirectional parity tests under
`src/cli/release_help/parity_tests/` hold the documented flags and the parser
in agreement. Selector precedence, configuration loading and discovery policy
remain in `src/cli/discovery/mod.rs`: [ADR 0048] governs `--config` precedence
and fail-closed selected-file loading, while [ADR 0049] governs
`-C/--directory` project-discovery rooting and manifest lookup. This boundary
avoids a duplicate CLI model and is recorded in [ADR-0016].

Manual pages are generated under
`target/orthohelp/<target>/release/man/man1/netsuke.1`. Windows targets also
generate PowerShell external help under
`target/orthohelp/<target>/release/powershell/Netsuke/`, including the
`en-US/Netsuke-help.xml` MAML file used by `Get-Help Netsuke -Full`. The
release helper honours `SOURCE_DATE_EPOCH` to produce reproducible manual
dates, emitting a warning and falling back to `1970-01-01` when the environment
value is invalid. Release artefacts include these generated help files; the
published crate remains code-only.

Release-help coverage has two layers. `tests/release_help_script_tests.rs` puts
a fake `cargo-orthohelp` first on `PATH`, so it exercises the release helper's
command construction, failure propagation, and its assertions on whatever the
generator writes; it does not exercise the real renderer, because the fake
emits the flags straight from the metadata. The real renderer is checked by the
helper itself: after generating, `scripts/generate-release-help.sh` flattens
the roff or MAML markup and requires the reconciled flag spellings, the policy
value sets, and the absence of the rejected `--default-targets` spelling.
Release automation runs that verification against the pinned `cargo-orthohelp`
0.12.0 output for every target, so a renderer that drops an option fails the
release build rather than passing a fake-renderer suite.

[ADR 0048]: adrs/adr-0048-explicit-config-selection-outside-orthoconfig.md
[ADR 0049]: adrs/adr-0049-base-directory-seam-and-c-anchoring.md
[ADR-0016]: adrs/adr-0016-public-cli-metadata-source-of-truth.md

### 8.6 Release Automation

Release engineering is delegated to GitHub Actions workflows built on the
`leynos/shared-actions` toolchain. All shared composites are pinned to explicit
SHAs so release automation remains reproducible. The tagging workflow first
verifies that the Git ref matches `Cargo.toml` and records the crate's binary
name once so all subsequent jobs operate on consistent metadata. Each build job
installs `cargo-orthohelp = 0.12.0`, invokes the `rust-build-release` composite
action, and then runs `scripts/generate-release-help.sh` before staging or
packaging. The pinned v0.12.0 executable is invoked by the helper as
`cargo-orthohelp orthohelp`.

Linux builds cross-compile for `x86_64` and `aarch64`, stage the binary and
generated manual page through `.github/release-staging.toml`, and pass the
staged `man_path` output into the shared `linux-packages` composite. The
resulting `.deb` and `.rpm` archives both declare a runtime dependency on
`ninja-build`. The maintainer value comes from the first `[package].authors`
entry in `Cargo.toml`; the package homepage, licence identifier, and
description come from `[package].homepage`, `license`, and `description`. The
metadata job forwards its resolved manifest path into the Linux build job, so
the validator checks the same source that supplied those fields. Before upload,
the Linux job inspects the built Debian and RPM headers against those fields
and compares Debian's `./usr/share/doc/<package-name>/copyright` contents with
`LICENSE`. Its request type and injectable package-command runner stay private
to the validator; Debian and RPM queries use that same runner boundary. The
Debian tar-member reader is also private to this copyright check. The coverage
ZIP validator enforces a different archive contract, so the two readers do not
form a shared archive API. The shared-action follow-up
[#542](https://github.com/leynos/shared-actions/issues/542) tracks exposing a
Debian `License` control field.

Metadata inspection alone cannot prove a package installs, so the Linux job
also installs each built `.deb` and `.rpm` before any artefact is uploaded. The
gate is the shared `validate-linux-packages` action pinned to an explicit
revision, and it runs against two repository-owned validation images built from
`.github/package-validation/deb.Containerfile` and `rpm.Containerfile`. Each
image is tagged with the package architecture, so the target-to-image mapping
is explicit: `x86_64-unknown-linux-gnu` selects `amd64` and
`aarch64-unknown-linux-gnu` selects `arm64`. The job runs the action once per
format, because nfpm spells a prerelease differently in each: RPM replaces the
hyphens inside it with underscores while Debian keeps them. The action installs
the package, checks the manual page and completion paths, and runs
`.github/package-validation/verify-installed-package.sh`, which proves the
binary answers `--version`, that `man -w` resolves a page, that Bash, Zsh, and
Fish load their installed completions, and that the package metadata declares
the `ninja-build` dependency. A missing inspection tool fails the gate rather
than passing vacuously. The action's own Polythene revision predates its
local-image probe, so the job passes a repository-owned PEP 723 wrapper that
probes the local Podman store before any registry.

Cross-architecture lanes need a second path. The shared action skips its
sandbox whenever the package architecture differs from the runner's, which is
exactly the `arm64` lane on an `x64` runner, so the job registers QEMU binfmt
handlers and then runs `.github/package-validation/install-emulated-package.sh`
under `podman run --arch` for each format. That step is the only install those
packages get, so it fails the lane when either format is missing rather than
publishing the other having never run. The driver names the package file,
format, image, and target architecture before each install, and the step
reports how many packages of each format it verified, so the log attributes
every verifier result to one package. Validation therefore precedes upload in
both the native and emulated cases.

Windows and macOS builds use the same staging composite from
`leynos/shared-actions`; the MSI embeds the staged PowerShell module and
completion script. Linux and macOS packages install the staged Bash, Zsh, and
Fish scripts. Every standalone release archive also carries the generated shell
completion sidecars under `completions/<shell>/`. The composite shells out to a
Cyclopts-driven script that reads the `.github/release-staging.toml`
configuration (Tom's Obvious, Minimal Language (TOML)), merges the `[common]`
configuration with the target-specific overrides, and copies the configured
artefacts into a fresh `dist/{bin}_{platform}_{arch}` directory. It installs
Astral's Python package manager (uv) with `astral-sh/setup-uv`, double-checks
the tool is present, and only then launches the Python entry point so workflows
stay declarative. The helper writes SHA-256 sums for every staged file and
exports a JSON map of the artefact outputs, allowing the workflow to hydrate
downstream steps without hard-coded path logic. Figure 8.1 summarizes the
configuration entities, including optional keys reserved for templated
directories and explicit artefact destinations that the helper can adopt
without breaking compatibility.

Figure 8.1: Entity relationship for the staging configuration schema.

For screen readers: `COMMON` defines shared release-staging settings and
contains common `ArtefactConfig` entries. `TARGETS` defines platform-specific
settings and contains target-specific `ArtefactConfig` entries. Each
`ArtefactConfig` defines an artefact source, required status, and output or
destination settings.

```mermaid
%% Figure 8.1: Entity relationship for the staging configuration schema.
erDiagram
  COMMON {
    string bin_name
    string dist_dir
    string checksum_algorithm
    string staging_dir_template
    ArtefactConfig[] artefacts
  }
  TARGETS {
    string platform
    string arch
    string target
    string bin_ext
    string staging_dir_template
    ArtefactConfig[] artefacts
  }
  ArtefactConfig {
    string source
    boolean required
    string output
    string destination
    string[] alternatives
  }
  COMMON ||--o{ TARGETS : "has targets"
  COMMON ||--o{ ArtefactConfig : "has artefacts"
  TARGETS ||--o{ ArtefactConfig : "has artefacts"
```

The staged artefacts feed a Windows Installer XML (WiX) v4 authoring template
stored in `installer/Package.wxs`; the workflow invokes the shared
`windows-package` composite to convert the repository licence into Rich Text
Format (RTF), embed the binary, and output a signed Microsoft Installer (MSI)
installer alongside the staged directory. The release workflow's separate
`should_upload_package_artifacts` metadata output feeds the build workflow's
upload input in publishing and dry-run modes. The nested `windows-package`
action's MSI upload remains disabled; the caller includes
`steps.package_windows.outputs['msi-path']` in its repository-prefixed,
architecture-specific artefact for release staging. Dry runs keep diagnostic
uploads disabled through the separate `should_upload_workflow_artifacts`
output. The composite pins the `WixToolset.UI.wixext` extension to v6 to match
the WiX v6 CLI and avoid the `WIX6101` incompatibility seen with the legacy v4
bundle. The installer uses WiX v4 syntax, installs per-machine, and presents
the minimal UI appropriate for a CLI tool. The package installs under
`C:\Program Files\netsuke`, and Windows does not modify the PATH, so users must
add that directory manually if they want global command resolution. The Unix
manual page remains in the staged artefacts for parity with the other platforms
but is not bundled into the installer to avoid shipping an inaccessible help
format. The MSI installs the `Netsuke` module under
`C:\Program Files\netsuke\Netsuke`. After the
[documented import](users-guide.md#complete-windows-setup), PowerShell 7
resolves `Get-Help Netsuke -Full` and `Get-Help about_Netsuke` and offers tab
completion. The [installation checks](package-install-checks.md) run against
the producer MSI on each native Windows architecture.

The MSI keeps a stable WiX `UpgradeCode` for the release family while WiX
generates a fresh `ProductCode` for each package. Since Windows Installer
compares only the numeric `major.minor.patch` version, a supplied numeric
prerelease release-rank marker is persisted in the installer registry and a
launch condition compares it before allowing a same-version replacement. This
prevents an older beta from replacing a later beta or final release. Installer
package tests validate the WiX authoring and workflow wiring statically; the
repository has no local `msiexec` end-to-end harness, so install and upgrade
execution remains a Windows packaging workflow concern.

The install root is `ProgramFiles6432Folder`, which resolves to the native
program files directory for the x64 and Arm64 packages the release builds. The
authoring previously used `ProgramFilesFolder`, whose WiX v4 meaning is always
the 32-bit directory; a 64-bit binary therefore landed under
`C:\Program Files (x86)\netsuke` in the v0.1.0-beta4 MSI. Moving the executable
changes its component's key path, and Windows Installer requires a new
component GUID for a relocated component, so the beta4 GUID is retired and must
not be reused. The registry value carrying the release rank stays at its
original location, because an older MSI compares its own rank against whatever
it finds there before allowing the replacement.

The move leaves two upgrade consequences that the installer cannot fix itself.
The beta4 directory is removed only once nothing remains in it, but removing
the directory does not touch `PATH`: Windows never rewrites `PATH` during an
install or an upgrade, so a user who upgraded keeps a stale entry for the old
location until it is removed by hand, and that entry outlives the directory it
names. The users' guide therefore documents one `PATH` setup, resolving the
native directory that v0.1.0 and later use, and tells a reader upgrading from
v0.1.0-beta4 to remove the stale entry by hand. The documentation contracts pin
the example and that note, and the Windows job executes the example against a
temporary install tree so that a script which reads correctly but cannot write
the user environment fails the build.

macOS releases execute the shared action twice: once on an Intel runner and
again on Apple Silicon. The same composite action interprets the TOML
configuration, emits checksums, and exposes artefact metadata via JSON outputs
before feeding the resulting paths into the `macos-package` action. Embedding
the PEP 723 metadata keeps Cyclopts discoverable without a repository-level
`pyproject.toml`, maintaining the existing approach where uv resolves
dependencies on demand. Python linting still lives in the top-level
`ruff.toml`, so the dedicated staging scripts remain self-contained whilst the
broader helper suite stays consistently linted.

Each build job uploads its products as workflow artefacts. In dry-run mode, the
`release` job downloads those artefacts, hoists the cargo-binstall archives,
and validates the upload plan without creating a draft or uploading assets to a
GitHub release. For tag publication, `publish-release` downloads the same build
artefacts and attaches the assets to the draft, prefixing names with their
staging directories to avoid collisions. Neither publisher starts until
`package-crate` has packaged the candidate and the release-admission gate has
enforced and admitted that same commit; a pull-request rehearsal observes the
gate without depending on it, so a refused admission cannot make the read-only
lane unreachable. The gate's evidence contract and the fail-closed rollout are
recorded in
[ADR-0020](adrs/adr-0020-bounded-release-admission-observability.md). Dry-run
staging writes its operation summary but does not upload diagnostic artefacts;
publication telemetry and the full observability policy are documented in
[ADR-0020](adrs/adr-0020-bounded-release-admission-observability.md). Release
policy decides from frozen slotted records at each boundary where an external
record shape arrives, while adapters and CLIs own field names and decoding, as
[ADR-0074](adrs/adr-0074-typed-records-for-release-policy-boundaries.md)
records. Publication authority is the workflow's own decision rather than the
resolver's: the `release_authorization` step runs between
`determine-release-modes` and every consumer of its answer, and it resolves the
reusable `publish` and `dry-run` inputs against the trigger before any job
holding `contents: write` may run. A requested dry run is an unconditional
veto, a reusable caller must pass `publish: true`, and only a direct `v*.*.*`
tag push of `release.yml` may publish on the resolver's word alone; a malformed
input refuses the step instead of guessing. `publish-release` therefore runs
only when the authorized `should_publish` output is true and the run is not a
dry run. The rule is a pure function in `scripts/release_write_policy.py`, the
step's adapter is `scripts/authorize_release_writes.py`, and
[ADR-0082](adrs/adr-0082-authorize-release-writes-from-the-callers-policy.md)
records the decision. This automated pipeline guarantees parity across Windows,
Linux, and macOS through the shared actions.

### 8.7 Release Notes

Netsuke's manifest loader now re-exports the `ManifestValue` and `ManifestMap`
aliases alongside the `ManifestSource`, `ManifestName`, `map_yaml_error`, and
`map_data_error` helpers. Library consumers should upgrade to these symbols
when interacting with manifest data or diagnostics; the change is user-visible
and must be highlighted in the next crate release summary.

## Section 9: Implementation Roadmap and Strategic Recommendations

This final section outlines a strategic plan for implementing Netsuke, along
with a summary of key technological choices and potential avenues for future
development. This roadmap is designed to manage complexity, mitigate risk, and
ensure that a functional and robust tool is delivered efficiently.

### 9.1 Phased Implementation Plan

A phased implementation approach is recommended to tackle the project in
manageable stages. Each phase builds upon the last and has a clear, verifiable
goal.

- **Phase 1: The Static Core**

  - **Objective:** To create a minimal, working build compiler for static
    manifests.

  - **Tasks:**

    1. Implement the initial `clap` CLI structure for the `build` command.

    2. Implement the YAML parser using `serde_saphyr` and the AST data
       structures (`ast/mod.rs`).

    3. Implement the AST-to-IR transformation logic, including basic validation
       like checking for rule existence.

    4. Implement the IR-to-Ninja file generator (`src/ninja_gen/mod.rs`).

    5. Implement the `std::process::Command` logic to invoke `ninja`.

  - **Success Criterion:** Netsuke can successfully take a `Netsukefile` file
    *without any Jinja syntax* and compile it to a `build.ninja` file, then
    execute it to produce the correct artefacts. This phase validates the
    entire static compilation pipeline.

- **Phase 2: The Dynamic Engine**

  - **Objective:** To integrate the templating engine and support dynamic
    manifests.

  - **Tasks:**

    1. Integrate the `minijinja` crate into the build pipeline.

    2. Implement the two-pass parsing mechanism: first render the manifest with
       `minijinja`, then parse the result with `serde_saphyr`.

    3. Populate the initial Jinja context with the global `vars` from the
       manifest.

    4. Implement basic Jinja control flow (`{% if... %}`, `{% for... %}`) and
       variable substitution.

  - **Success Criterion:** Netsuke can successfully build a manifest that uses
    variables and conditional logic (e.g., different compiler flags based on a
    variable).

- **Phase 3: The "Friendly" Polish**

  - **Objective:** To implement the advanced features that deliver a superior
    user experience.

  - **Tasks:**

    1. Implement the full suite of custom Jinja functions (`glob`, `env`, etc.)
       and filters (`shell_quote`).

    2. Mandate the use of `shell-quote` for all command variable substitutions.

    3. Refactor the error handling to fully adopt the `anyhow`/`thiserror`
       strategy, ensuring all user-facing errors are contextual and actionable
       as specified in Section 7.

    4. Implement the `clean` and `graph` subcommands.

    5. Refine the CLI output for clarity and readability.

  - **Success Criterion:** Netsuke is a feature-complete, secure, and
    user-friendly build tool that meets all the initial design goals.

### 9.2 Key Technology Summary

This table serves as a quick-reference guide to the core third-party crates
selected for this project and the rationale for their inclusion.

| Component      | Recommended Crate           | Rationale                                                                                                                       |
| -------------- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| CLI Parsing    | clap                        | The Rust standard for powerful, derive-based CLI development.                                                                   |
| YAML Parsing   | serde_saphyr                | Maintained, panic-free YAML 1.2 parser with a serde-compatible API.                                                             |
| Templating     | minijinja                   | High compatibility with Jinja2, minimal dependencies, and supports runtime template loading.                                    |
| Shell Quoting  | shell-quote                 | A critical security component; provides robust, shell-specific escaping for command arguments.                                  |
| Error Handling | anyhow + thiserror + miette | An idiomatic and powerful combination for creating rich, contextual, and user-friendly error reports with precise source spans. |
| Logging        | tracing                     | Structured, levelled diagnostic output for debugging and insight.                                                               |
| Versioning     | semver                      | The standard library for parsing and evaluating Semantic Versioning strings, essential for the `netsuke_version` field.         |

Netsuke compiles with the Polonius alpha borrow-checking analysis, which the
dated nightly toolchain pinned in `rust-toolchain.toml` enables by default
([ADR-0006](adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md)).
Internal APIs follow a borrow-centric design contract: lookups and registries
return references (`&mut V` accessors with clone-on-miss keys), mutation
happens in place, and error context is built lazily on the failure path.
Owned-value style is reserved for genuine constraints — aliasing, suspension
points, thread and process boundaries, and persistent identity — and each such
refusal is recorded in the [polonius migration notes](polonius.md) alongside
the sites that depend on the analysis.

### 9.3 Future Enhancements

The architecture described in this document provides a solid foundation for a
powerful build tool. The use of a decoupled IR, in particular, opens up many
possibilities for future enhancements beyond the initial scope.

- **Advanced Caching:** While Ninja provides excellent file-based incremental
  build caching, Netsuke could implement a higher-level artefact caching layer.
  This could involve caching build outputs in a shared network location (e.g.,
  S3) or a local content-addressed store, allowing for cache hits across
  different machines or clean checkouts.

- **Plugin Architecture:** A system could be designed to allow users to load
  custom Jinja functions and filters from external Rust crates at runtime. This
  would enable the community to extend Netsuke's capabilities without requiring
  changes to the core application.

- **Language-Specific Toolchains:** Netsuke could offer pre-packaged "toolchain"
  modules. For example, a `Netsuke-rust-toolchain` could provide a standard set
  of rules and variables for compiling Rust projects, abstracting away the
  details of invoking `cargo`.

- **Distributed Builds:** The IR is backend-agnostic. A future version of
  Netsuke could include an alternative generator that targets a distributed
  build system, allowing for massively parallel builds across a cluster of
  machines. The user's `Netsukefile` manifest would remain unchanged.

## Section 10: Example Manifests

The repository includes several complete Netsuke manifests in the `examples/`
directory. They demonstrate how the YAML schema can be applied to real-world
projects.

- [`basic_c.yml`](../examples/basic_c.yml): a minimal C project compiling two
  object files and linking them into a small application.
- [`photo_edit.yml`](../examples/photo_edit.yml): converts RAW photographs and
  generates a simple HTML gallery for previewing the results.
- [`visual_design.yml`](../examples/visual_design.yml): rasterizes a set of SVG
  design assets into PNG images using Inkscape.
- [`website.yml`](../examples/website.yml): builds a static web site from
  Markdown pages with Pandoc and assembles an index page.
- [`writing.yml`](../examples/writing.yml): produces a multi-chapter PDF book
  by combining chapters rendered from Markdown via LaTeX.

### **Works cited**

[^1]: Ninja, a small build system with a focus on speed. Accessed on 12 July
      2025\. <https://ninja-build.org/>

[^2]: "Ninja (build system)." Wikipedia. Accessed on 12 July 2025\.
      <https://en.wikipedia.org/wiki/Ninja_(build_system)>

[^3]: "A Complete Guide To The Ninja Build System." Spectra - Mathpix. Accessed
      on 12 July 2025\.
      <https://spectra.mathpix.com/article/2024.01.00364/a-complete-guide-to-the-ninja-build-system>

[^4]: "semver - Rust." Accessed on 12 July 2025\.
      <https://creative-coding-the-hard-way.github.io/Agents/semver/index.html>

[^7]: "How Ninja works." Fuchsia. Accessed on 12 July 2025\.
      <https://fuchsia.dev/fuchsia-src/development/build/ninja_how>

[^8]: "The Ninja build system." Ninja. Accessed on 12 July 2025\.
      <https://ninja-build.org/manual.html>

       <https://crates.io/crates/saphyr>

[^15]: "minijinja." crates.io. Accessed on 12 July 2025\.
       <https://crates.io/crates/minijinja>

[^16]: "minijinja." Docs.rs. Accessed on 12 July 2025\.
       <https://docs.rs/minijinja/>

[^17]: "minijinja." wasmer-pack API docs. Accessed on 12 July 2025\.
       <https://wasmerio.github.io/wasmer-pack/api-docs/minijinja/index.html>

[^18]: "Template engine - list of Rust libraries/crates." Lib.rs. Accessed on
       12 July 2025\. <https://lib.rs/template-engine>

[^22]: "shell_quote." Docs.rs. Accessed on 12 July 2025\.
       <https://docs.rs/shell-quote/latest/shell_quote/>

[^24]: "std::process." Rust. Accessed on 12 July 2025\.
       <https://doc.rust-lang.org/std/process/index.html>

[^27]: "Rust Error Handling Compared: anyhow vs thiserror vs snafu." dev.to.
       Accessed on 12 July 2025\.
       <https://dev.to/leapcell/rust-error-handling-compared-anyhow-vs-thiserror-vs-snafu-2003>

[^29]: "Practical guide to Error Handling in Rust." Dev State. Accessed on 12
       July 2025. <https://dev-state.com/posts/error_handling/>

[^30]: "thiserror and anyhow." Comprehensive Rust. Accessed on 12 July 2025\.
       <https://comprehensive-rust.mo8it.com/error-handling/thiserror-and-anyhow.html>

[^31]: "Simple error handling for precondition/argument checking in Rust."
       Stack Overflow. Accessed on 12 July 2025\.
       <https://stackoverflow.com/questions/78217448/simple-error-handling-for-precondition-argument-checking-in-rust>

[^32]: "Nicer error reporting." Command Line Applications in Rust. Accessed on
       12 July 2025\. <https://rust-cli.github.io/book/tutorial/errors.html>
