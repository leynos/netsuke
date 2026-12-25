# Assistant instructions

## Code style and structure

- **Code is for humans.** Write code with clarity and empathy—assume a
  tired teammate will need to debug it at 3 a.m.
- **Comment *why*, not *what*.** Explain assumptions, edge cases, trade-offs, or
  complexity. Don't echo the obvious.
- **Clarity over cleverness.** Be concise, but favour explicit over terse or
  obscure idioms. Prefer code that's easy to follow.
- **Use functions and composition.** Avoid repetition by extracting reusable
  logic. Prefer generators or comprehensions, and declarative code to
  imperative repetition when readable.
- **Small, meaningful functions.** Functions must be small, clear in purpose,
  single responsibility, and obey command/query segregation.
- **Clear commit messages.** Commit messages should be descriptive, explaining
  what was changed and why.
- **Name things precisely.** Use clear, descriptive variable and function names.
  For booleans, prefer names with `is`, `has`, or `should`.
- **Structure logically.** Each file should encapsulate a coherent module. Group
  related code (e.g., models + utilities + fixtures) close together.
- **Group by feature, not layer.** Colocate views, logic, fixtures, and helpers
  related to a domain concept rather than splitting by type.
- **Use consistent spelling and grammar.** Comments must use en-GB-oxendict
  ("-ize" / "-yse" / "-our") spelling and grammar, with the exception of
  references to external APIs. See [Spelling](#spelling).
- **Illustrate with clear examples.** Function documentation must include clear
  examples demonstrating the usage and outcome of the function. Test
  documentation should omit examples where the example serves only to reiterate
  the test logic.
- **Keep file size manageable.** No single code file may be longer than 400
  lines.  Long switch statements or dispatch tables should be broken up by
  feature and constituents colocated with targets. Large blocks of test data
  should be moved to external data files.

## Documentation maintenance

- **Reference:** Use the markdown files within the `docs/` directory as a
  knowledge base and source of truth for project requirements, dependency
  choices, and architectural decisions. Start with
  [documentation contents](docs/contents.md) and
  [repository layout](docs/repository-layout.md) when orienting within the
  project.
- **Update:** When new decisions are made, requirements change, libraries are
  added/removed, or architectural patterns evolve, **proactively update** the
  relevant file(s) in the `docs/` directory to reflect the latest state. Ensure
  the documentation remains accurate and current.
- **Design decisions:** Record design decisions in the relevant design
  document. When a decision is substantive, capture it in an Architectural
  Decision Record (ADR) following the documentation style guide, and reference
  that ADR from the design document.
- **User-facing behaviour:** Update [users' guide](docs/users-guide.md) for
  behaviour or user-interface changes that users should know about. Add
  migration guidance for compatibility or usage changes, and keep maintained
  translations synchronized.
- **Internal interfaces:** Document internally facing interfaces in the
  relevant component architecture document. Document internally facing
  conventions and practices in [developers' guide](docs/developers-guide.md).
- **Build tooling:** When changing build tooling, document the effective
  toolchain, inherited flags, backend and linker selection, and deliberate
  differences between validation commands.
- **Style:** All documentation must adhere to the
  [documentation style guide](docs/documentation-style-guide.md).
- **Accuracy:** Verify changed examples, commands, imports, links, paths, and
  stated guarantees against the implementation. Update maintained copies and
  indexes when names or locations change. Keep transient validation results in
  the PR or execution record.
- **Decision history:** Preserve accepted ADR decisions; record subsequent
  changes as amendments, following the
  [ADR guidance in the documentation style guide](docs/documentation-style-guide.md#architectural-decision-records-adrs).
  Capture proof-driven API, representation, and invariant decisions in the
  design documentation.
- **ADR serials:** Before adding or renumbering an ADR, after every rebase,
  and immediately before publication, run the
  [ADR serial sweep](docs/documentation-style-guide.md#allocating-and-renumbering-adr-serials).
  The earlier claimant keeps the serial; the later claimant renumbers. An
  empty collision list is evidence about the fetched refs, not proof that the
  serial is free.
- **Completed execplans:** Completed execplans are historical documents and
  should reflect the state of the repository at time of implementation. Do not
  retroactively update completed execplan documents to reflect subsequent
  changes in API, structures, or behaviour.
- **ExecPlans:** Keep an ExecPlan's header `Status:` line to one bare value
  from the closed set `DRAFT | APPROVED | IN PROGRESS | BLOCKED | COMPLETE`,
  and move free-text qualifiers into a sentence beneath the header. The plan's
  `Progress` and `Outcomes & retrospective` sections and its roadmap checkbox
  are authoritative over that line. See *ExecPlan* in the
  [documentation style guide](docs/documentation-style-guide.md).

## Planning and verification

- For non-trivial work, prepare or update a self-contained ExecPlan using the
  available planning guidance. Identify the outcome, relevant roadmap and
  design references, prerequisites, scope exclusions, and observable acceptance
  criteria. Signpost relevant documentation and skills.
- Identify affected behavioural contracts, invariants, and failure modes before
  choosing the implementation. Use these to pressure-test the proposed API and
  verification strategy.
- Plan the smallest useful increment. Preserve decision gates and stopping
  conditions; defer abstractions, dependencies, macros, or published components
  until the preceding evidence justifies them.
- Where formal verification is selected, first sketch the independent model,
  premises, invariants, representation relationships, and principal proof
  obligations. Treat proposed lemmas as provisional. Defer detailed proof
  engineering until implementation exposes the verification conditions; do not
  add assumptions, admissions, or trusted proof bodies merely to make
  incomplete proofs pass. Unproved statements may remain in the plan until that
  milestone.
- Give each major milestone explicit acceptance commands, including applicable
  proof checks and the formatting, linting, and test gates. Keep commits
  coherent and useful as rollback points.
- When plan approval is required, deliver the plan for review and wait for
  approval before implementation. Keep the active plan current, and mark
  relevant roadmap entries complete only after their acceptance criteria pass.

## Change quality & committing

- **Atomicity:** Aim for small, focused, atomic changes. Each change (and
  subsequent commit) should represent a single logical unit of work.
- **Quality Gates:** Before considering a change complete or proposing a commit,
  ensure it meets the following criteria:
  - New functionality or changes in behaviour are fully validated by relevant
    unit tests and behavioural tests.
  - Where a bug is being fixed, a unittest has been provided demonstrating the
    behaviour being corrected both to validate the fix and to guard against
    regression.
  - Passes all relevant unit and behavioural tests according to the guidelines
    above.
  - Passes lint checks
  - Adheres to formatting standards tested using a formatting validator.
- **Before review:** Inspect the complete diff, including tests, fixtures,
  scripts, examples, and documentation. Check file-size limits, module
  documentation, doc-comment placement, assertion diagnostics, duplicated test
  setup, and applicable spelling and formatting gates. Link relevant roadmap
  entries, issues, and the ExecPlan in the PR description.
- **Committing:**
  - Only changes that meet all the quality gates above should be committed.
  - Write clear, descriptive commit messages summarizing the change, following
    these formatting guidelines:
    - **Imperative Mood:** Use the imperative mood in the subject line (e.g.,
      "Fix bug", "Add feature" instead of "Fixed bug", "Added feature").
    - **Subject Line:** The first line should be a concise summary of the change
      (ideally 50 characters or fewer).
    - **Body:** Separate the subject from the body with a blank line. Subsequent
      lines should explain the *what* and *why* of the change in more detail,
      including rationale, goals, and scope. Wrap the body at 72 characters.
    - **Formatting:** Use Markdown for any formatted text (like bullet points or
      code snippets) within the commit message body.
  - Do not commit changes that fail any of the quality gates.

## Refactoring heuristics & workflow

- **Recognizing Refactoring Needs:** Regularly assess the codebase for potential
  refactoring opportunities. Perform refactoring when observing:
  - **Long Methods/Functions:** Functions or methods that are excessively long
    or try to do too many things.
  - **Duplicated Code:** Identical or very similar code blocks appearing in
    multiple places.
  - **Complex Conditionals:** Deeply nested or overly complex `if`/`else` or
    `switch` statements (high cyclomatic complexity).
  - **Large Code Blocks for Single Values:** Significant chunks of logic
    dedicated solely to calculating or deriving a single value.
  - **Primitive Obsession / Data Clumps:** Groups of simple variables (strings,
    numbers, booleans) that are frequently passed around together, often
    indicating a missing class or object structure.
  - **Excessive Parameters:** Functions or methods requiring a very long list of
    parameters.
  - **Feature Envy:** Methods that seem more interested in the data of another
    class/object than their own.
  - **Shotgun Surgery:** A single change requiring small modifications in many
    different classes or functions.
- **Abstraction / port / helper policy:** Before implementing an abstraction,
  port, or extracted helper, the agent must:
  1. Sweep the repository and approved dependencies for equivalent behaviour.
     Reuse it unless demonstrably unsuitable. New abstractions must simplify
     the current change or have a concrete reuse case.
  2. Document the new abstraction's intended scope and re-use policy
     (ownership boundaries, permitted call-sites, and composition rules).
  3. Record the decision in the appropriate architecture, design, or
     developers-guide document using `docs/contents.md` as the index to select
     the correct location.
- **Post-Commit Review:** After committing a functional change or bug fix (that
  meets all quality gates), review the changed code and surrounding areas using
  the heuristics above.
- **Separate Atomic Refactors:** If refactoring is deemed necessary:
  - Perform the refactoring as a **separate, atomic commit** *after* the
    functional change commit.
  - Ensure refactoring adheres to the testing guidelines (behavioural tests
    pass before and after, unit tests added for new units).
  - Ensure the refactoring commit itself passes all quality gates.

## Architecture and operational boundaries

- Keep domain policy separate from filesystem, process, network, framework,
  and telemetry adapters. Inject dependencies where needed through existing
  interfaces or narrow closures; avoid speculative layers and dependency cycles.
- Make fallibility, mutation, and side-effects explicit in APIs. Preserve I/O,
  parsing, and permission errors rather than silently converting them into
  absence, `false`, or empty success. Compose side-effects at orchestration
  boundaries; queries must not hide writes or unrelated workflow policy.
- For streams, subprocesses, retries, caches, queues, and background tasks,
  define applicable size limits, deadlines, ownership, cancellation, and
  cleanup. A timeout does not bound accumulated bytes. Include waiting and
  cleanup in the operation's budget. Define partial-failure and retry behaviour
  where updates span multiple effects; keep locks narrow and ordered, avoiding
  holds across awaits or external calls unless explicitly justified.
- Validate untrusted inputs before privileged effects, use structured APIs
  instead of executable string construction, and grant only required
  permissions.
- When performance materially motivates a change, measure realistic inputs and
  distinguish build, execution, queueing, and cache state. Avoid repeated I/O
  or unnecessary allocation in per-item loops and blocking work on async
  executors.

## Rust specific guidance

This repository is written in Rust and uses Cargo for building and dependency
management. Contributors should follow these best practices when working on the
project:

### Borrow checker: Polonius, not NLL

Netsuke compiles with the Polonius alpha analysis, which the dated nightly
pinned in `rust-toolchain.toml` enables by default (see
`docs/adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md`
and `docs/polonius.md`). No `-Z` directive is needed, or wanted: do not add
one. Internal APIs are borrow-centric: lookups and get-or-create accessors
return references, clone keys only on insertion, and build error context lazily.

- **Never** rewrite a site tagged `POLONIUS(...)` into a double lookup
  (`contains_key` + `get_mut`), an `entry(key.clone())` call, or an id/index
  round-trip. Those forms are the NLL-era workarounds this codebase
  deliberately retired; the direct form is compiler-verified.
- **Never** silence a borrow error by adding a defensive `.clone()`, an
  eager error-context computation, or a snapshot `collect()` without first
  compiling the natural borrow-returning form under the project toolchain — it
  usually compiles.
- Respect `POLONIUS-REFUSED(...)` tags: the named constraint (persistent
  identity, lock boundaries, aliasing, suspension points, thread boundaries) is
  permanent. Do not convert those sites to reference-returning forms.
- When adding a new borrow-centric API, record the classification in
  `docs/polonius.md`.

### Trait solver: next-generation, enabled by the pin

The same pinned nightly enables the next-generation trait solver, and Netsuke
assumes it. Write to what the solver accepts: do not contort a design around an
old-solver limitation, and do not add explicit turbofish, redundant bounds, or
intermediate bindings to work around inference that already succeeds. As with
Polonius, the pin is the whole mechanism — do not add a `-Znext-solver`
directive anywhere.

- Run `make check-fmt`, `make lint`, `make doc-coverage`, and `make test`
  before committing. `make test` runs the Rust suite only, and `make lint`
  lints the Python sources and loads the workflow scripts, but it does not run
  the Python suites below. When the change touches a workflow or a
  workflow-contract suite under `tests/workflow_contracts/`, also run
  `make test-workflow-contracts`. When it touches the package's `include` list,
  `build.rs`, or `build_l10n_audit/`, also run `make test-package-verify`,
  which runs Cargo's publish verification build outside the test suite
  (ADR-0059). When it touches the coverage artefact validators under
  `scripts/`, also run `make test-coverage-artifact`;
  `validate-coverage-artifact` is an operator-run validator rather than a test,
  and needs a downloaded artefact directory, so it is not part of this set. No
  one of these targets runs another: `make test-workflow-contracts` does not
  run either coverage-artefact target. These targets wrap the following
  commands, so contributors understand the exact behaviour and policy enforced:
  - `make check-fmt` executes:

    ```sh
    cargo fmt --all -- --check
    ruff format --check .github/scripts scripts tests/workflow_contracts
    mdtablefix --check --git --include-untracked \
      --wrap --renumber --breaks --ellipsis --fences
    ```

    validating Rust, Python, and Markdown formatting without modifying files.
    Ruff runs at the version pinned in the Makefile `RUFF_VERSION` variable
    through `uv tool run`. The Markdown check requires `mdtablefix` 0.6.0 or
    later on `PATH`; the developers' guide documents how to install the
    CI-pinned version. `--git --include-untracked` selects the tracked and
    untracked Markdown files Git does not ignore, and `--check` exits `1` when
    any of them would be reformatted.
  - On Linux, `make lint` executes:

    ```sh
    RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings -Zthreads=8 -Clink-arg=-fuse-ld=mold" \
    RUSTDOCFLAGS="--cfg docsrs -D warnings" cargo doc --workspace --no-deps
    RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings -Zthreads=8 -Clink-arg=-fuse-ld=mold" \
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    env -u CARGO_ENCODED_RUSTFLAGS DYLINT_TOML="$(cat dylint.toml)" \
    RUSTFLAGS="-D warnings" whitaker --lib whitaker_suite \
      --fail-on-no-libraries --no-deps --package netsuke-build \
      --package netsuke-build-slice-fixture \
      --package netsuke-public-api-fixture -- \
      --all-targets --all-features
    # The same pass again with the default features: drop `--all-features`.
    cd test_support && env -u CARGO_ENCODED_RUSTFLAGS \
    DYLINT_TOML="$(cat dylint.toml)" RUSTFLAGS="-D warnings" whitaker \
      --lib whitaker_suite --fail-on-no-libraries --no-deps \
      --package test_support -- --all-targets --all-features
    # And likewise from test_support/ without `--all-features`.
    yamllint --config-file .yamllint.yml .github/workflows
    actionlint
    ```

    The Makefile composes the rustdoc and Clippy `RUSTFLAGS` value from one
    variable; the Whitaker lines take neither it nor the caller's flags. The
    second Whitaker run starts in `test_support/` so that Whitaker loads the
    crate's `dylint.toml` exemption.
    `-Clink-arg=-fuse-ld=mold` is Linux-only, so every sample in this section
    drops it elsewhere — macOS and Windows use their platform linker and the
    value ends `-D warnings -Zthreads=8`. Only that one flag is platform-gated;
    `-Zthreads=8` and `-D warnings` apply everywhere. The flags are restated in
    the Makefile rather than left to `.cargo/config.toml` because an assigned
    `RUSTFLAGS` replaces every `rustflags` table in that file; see *Build
    standard* below.

    linting every target with all features enabled, denying all Clippy
    warnings, running the Whitaker Dylint suite (see
    `docs/whitaker-users-guide.md`; install via `cargo install
    whitaker-installer && whitaker-installer`). `make lint-clippy` runs the
    Clippy-only subset when Whitaker is unavailable. `make lint` also runs
    `make lint-python`, which lints the Python sources with Ruff, Pylint,
    Interrogate, the df12 house lints, and `ambrleaks`, and first runs
    `make lint-workflow-scripts`, which loads every trusted module under
    `.github/scripts` on the Python baseline; see "Python tooling and
    baseline" in `docs/developers-guide.md` for the gate inventory and the
    Python 3.14 baseline it enforces. `make github-actions-lint` validates
    GitHub Actions
    workflows with yamllint and actionlint alone; `make lint` includes it.
    The Makefile curates `$HOME/.cargo/bin`, `$HOME/.local/bin`,
    `$HOME/.bun/bin`, and the Go tool directory onto `PATH` for its recipes,
    so a binary installed with `go install` is found even when the caller's
    `PATH` omits it. Recipes resolve `cargo`, `markdownlint-cli2`, and
    `actionlint` in that shell, never while Make parses the file, so the
    curated `PATH` is what decides. The Go tool directory is `$GOBIN` when
    set, otherwise the `bin` subdirectory of the first `$GOPATH` entry
    (`GOPATH` entries are `;`-separated on Windows and `:` elsewhere),
    otherwise `$HOME/go/bin`; override `GO_BIN` to point at a different
    directory, or pass `ACTIONLINT=/path/to/actionlint` to name the binary
    directly, as CI does.
  - On Linux, `make test` executes:

    ```sh
    RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings -Zthreads=8 -Clink-arg=-fuse-ld=mold" \
    cargo nextest run --workspace --all-targets --all-features
    RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings -Zthreads=8 -Clink-arg=-fuse-ld=mold" \
    cargo test --workspace --doc --all-features
    ```

    The platform caveat stated under `make lint` applies unchanged: the linker
    flag is Linux-only and the rest of the value is not.

    running every unit, integration, and behavioural test through
    [cargo-nextest](https://nexte.st/), then the doctests separately because
    nextest cannot execute them. Both passes deny warnings, and `make test`
    fails if either does. `make test-nextest` and `make doctest` run the
    individual passes. Use `make fmt` (`cargo fmt --all`, then Ruff,
    mdtablefix, and markdownlint-cli2 with `--fix`) to apply formatting fixes
    reported by the formatter check.
  - `make doc-coverage` runs the `make doc-coverage-test` pytest modules first,
    then executes:

    ```sh
    RUSTDOCFLAGS="--cfg docsrs -D warnings" \
    uv run --no-project --python $(PYTHON_BASELINE) \
      scripts/doc-coverage.py --toolchain "$DOC_COVERAGE_TOOLCHAIN" \
      --threshold "$DOC_COVERAGE_THRESHOLD"
    ```

    measuring the share of documented items across every workspace library
    and binary target and failing when the aggregate drops below
    `DOC_COVERAGE_THRESHOLD` (default 80), the bar stated under *Doc-comment
    coverage* below.
- Clippy warnings MUST be disallowed.
- Fix any warnings emitted during tests in the code itself rather than
  silencing them.
- Every `assert!`, `assert_eq!`, and `assert_ne!` invocation must include a
  custom diagnostic message that states the failed expectation and, where
  useful, the relevant values.
- Where a function is too long, extract meaningfully named helper functions
  adhering to separation of concerns and CQRS.
- Where a function has too many parameters, group related parameters in
  meaningfully named structs.
- Keep returned error types semantically focused and small. If a necessary
  payload makes an error variant large, place that payload behind `Box`; use
  `Arc` only when shared ownership or cheap cloning is required.
- Ensure that new features are validated with unit tests using `rstest` and
  behavioural tests using `rstest-bdd` where applicable. Cover happy paths,
  unhappy paths, and relevant edge cases.
- Add snapshot tests using `insta` where structured output, user-interface
  output, diagnostics, or other multivariant output formats need meaningful,
  stable assertions. Keep snapshots focused on stable output boundaries, pair
  them with semantic assertions for business rules and schema contracts, and
  normalize nondeterministic fields before snapshotting. Do not accept brittle
  snapshots that churn after unrelated changes; update snapshots only after
  confirming a snapshot failure identifies a real contract change.
- Add compile-time behaviour tests using `trybuild` where macro expansion,
  trait bounds, feature-gated APIs, or other compile-fail and compile-pass
  contracts are relevant to the requirements. Keep compile-time fixtures free
  of unrelated runtime work.
- **No cold compilation in tests.** A running test must never pay for a cold
  dependency build. If a test starts its own Cargo or compiler build (through
  `trybuild`, for example), a warm-up step must fill the target directory that
  build uses before the timed suite starts, with that build's own features,
  compiler flags, target and profile. Add the test to the repository's warm-up
  step, or create one if there is none. Do not raise a timeout, add a retry or
  rerun the suite to get past a cold build.
- **No online Cargo installations in tests.** Tests must not run `cargo install`
  or `cargo binstall` against a registry or any other network source, nor
  download tools or crates in any other way. Install the tools a test needs
  before the suite, at a pinned version, and run nested Cargo commands with
  `--offline` against dependencies that `cargo fetch --locked` has already
  fetched. Tests of installation logic must use a stand-in for the installer.
- Add end-to-end tests where a change affects externally observable workflows,
  integration contracts, persistence, command-line behaviour, network
  boundaries, UI flows, or other system-level behaviour.
- Select verification proportionately: named examples or `rstest` tables for
  finite contracts, `proptest` for broad input spaces or operation sequences,
  and `kani` for exhaustive exploration within explicit bounds. Use `verus` for
  selected lemmas or contractual invariants requiring unbounded proof over a
  suitable semantic model. Proofs must establish the property from appropriate
  premises, not restate or assume it. Straightforward integration and
  presentation work must not acquire artificial proof obligations. Keep
  executable integration and behavioural tests alongside proofs.
- Run relevant unit, behavioural, property, model-checking, proof, and
  end-to-end suites before and after making any change.
- Every module **must** begin with a module level (`//!`) comment explaining the
  module's purpose and utility, including test modules and fixture crate roots.
- Every public and private function and method **must** carry a `///` doc
  comment: an imperative one-line summary starting with a verb, a rationale
  paragraph only where a design choice is non-obvious, and a `# Errors` section
  on functions returning `Result` whose failure semantics are not obvious from
  the summary. Do not add `# Arguments` or `# Returns` boilerplate; it is not
  used in this codebase. See *Doc-comment coverage* below for the metric and
  its exemptions.

- Prefer immutable data and avoid unnecessary `mut` bindings.
- Clone to express intentional ownership, sharing, or snapshot semantics;
  prefer borrowing or ownership transfer when a new owned value is unnecessary.
- Use explicit version ranges in `Cargo.toml` and keep dependencies up-to-date.
- Avoid `unsafe` code unless absolutely necessary, and document any usage
  clearly with a "SAFETY" comment.
- Place function attributes **after** doc comments.
- Do not use `return` in single-line functions.
- Use predicate functions for conditional criteria with more than two branches.
- Lints must not be silenced except as a **last resort**.
- Lint rule suppressions must be tightly scoped and include a clear reason.
- Use item-scoped `#[expect(lint, reason = "...")]`; blanket allowances and
  artificial references that hide unused code are forbidden. Narrow feature and
  test-support compilation boundaries instead. Delete unused helpers unless
  concrete tracked work justifies a temporary expectation linked to that work.
- Use `concat!()` to combine long string literals rather than escaping newlines
  with a backslash.
- Prefer single line versions of functions where appropriate. i.e.,

  ```rust
  pub fn new(id: u64) -> Self { Self(id) }
  ```

  Instead of:

  ```rust
  pub fn new(id: u64) -> Self {
      Self(id)
  }
  ```

- Use NewTypes to model domain values and eliminate "integer soup". Reach for
  `newt-hype` when introducing many homogeneous wrappers that share behaviour;
  add small shims such as `From<&str>` and `AsRef<str>` for string-backed
  wrappers. For path-centric wrappers implement `AsRef<Path>` alongside
  `into_inner()` and `to_path_buf()`. Prefer explicit tuple structs whenever
  bespoke validation or tailored trait surfaces are required, customizing
  `Deref`, `AsRef`, and `TryFrom` per type. Use `the-newtype` when defining
  traits and needing blanket implementations that apply across wrappers
  satisfying `Newtype + AsRef/AsMut<Inner>`, or when establishing a coherent
  internal convention that keeps trait forwarding consistent without per-type
  boilerplate. Combine approaches: lean on `newt-hype` for the common case,
  tuple structs for outliers, and `the-newtype` to unify behaviour when owning
  the trait definitions.
- Use `cap_std` and `cap_std::fs_utf8` / `camino` in place of `std::fs` and
  `std::path` for enhanced cross-platform support and capabilities oriented
  filesystem access.

### Doc-comment coverage

The aggregate doc-comment coverage of the workspace stays at or above 80% of
the items Rustdoc counts; `make doc-coverage` measures and enforces the bar.
The metric runs `cargo rustdoc --show-coverage` over every library and binary
target, counts private items too, and sums the documented share across the
workspace. The threshold is overridable with `DOC_COVERAGE_THRESHOLD`, and the
toolchain with `DOC_COVERAGE_TOOLCHAIN`, which the target passes to the script
as `--toolchain`.

- Public **and** private functions and methods carry `///` docs per the
  style above; there is no private-helper carve-out.
- Rustdoc's own counting excludes trait-implementation overrides, so a
  concrete `Display::fmt`, `FromStr::from_str`, `Serialize`, `Deserialize`,
  `Drop::drop`, or similar does not need `///` docs to satisfy the metric.
  Inherent `impl`-block methods count like any other item and must carry `///`
  documentation. Modules count like any other item and must begin with a
  module-level `//!` comment explaining their purpose and utility.
- Test functions (`#[test]` / `#[rstest]`) live in `cfg(test)` modules that
  Rustdoc does not compile, so they are not counted; do not add `///` docs to
  them.
- Doc-comment exemptions are last resort only, tightly scoped, and justified
  at the point of use, mirroring the narrowly-scoped rationale pattern in
  `.codescene/code-health-rules.json`.

### Testing

- The non-doctest suite runs under [cargo-nextest](https://nexte.st/), which
  executes each test in its own process. Continuous integration (CI) pins the
  version in `NEXTEST_VERSION` in `.github/workflows/ci.yml`. Read the pin from
  the workflow rather than copying the number, then install that exact version
  locally so local runs match CI:

  ```sh
  NEXTEST_VERSION="$(sed -n "s/.*NEXTEST_VERSION: '\(.*\)'.*/\1/p" \
    .github/workflows/ci.yml)"
  cargo install cargo-nextest --locked --version "$NEXTEST_VERSION"
  # or, for a prebuilt binary:
  cargo binstall --no-confirm "cargo-nextest@$NEXTEST_VERSION"
  ```

- The runner is configured by `.config/nextest.toml` at the repository root.
  Its scope and no-blanket-retry policy are documented under "Test execution" in
  `docs/developers-guide.md`. Environment-dependent tests use injected
  providers or isolated child processes; there is no serialized environment
  test group. Do not add retries to hide a flaky test; fix the test.
- For each changed behaviour, identify a plausible incorrect implementation
  and ensure the test rejects it. Assert observable results, errors, and
  side-effects; mock calls or configuration text alone do not prove execution.
  Negative tests must establish the precondition that would expose the defect.
- Exercise the boundary that owns the promise: public API, executable, or
  protocol adapter. Private-helper tests complement this coverage. Fakes must
  support relevant failures and verify their propagation through orchestration.
  Test local integration contracts rather than third-party tools themselves.
- Test relevant partial failures, cancellation, shutdown, and cleanup with
  deterministic coordination where practical. Avoid relying solely on sleeps or
  exact deltas from shared global counters. Restore fixture resources even when
  assertions fail, and account for host capabilities and privileges.
- Use `rstest` fixtures for shared setup.
- Replace duplicated tests with `#[rstest(...)]` parameterized cases.
- Prefer `mockall` for ad hoc mocks/stubs.
- **In-process environment mutation is FORBIDDEN in tests.** No test executing
  inside the harness process may call `std::env::set_var`,
  `std::env::remove_var`, or any helper wrapping them. This binds unit tests,
  integration-test binaries, and in-process behavioural tests such as
  `rstest-bdd` steps alike.
- **Inject the environment instead.** Any behaviour depending upon environment
  variables must accept an injected environment: `mockable::Env`, with
  `mockable::DefaultEnv` supplied in production and `mockable::MockEnv` in
  tests. A narrow closure seam of the same shape is acceptable where a trait
  object would be disproportionate. Production code must not reach for
  `std::env::var`/`var_os` outside the thin adapter that constructs the
  injected value.
- **Process-wide locks are not an escape hatch.** Serializing environment
  mutation behind a shared `Mutex`, `OnceLock`, or `serial_test` attribute is
  not an accepted fallback. It serializes the suite, defeats property-based
  tests that run many cases within one process, and leaves the ambient
  dependency embedded in the production signature. Where injection looks
  impossible the signature is wrong; correct the signature.
- **`EnvLock`, `CwdGuard`, and `EnvVarGuard` are retired.** They do not relax
  the rule against process-wide locks. Do not restore or replace them; follow
  the injected seam decision in
  [ADR-0008](docs/adrs/adr-0008-environment-seam-taxonomy.md).
- **Subprocess isolation is the sole exemption.** End-to-end behavioural tests
  invoking `netsuke` through `assert_cmd` may configure the environment via
  `Command::env`/`Command::env_clear`, because the mutation is confined to the
  child process. A test manipulating the environment in-process does not
  qualify, whatever layer it claims to occupy. The `Sandbox` runners in
  `test_support/src/build_tools/sandbox/mod.rs` are the accepted local form for
  helpers that spawn `make` or `scripts/` entry points: they use
  `std::process::Command` with `env_clear`, so the mutation is confined to the
  child process.

### Executable documentation

Every new fenced example in `README.md`, `docs/users-guide.md`,
`docs/stdlib-yaml-and-jinja-guide.md`, or `docs/v0-1-0-migration-guide.md`
needs a stable `tested-example` marker, an entry in `EXPECTED_EXAMPLE_IDS` (or,
for the migration guide, in the `EXAMPLE_IDS` list of the module that checks
it), and validation appropriate to its domain. The YAML language tag alone does
not identify a Netsukefile: workflow fragments and other YAML examples need
their own semantic contract, not inclusion in Netsukefile generation or
execution cases. Run `make test-documentation-contracts` for the loader,
exact-set registry, and semantic documentation contracts. For changes to these
examples, also run `make check-fmt`, `make lint`, `make doc-coverage`,
`make markdownlint`, `make test`, and `make test-workflow-contracts`.

### Dependency management

- **Mandate caret requirements for all dependencies.** All crate versions
  specified in `Cargo.toml` must use SemVer-compatible caret requirements (e.g.,
  `some-crate = "1.2.3"` (equivalent to `^1.2.3`). This is Cargo's default and
  allows for safe, non-breaking updates to minor and patch versions while
  preventing breaking changes from new major versions. This approach is
  critical for ensuring build stability and reproducibility.
- **Prohibit unstable version specifiers.** The use of wildcard (`*`) or
  open-ended inequality (`>=`) version requirements is strictly forbidden, as
  they introduce unacceptable risk and unpredictability. Tilde requirements (
  `~`) should only be used where a dependency must be locked to patch-level
  updates for a specific, documented reason.

### Error handling

- **Prefer semantic error enums**. Derive `std::error::Error` (via the
  `thiserror` crate) for any condition the caller might inspect, retry, or map
  to an HTTP status.
- **Use an *opaque* error only at the app boundary**. Use `eyre::Report` for
  human-readable logs; these should not be exposed in public APIs.
- **Never export the opaque type from a library**. Convert to domain enums at
  API boundaries, and to `eyre` only in the main `main()` entrypoint or
  top-level async task.
- In tests, prefer `.expect(...)` over `.unwrap()` to surface clearer failure
  diagnostics.
- In production code and shared fixtures, avoid `.expect()` entirely: return
  `Result` and use `?` to propagate errors instead of panicking.
- Keep `expect_used` **strict**; do not suppress the lint.
- Recognize that `allow-expect-in-tests = true` **doesn’t cover** helpers
  outside `#[cfg(test)]` or `#[test]`; avoid `expect` in such fixtures.
- Use `anyhow`/`eyre` with `.context(...)` to **preserve backtraces** and
  provide clear, typed failure paths.
- Update helpers (e.g., `set_dir`) to **return errors** rather than panicking.
- Consume fallible fixtures in `rstest` by **making the test return `Result`**
  and applying `?` to the fixture.

### Observability

- Use `tracing` for logging and diagnostics. Prefer structured
  `tracing::{trace, debug, info, warn, error}` events and spans over `println!`,
  `eprintln!`, or direct `log` macros. Add fields for identifiers, state, and
  error context so downstream subscribers can filter and correlate events
  without parsing message text.
- Use `#[tracing::instrument]` or explicit spans around request handling,
  command execution, retries, background jobs, and other meaningful units of
  work. Do not hold `Span::enter()` guards across `.await`; use
  `Instrument::instrument` or scoped synchronous spans instead.
- Use the `metrics` crate for metric emission where usage, uptake, failure,
  or mitigation metrics are required. Prefer `counter!` for cumulative events,
  `gauge!` for values that rise and fall, and `histogram!` for distributions
  such as latency or payload size.
- Describe emitted metrics with `describe_counter!`, `describe_gauge!`, or
  `describe_histogram!` where the unit or purpose is not obvious from the
  metric name. Keep metric names stable and labels low-cardinality; do not put
  user input, request IDs, paths with unbounded parameters, or raw error
  strings into labels.
- Libraries may emit `metrics` and `tracing` instrumentation, but must not
  install global recorders or subscribers. Applications should initialize
  exporters/subscribers once, as early as practical in startup.
- Keep secrets, credentials, raw payloads, and sensitive paths out of logs,
  errors, traces, and snapshots. Prefer stable error categories and bounded
  contextual fields over arbitrary error text.
- For new operational telemetry, document and exercise the application's
  collection path. Verify a relevant event produces a non-zero signal through
  that path; helper-only assertions or comparisons of zero counters do not
  establish useful instrumentation.

## Markdown guidance

- Validate Markdown files using `make markdownlint`. This target also runs
  the spelling gate, the shared en-GB-oxendict (Oxford) spelling check.
- Run `make fmt` after any documentation changes to format all Markdown
  files and fix table markup.
- Validate Mermaid diagrams in Markdown files by running `make nixie`.
- Markdown paragraphs and bullet points must be wrapped at 80 columns.
- Code blocks must be wrapped at 120 columns.
- Tables and headings must not be wrapped.
- Use dashes (`-`) for list bullets.
- Use GitHub-flavoured Markdown footnotes (`[^1]`) for references and
  footnotes.
- Avoid first-person prose outside README and BDD feature files; allow
  second-person prose in README, AGENTS, BDD feature files, and agent skill
  directories. These exceptions qualify the documentation style guide.
- Quoted API names and identifiers retain upstream spelling. Mark them as
  code using backticks or fenced blocks rather than adding spelling exceptions.
- The spelling gate runs `typos`; run `typos --write-changes` to apply its
  corrections mechanically.

<!-- typos-config-builder:agents-md:start -->

## Spelling

- `make spelling` runs the pinned `typos-config-builder gate`, which
  regenerates `typos.toml` from the shared en-GB-oxendict dictionary and
  `typos.local.toml`, then checks spelling and the shared phrase corrections.
- `typos.toml` is generated: never edit it by hand. Put narrow
  repository-specific exceptions in `typos.local.toml`, as exact or full-line
  patterns rather than bare accepted words.
- When `make spelling` changes `typos.toml`, commit the regenerated file. If
  the change is unrelated to your work, commit it in a separate base pull
  request and stack your branch on it, so each review diff stays focused.

<!-- typos-config-builder:agents-md:end -->

## Project documentation

Record design decisions in the design document. Where a decision is
substantive, record it in an ADR document following the documentation style
guide, then reference that ADR from the design document.

Update `docs/users-guide.md` for any change to application behaviour or user
interface that a user should know about. Document internally facing interfaces
or practices in the relevant component architecture document. Document
internally facing conventions or practices in `docs/developers-guide.md`.

## Build standard

The `mold` linker and the parallel `rustc` frontend (`-Zthreads=8`) are the
**defaults** for development, test, lint, and typecheck builds. They are
committed to `.cargo/config.toml`, which Cargo auto-discovers, so a bare
`cargo build` gets them too. The Linux table also names the repository-owned
`.cargo/mold-linker` wrapper in its `linker` key: an exported `RUSTFLAGS`
displaces the `rustflags` tables but not that key, so the wrapper is what keeps
mold selected on a worker that exports its own flags. The Cranelift codegen
backend is deliberately not part of the standard and a contract refuses one;
the developers' guide records why.

Run `make install-build-tools` to install the pinned nightly and, on Linux, the
pinned `mold` release. `make check-build-tools` preflights those prerequisites,
and is a prerequisite of `make build`, `make test`, `make lint`, and
`make typecheck`, so a missing tool reports an installation hint before Cargo
runs. Linux hosts use `mold`; macOS and Windows keep their platform linker,
which the `cfg(target_os = "linux")` gate in the configuration expresses.

Three build shapes are excluded and must stay excluded:

- **Release and packaging.** The release recipe assigns `RUSTFLAGS` so the
  configuration's `rustflags` tables do not apply, and sets
  `NETSUKE_PLATFORM_LINKER=1` so the `linker` wrapper does not select mold. A
  shipped artefact is built on the platform linker and a single-threaded
  frontend.
- **Coverage.** A build whose output is a measurement is a reproducibility
  claim. The coverage steps assign `RUSTFLAGS` at the step itself, carry neither
  `-Zthreads` nor the linker flag, and set `NETSUKE_PLATFORM_LINKER=1` for the
  same reason.
- **Kani.** `KANI_RUSTFLAGS` takes none of the standard, because `cargo kani`
  drives `rustc` through `kani-compiler` on its own bundled toolchain. It keeps
  the inherited flags, appends `-D warnings` by assigning `RUSTFLAGS`, and sets
  `NETSUKE_PLATFORM_LINKER=1` so the `linker` key is opted out too.

Cargo picks a single `rustflags` source rather than merging them: a matching
`[target.*]` table replaces `[build] rustflags`, and an externally set
`RUSTFLAGS` replaces both. Every gate recipe assigns `RUSTFLAGS` to deny
warnings, so the standard's flags are restated in the Makefile and composed
into that value. Changing one source without the other fails a contract test;
do not "simplify" by deleting a restatement. The `linker` key is not displaced
by an exported `RUSTFLAGS`, so the exclusions for it are the explicit
`NETSUKE_PLATFORM_LINKER=1` opt-out, also held by contract tests.

There is no separate accelerated target. `make build`, `make test`,
`make lint`, and `make typecheck` are the build targets, and they all run on
the standard. See "The build standard" in
[developers' guide](docs/developers-guide.md) for the full ownership boundary,
the benchmark, and the fallback behaviour.
