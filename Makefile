.PHONY: help all clean fetch test test-nextest proptest test-documentation-contracts doctest test-default-features lint-default-features test-kani-mutations test-mutation-selection test-workflow-contracts test-read-policy test-windows-msi-release-rank test-release-admission test-downstream-canary test-coverage-artifact test-linux-package-metadata test-ci-scripts test-prover-tools-integration test-package-verify test-release-publication build release release-rehearsal lint lint-clippy lint-whitaker lint-python interrogate lint-workflow-scripts github-actions-lint doc-coverage doc-coverage-test validate-coverage-artifact fmt check-fmt typecheck typecheck-python markdownlint spelling nixie install-kani kani-check kani-full kani-ir test-kani-scope-wrapper test-kani-check-isolation test-verus-e2e install-verus verus formal-pr install-build-tools check-build-tools bench-build bench-config-load bench-glob-expansion ortho-config-guides check-ortho-config-guides check-ortho-config-guides-pristine

# `release-rehearsal` hands the caller's literal ref to the recipe through the
# environment. This must be defined before the first `$(shell ...)` call: Make
# expands automatically exported command-line variables in a shell function's
# environment, so a ref containing an unterminated `$(` would stop Make before
# the target runs. `$(value ...)` reads the text without expanding it, and
# `override` replaces the recursive command-line value with that literal. The
# conditional keeps the variable out of every other goal. It is not a
# target-specific assignment: macOS ships GNU Make 3.81, which rejects the
# `private` and `override` target-specific modifiers with "multiple target
# patterns".
ifeq ($(filter release-rehearsal,$(MAKECMDGOALS)),release-rehearsal)
override RELEASE_REF := $(value RELEASE_REF)
export RELEASE_REF
endif
||||||| parent of 4ee5f64f2 (Generate navigable OrthoConfig guide copies (#1246))
.PHONY: help all clean fetch test test-nextest proptest test-documentation-contracts doctest test-default-features lint-default-features test-kani-mutations test-mutation-selection test-workflow-contracts test-read-policy test-windows-msi-release-rank test-release-admission test-downstream-canary test-coverage-artifact test-linux-package-metadata test-ci-scripts test-prover-tools-integration test-package-verify test-release-publication build release lint lint-clippy lint-whitaker lint-python interrogate lint-workflow-scripts github-actions-lint doc-coverage doc-coverage-test validate-coverage-artifact fmt check-fmt typecheck typecheck-python markdownlint spelling nixie install-kani kani-check kani-full kani-ir test-kani-scope-wrapper test-kani-check-isolation test-verus-e2e install-verus verus formal-pr install-build-tools check-build-tools bench-build bench-config-load bench-glob-expansion

RUST_TOOLCHAIN_FILE ?= rust-toolchain.toml
# Export this path before shell probes expand it, so Make does not interpolate
# an override into the shell command line.
export RUST_TOOLCHAIN_FILE
# Threshold and toolchain for the Rustdoc doc-comment coverage gate. The
# threshold mirrors the 80% bar stated in AGENTS.md; the toolchain recollects
# the channel from rust-toolchain.toml through the repository's one strict
# reader, so overriding either stays independent. The default is deliberately
# empty: the recipe runs the reader, which refuses a missing or malformed file
# with the same `toolchain:` diagnostic every other consumer gives. A parse-time
# `$(shell ...)` probe would swallow that failure and hand the script an empty
# channel, which it would then silently re-derive for itself.
DOC_COVERAGE_THRESHOLD ?= 80
DOC_COVERAGE_TOOLCHAIN ?=
# Exported rather than interpolated into the recipe line. Passing the values
# through the environment means a toolchain or threshold containing a quote
# cannot inject commands into the shell command line; the child script reads
# them from its environment instead.
export DOC_COVERAGE_THRESHOLD DOC_COVERAGE_TOOLCHAIN

APP ?= netsuke
# A bare command name, resolved by the recipe shell. That shell is the only one
# that receives the curated PATH below, which is where `$HOME/.cargo/bin` is
# added; a parse-time `command -v` probe would query the environment Make was
# started with instead, and what that environment exports to a shell function
# is neither documented nor stable across Make releases.
CARGO ?= cargo
# Kani is installed into the active Cargo home; its targets name that binary
# directly so PATH can keep the pinned build-tools directory first for mold.
CARGO_HOME ?= $(HOME)/.cargo
# The compiled Kani installer invokes `cargo kani` by name. Export the home so
# its recipe can prefer the newly installed subcommand for that invocation.
export CARGO_HOME
# The default must be defined before the export: `export CARGO` on its own
# would define the variable empty and shadow the `?=` default for every recipe.
export CARGO
# Pass `--locked` through only when a caller asks for lockfile verification.
# Keeping the default empty preserves the interactive inner-loop behaviour.
CARGO_LOCKED ?=
# Extra build-parallelism flags for plain Cargo invocations, e.g. `-j 4`.
BUILD_JOBS ?=
# The same concept for cargo-nextest, which spells build parallelism
# `--build-jobs N` and reserves `-j` for test concurrency. Keep the two
# variables separate so a `-j` value is never reinterpreted as a test-thread
# count.
NEXTEST_BUILD_JOBS ?=
# Explicit nextest process concurrency. Keep this distinct from compiler build
# parallelism: `cargo-nextest` uses `-j` for test processes, not Cargo jobs.
NEXTEST_TEST_JOBS ?=
CLIPPY_FLAGS ?= --workspace --all-targets --all-features -- -D warnings
KANI ?= "$(CARGO_HOME)/bin/cargo-kani"
# Escape shell single quotes so the maintainer diagnostic prints the command as
# one value even when the active Cargo home contains an apostrophe.
KANI_SHELL_ARG := $(subst ','"'"',$(KANI))
KANI_FLAGS ?=
# Use the verified archive on its supported host; retain Cargo installation
# for developers on other platforms. CI sets explicit cached install flags.
KANI_INSTALL_FLAGS ?= $(if $(filter Linux-x86_64,$(KANI_HOST_TRIPLE)),,--compile)
KANI_VERSION_FILE ?= tools/kani/VERSION
# Where the mutation prewarm's observer publishes its evidence record. The
# first Nextest invocation reads this path from the environment and the summary
# script reads the file after Nextest returns, so both must agree on one fixed
# location. It lives under `target/` because that is ignored, and it is
# overridable so the Make harness can keep its record out of the checkout.
KANI_PREWARM_RECORD ?= target/kani-mutation-prewarm/record.json
# Exported so the recipe can interpolate it through the shell rather than
# through Make. A path containing an apostrophe is then an ordinary value
# instead of breaking a single-quoted command line.
export KANI_PREWARM_RECORD

# The cargo-mutants release the ordinary mutation lane installs. The shared
# workflow declares this default; `test-mutation-selection` asserts the local
# binary matches it, so the selection evidence and the lane agree by
# measurement rather than by recollection.
CARGO_MUTANTS_VERSION_FILE ?= tools/cargo-mutants/VERSION
# The development build standard: the `mold` linker and the parallel `rustc`
# frontend are the defaults for development, test, lint, and typecheck builds.
# `.cargo/config.toml` carries them so a bare `cargo` invocation gets them too;
# release and coverage builds are excluded there and below. The toolchain is not
# pinned separately — the standard uses the repository's own nightly from
# `rust-toolchain.toml`.
MOLD_VERSION_FILE ?= tools/mold/VERSION
MOLD_SHA256SUMS_FILE ?= tools/mold/SHA256SUMS
BUILD_TOOLS_PREFIX ?= $(HOME)/.local
# Exported rather than interpolated into the recipes. Make hands an exported
# variable to the child process directly, so a path containing a quote cannot
# break the command line the shell parses; a `VAR='$(VAR)'` prefix could.
export MOLD_VERSION_FILE MOLD_SHA256SUMS_FILE
export BUILD_TOOLS_PREFIX

# Cargo picks a single `rustflags` source rather than merging them, and an
# externally set `RUSTFLAGS` outranks every `rustflags` table in
# `.cargo/config.toml`. Every gate target below sets `RUSTFLAGS` to deny
# warnings, and CI's `setup-rust` exports the same value for a whole job, so
# without restating the flags here the gates would silently fall back to the
# platform linker and a single-threaded frontend while still reporting success.
# tests/makefile_test_target/rustflags.rs holds these variables equal to the
# configuration file; changing one without the other fails that test.
STANDARD_THREADS_FLAG ?= -Zthreads=8
STANDARD_MOLD_FLAG ?= -Clink-arg=-fuse-ld=mold
# `mold` ships for Linux only. macOS and Windows keep their platform linker,
# matching the `cfg(target_os = "linux")` gate in `.cargo/config.toml`.
BUILD_HOST_OS := $(shell uname -s)
BUILD_HOST_ARCH := $(shell uname -m)
KANI_HOST_TRIPLE := $(BUILD_HOST_OS)-$(BUILD_HOST_ARCH)
STANDARD_RUSTFLAGS = $(STANDARD_THREADS_FLAG)$(if $(filter Linux,$(BUILD_HOST_OS)), $(STANDARD_MOLD_FLAG))
# Warnings-as-errors plus the standard, appended to whatever the caller set.
GATE_RUSTFLAGS = RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }-D warnings $(STANDARD_RUSTFLAGS)"
# A debug build that keeps the caller's warning policy rather than imposing one.
DEBUG_RUSTFLAGS = RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(STANDARD_RUSTFLAGS)"
# Release builds take neither the parallel frontend nor `mold`: assigning
# `RUSTFLAGS` at all, even to an empty inherited value, displaces the
# configuration file's `rustflags` tables, which is the whole mechanism. The
# configuration's `linker` key is not displaced, so the wrapper is opted out
# explicitly; without that, the shipped artefact would still link with `mold`.
# The configuration names no codegen backend at all, so nothing else is needed.
RELEASE_RUSTFLAGS = NETSUKE_PLATFORM_LINKER=1 RUSTFLAGS="$${RUSTFLAGS-}"
# Kani denies warnings like the gates, but takes none of the standard: it drives
# `rustc` through `kani-compiler` on its own bundled toolchain, so the parallel
# frontend and `mold` would neither apply nor be honoured there. Inherited flags
# still survive, since `cargo kani` appends this value to its own. The linker
# wrapper is opted out for the same reason.
KANI_RUSTFLAGS = NETSUKE_PLATFORM_LINKER=1 RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }-D warnings"
# Command name, resolved by the recipe shell from the curated PATH, which
# carries `$HOME/.bun/bin` where the global markdownlint install lands.
MDLINT ?= markdownlint-cli2
# `make fmt` and `make check-fmt` call mdtablefix directly. `--git` selects the
# Markdown files Git tracks and `--include-untracked` adds the untracked files
# Git does not ignore, so a new document is formatted before it is staged.
# `--git` skips symbolic links, so CRUSH.md (a link to AGENTS.md) is never
# rewritten or checked twice. Both modes need mdtablefix 0.6.0 or later; CI
# pins the version in MDTABLEFIX_VERSION in .github/workflows/ci.yml.
MDTABLEFIX ?= mdtablefix
MDTABLEFIX_SELECT = --git --include-untracked
MDTABLEFIX_RULES = --wrap --renumber --breaks --ellipsis --fences
NIXIE ?= nixie
YAMLLINT ?= yamllint
# Go separates `GOPATH` entries with the platform list separator: `;` on
# Windows, `:` elsewhere. `go install` writes to the `bin` directory of the
# *first* entry, so split on that separator and keep the first one; appending
# `/bin` to a whole list would curate `$GOPATH` itself and omit the directory Go
# actually installs into.
GOPATH_SEPARATOR := $(if $(filter Windows_NT,$(OS)),;,:)
# `go install` writes to `$GOBIN` when set, otherwise that first `$GOPATH` entry's
# `bin`, otherwise `$HOME/go/bin`. The directory is absent from a minimal caller
# PATH, so name it once here and curate it on PATH below, next to the other user
# tool directories.
GO_BIN ?= $(if $(GOBIN),$(GOBIN),$(if $(GOPATH),$(word 1,$(subst $(GOPATH_SEPARATOR), ,$(GOPATH)))/bin,$(HOME)/go/bin))
# Exported so the `github-actions-lint` preflight can name the directory from
# the recipe shell rather than interpolating a path into the command line.
export GO_BIN
# Command name, resolved by the recipe shell like CARGO and MDLINT above, so an
# absolute `ACTIONLINT=/path/to/actionlint` still overrides it (CI does that).
# The `github-actions-lint` preflight reports the Go tool directory when the
# lookup fails, instead of letting the recipe die with a bare exit 127.
ACTIONLINT ?= actionlint
export ACTIONLINT
# Single source of truth for the shared spelling gate; the Makefile and CI
# both consume it, so the pinned builder cannot drift apart.
TYPOS_CONFIG_BUILDER_VERSION ?= v0.1.3
YAMLLINT_VERSION ?= 1.38.0
UV ?= uv
UV_ENV = UV_CACHE_DIR=.uv-cache UV_TOOL_DIR=.uv-tools

# The CV-005 CodeScene contracts live in shared-actions and run from a full
# commit, so a fix is a pin bump. `.github/cv005.toml` holds this repository's
# parameters and lane pairing.
CV005_CONTRACTS_REF ?= 3754876bc4e94dc65c83af3def37828934f8f65e
CV005_CONTRACTS = $(PUBLIC_GIT_SOURCE_ENV) $(UV_ENV) $(UV) tool run --python $(PYTHON_BASELINE) \
	--from 'git+https://github.com/leynos/shared-actions@$(CV005_CONTRACTS_REF)\#subdirectory=packages/cv005-contracts' \
	cv005-contracts
# Public GitHub tool sources must not inherit URL rewrites or custom Git
# helper paths from the invoking environment.
PUBLIC_GIT_SOURCE_ENV = env -u GIT_EXEC_PATH GIT_CONFIG_COUNT=0
# The Python baseline every uv-driven helper pins. Bump this alongside the
# `target-version`/`py-version` settings in pyproject.toml and the
# `python-version` inputs in .github/workflows/ci.yml, release.yml, and
# build-and-package.yml; the workflow contract tests hold the Makefile and CI
# in sync.
PYTHON_BASELINE ?= 3.14
# Every pytest suite here runs under pytest-xdist: serial pytest leaves most of
# a paid runner's cores idle. `-n auto` sizes the pool to the runner.
PYTEST_XDIST_WITH ?= --with pytest-xdist==3.8.0
PYTEST_XDIST_ARGS ?= -n auto
COVERAGE_ARTIFACT_DIR ?= coverage-artifact
# Pin Ruff so `make` invokes the same version everywhere; floating the version
# causes version-skew lint failures because rule sets differ between releases.
# CI pins the same value in .github/workflows/ci.yml; a contract test in
# tests/workflow_contracts keeps the two from drifting apart.
RUFF_VERSION ?= 0.16.4
RUFF = $(UV_ENV) $(UV) tool run --from ruff==$(RUFF_VERSION) ruff
# Pin Interrogate so documentation coverage is stable between local and CI
# runs. The repository uses it only as a quality gate; it is not a Python
# distribution and does not need project metadata.
INTERROGATE_VERSION ?= 1.7.0
INTERROGATE = $(UV_ENV) $(UV) tool run --python $(PYTHON_BASELINE) \
	--from 'interrogate==$(INTERROGATE_VERSION)' \
	interrogate
# Level 2 prints a MISSED row per undocumented definition, which the
# `interrogate` target fails on: the rounded percentage alone passes a lone gap.
INTERROGATE_FLAGS ?= -vv --fail-under 100
# Pin ty so `make` and CI invoke the same typechecker release. ty is pre-1.0
# and diagnostics shift between releases, so an unpinned install breaks the
# typecheck gate without any code change. Bump deliberately and fix new
# diagnostics in the same commit.
TY_VERSION ?= 0.0.74
# The CI helper scripts under scripts/ci declare these in their PEP 723
# blocks; scripts/tests/test_ci_scripts_metadata.py holds the two in step, so
# `uv run --script` in CI and the test and typecheck gates resolve one release.
# cuprum is a PyPI release, not a git ref: the scripts and the older
# `scripts/` helpers share one `run_sync` signature, and a git pin would give
# `make typecheck-python` a different cuprum from the one those helpers
# declare, so no single resolution could satisfy both.
CYCLOPTS_VERSION ?= 4.25.3
CUPRUM_VERSION ?= 0.1.0
MARKDOWN_IT_VERSION ?= 4.2.0
CI_SCRIPT_DEPS = --with cyclopts==$(CYCLOPTS_VERSION) --with cuprum==$(CUPRUM_VERSION)
# Every Python source the repository owns. Ruff and Pylint resolve their own
# configuration and exclusions from pyproject.toml, so these paths only bound
# the walk.
PYTHON_SOURCES = .github/scripts scripts tests/workflow_contracts
# Reader-facing OrthoConfig guide copies are generated from the pristine
# imports under docs/. Generation uses the pinned Markdown formatter so the
# copies match `check-fmt` exactly; `fmt` verifies the imports afterwards.
ORTHO_CONFIG_GUIDES = $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
	scripts/ortho_config_guides.py --mdtablefix "$(MDTABLEFIX)"
# Every Python file the repository owns, for the docstring-presence gate: the lint
# sources above plus the package-validation helper under .github.
INTERROGATE_SOURCES = $(PYTHON_SOURCES) .github/package-validation
# Pylint must run on the Python baseline so it parses every repository-owned
# source. `--load-plugins=` clears any configured plugins so this pass runs
# exactly the messages pyproject.toml enables.
PYLINT_PYTHON ?= $(PYTHON_BASELINE)
PYLINT_VERSION ?= 4.0.9
PYLINT_TARGETS ?= $(PYTHON_SOURCES)
PYLINT = $(UV_ENV) $(UV) tool run --managed-python --python $(PYLINT_PYTHON) \
	--with 'markdown-it-py==$(MARKDOWN_IT_VERSION)' \
	--from 'pylint==$(PYLINT_VERSION)' pylint --load-plugins=
# The df12 house lints need CPython 3.14: they parse syntax PyPy's 3.11
# runtime cannot, and the baseline-gated messages (R9112, C9112) key off the
# `py-version` in pyproject.toml. They run through `uv tool run` rather than
# `uv run` so the repository never needs a project virtual environment for a
# Rust contributor's sake.
DF12_PYTHON_LINTS_REF ?= 390ab091270cc3f70ac013deee8ed16f5180d802
# Worker count for the df12 Pylint pass. A DF12_PYTHON_LINTS_REF older than the
# pinned revision repeats each message per worker, so set this to 1 with one.
DF12_PYLINT_JOBS ?= 0
DF12_PYTHON_LINTS = git+https://github.com/leynos/df12-python-lints.git@$(DF12_PYTHON_LINTS_REF)
DF12_PYLINT_MESSAGES = R9101,C9102,R9103,R9104,C9105,C9106,C9107,R9108,R9109,R9110,R9111,R9112,C9112
DF12_PYLINT = $(PUBLIC_GIT_SOURCE_ENV) $(UV_ENV) $(UV) tool run \
	--python $(PYTHON_BASELINE) \
	--from 'pylint' --with '$(DF12_PYTHON_LINTS)' pylint \
	--disable=all --load-plugins=df12_python_lints \
	--enable=$(DF12_PYLINT_MESSAGES)
AMBRLEAKS = $(PUBLIC_GIT_SOURCE_ENV) $(UV_ENV) $(UV) tool run \
	--python $(PYTHON_BASELINE) \
	--from '$(DF12_PYTHON_LINTS)' ambrleaks
# The shared en-GB-oxendict spelling gate. It regenerates `typos.toml` from
# the live shared dictionary and the `typos.local.toml` overlay on every run,
# then runs Typos and the prohibited-phrase check.
TYPOS_CONFIG_BUILDER = $(PUBLIC_GIT_SOURCE_ENV) $(UV_ENV) $(UV) tool run \
	--python $(PYTHON_BASELINE) \
	--from "git+https://github.com/leynos/typos-config-builder.git@$(TYPOS_CONFIG_BUILDER_VERSION)" \
	typos-config-builder
PROVER_TOOLS_SOURCE ?= git+https://github.com/leynos/rust-prover-tools@592558f7183b554fc749696246984c5d7300d029
PROVER_TOOLS ?= $(PUBLIC_GIT_SOURCE_ENV) $(UV_ENV) $(UV) tool run \
	--python $(PYTHON_BASELINE) --from "$(PROVER_TOOLS_SOURCE)" prover-tools
RUSTDOC_FLAGS ?= --cfg docsrs -D warnings
unexport RUSTDOC_FLAGS
export RUSTDOCFLAGS := $(value RUSTDOC_FLAGS)
VERUS_FLAGS ?= --proof-file verus/canonical_value/main.rs
VERUS_INSTALL_FLAGS ?=
WHITAKER ?= whitaker
# Name the suite instead of taking `--all`, and refuse to run without it.
#
# The rolling release publishes a standalone library for every lint as well as
# the suite, and the suite already registers all of them. `--all` therefore
# loads several lints twice: on Linux rustc aborts with "duplicate
# specification of lint", and on Windows one of the duplicated standalone
# libraries fails its own metadata check. Selecting `whitaker_suite` loads the
# same lint set once.
#
# This is still a whole-suite load, which is what the repository deliberately
# relies on so a lint added upstream arrives without a change here. It is not
# the per-lint `pattern` selection the Whitaker guide's Netsuke deviation note
# rules out. `--fail-on-no-libraries` keeps the gate honest: without it a
# missing suite would leave Whitaker running a lint-free `cargo check` that
# reports success. The assignment is unconditional rather than `?=`, so an
# exported value cannot replace the selection with one that loads the
# standalone libraries as well.
WHITAKER_SUITE_SELECTION := --lib whitaker_suite --fail-on-no-libraries

# The build-tools install prefix leads: `-fuse-ld=mold` resolves by PATH order, so
# the pinned release must outrank any distribution `mold`. Every build target
# now links with it, so this is global rather than target-specific.
# Kani names its active Cargo-home executable directly and does not depend on
# this order.
# GO_BIN is appended after the three fixed directories so a tool present in
# more than one location keeps its current precedence; CI's explicit
# `ACTIONLINT=` override still wins over all of them.
export PATH := $(BUILD_TOOLS_PREFIX)/bin:$(CARGO_HOME)/bin:$(HOME)/.cargo/bin:$(HOME)/.local/bin:$(HOME)/.bun/bin:$(GO_BIN):$(PATH)

build: target/debug/$(APP) ## Build debug binary
release: target/release/$(APP) ## Build release binary

all: release ## Default target builds release binary

# A manual Release Dry Run has two independent refs: the dispatched workflow's
# own SHA drives packaging and the Windows native recipe smoke, while
# `candidate-ref` drives the downstream migration canaries. The same literal ref
# in both inputs is necessary but not sufficient: the ref can move between the
# two resolutions, and a report-only run can stay green while admission fails.
# Hold the ref still and verify the SHAs and admission evidence before treating
# the run as evidence. The workflow's `auto` default may select an RC other than
# the dispatch ref. The literal ref is exported near the top of this file,
# before the first `$(shell ...)` call, and read below as `$$RELEASE_REF`.
release-rehearsal: ## Dispatch Release Dry Run for one explicit pushed ref
	@case "$$RELEASE_REF" in \
	  '') \
	    printf '%s\n' \
	      'release-rehearsal: RELEASE_REF is required' \
	      'usage: make release-rehearsal RELEASE_REF=<branch-or-tag>' >&2; \
	    exit 2 \
	    ;; \
	  auto) \
	    printf '%s\n' \
	      'release-rehearsal: RELEASE_REF=auto is reserved; name one pushed ref' \
	      'usage: make release-rehearsal RELEASE_REF=<branch-or-tag>' >&2; \
	    exit 2 \
	    ;; \
	  *[[:space:]]*) \
	    printf '%s\n' \
	      'release-rehearsal: RELEASE_REF must not contain whitespace' \
	      'usage: make release-rehearsal RELEASE_REF=<branch-or-tag>' >&2; \
	    exit 2 \
	    ;; \
	esac; \
	exec gh workflow run release-dry-run.yml -R leynos/netsuke \
	  --ref "$$RELEASE_REF" -f candidate-ref="$$RELEASE_REF"

clean: ## Remove build artefacts
	$(CARGO) clean

fetch: ## Download the locked dependencies once, so nested cargo runs offline
	$(CARGO) fetch --locked

test: test-nextest doctest ## Run every Rust test with warnings treated as errors

test-nextest: check-build-tools | fetch ## Run all non-doctest Rust tests through cargo-nextest
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --workspace --all-targets --all-features $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

.PHONY: test-rfc-stdlib-coverage
test-rfc-stdlib-coverage: check-build-tools ## Check the RFC 0006 split and its parsers
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --test rfc_stdlib_coverage_tests --all-features $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

# A convenience selector over property-test suites, which `make test` already
# runs: the suites cost about 6 s of CPU against a 45 s budget, so a separate
# tier, a `PROPTEST_HEAVY` variable, and a dedicated CI job would all be
# branches no run ever takes.
#
# The selector lives in the recipe rather than in `.config/nextest.toml`, and
# that is forced rather than preferred. The configuration is held to the
# anchored-selector grammar by
# `tests/workflow_contracts/nextest_child_cargo_group_invariants.py`, whose
# `GROUP_FILTER` captures the name group after a *greedy* `MODULE_PATH`; a
# `src/`-rooted selector such as `test(/^ninja_gen::property_tests($|::)/)`
# therefore captures `property_tests`, and
# `test_filters_match_every_declared_test_they_name` fails it because
# `declared_test_names()` scans only `tests/` and declares no such name.
# Measured, not inferred: appending that override to the configuration and
# running the contract reports
# "filters name tests that no Rust source declares: ['property_tests']".
# The recipe is out of that contract's scope, so the selector is written here.
#
# The shape is a *segment* anchor, `(^|::)…($|::)`, not a leading anchor.
# A leading anchor selects nothing at all: the suites are reached through a
# module path (`ir::cmd_interpolate::property_tests::…`), so
# `test(/^property_tests($|::)/) | test(/^proptests($|::)/)` matches none of
# them. Both suffixes appear in the tree (`helper_proptests` and
# `hex::property_tests`), and they diverge at index four, so a single
# substring cannot cover both. To measure the selection, list the repository's
# tests with this filter and count them. `$(PROPTEST_FILTER)` is a Make
# variable, so a shell copy spells the filter out:
#
#   cargo nextest list --workspace --all-targets --all-features \
#     -E 'test(/(^|::)[a-z0-9_]*proptests($|::)/) | test(/(^|::)[a-z0-9_]*property_tests($|::)/)'
# which prints exactly the corpus the recipe runs. Dropping `--workspace`
# shrinks both the listed corpus and the selection, which is why the discharge
# reads the recipe's own flags.
#
# Another agent's tests compiling concurrently are unaffected: this runs the
# same binaries `make test` does and uses the same build cache.
# The `$$` is load-bearing, not decoration. `$|` is Make's automatic variable
# for a target's order-only prerequisites, and it is empty here, so an
# unescaped `($|::)` is silently rewritten to `(::)`: the anchor branch that
# matches a bare suite name disappears, and only tests *inside* a submodule are
# selected. Measured with `make -n proptest` before escaping.
PROPTEST_FILTER := test(/(^|::)[a-z0-9_]*proptests($$|::)/) | test(/(^|::)[a-z0-9_]*property_tests($$|::)/)

proptest: check-build-tools ## Run the property-test suites alone
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --workspace --all-targets --all-features --no-tests fail -E '$(PROPTEST_FILTER)' $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

test-documentation-contracts: check-build-tools ## Validate marked documentation examples and semantic contracts
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --test documentation_examples_loader_tests --test documentation_examples_tests --all-features --no-tests fail -E 'test(malformed_documented_examples_are_rejected) | test(every_documented_fence_has_a_known_unique_identifier) | test(help_targets_edges_example_matches_live_schema) | test(release_wix_extension)' $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

# The file-reading filters share one symlink and file-type boundary, so its
# tests are selected as one set: a policy enforced on only some entry points
# then fails on the filter that ignores it. The set also carries the Linux
# harness that injects an `openat2` fault under `strace` to force cap-std's
# manual resolver; it skips where the tracer cannot inject, unless
# NETSUKE_READ_POLICY_RESOLVER_STRICT is set, which is how CI requires it.
#
# `--no-tests fail` matters here: a selector that matched nothing would
# otherwise report success, and this target is the macOS lane's only test run.
READ_POLICY_FILTER := test(/^read_policy_filters::/)

test-read-policy: check-build-tools | fetch ## Run the file-reading policy tests alone
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --test std_filter_tests --all-features --no-tests fail -E '$(READ_POLICY_FILTER)' $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

doctest: check-build-tools | fetch ## Run doctests, which cargo-nextest cannot execute
	$(GATE_RUSTFLAGS) $(CARGO) test --workspace --doc --all-features $(BUILD_JOBS)

# Cargo's publish verification: extract the packaged crate and compile it with
# the shipped default features. It runs here rather than in a test because the
# cost is a cold compile of the packaged crate, which no per-test allowance can
# bound; `tests/packaging_smoke_tests.rs` keeps the file-list assertions, which
# compile nothing. Not part of `make test`: CI runs it on the Linux lane, and
# what Cargo packages does not vary by platform. See ADR-0059.
test-package-verify: check-build-tools ## Verify that the packaged crate builds for publication
	$(GATE_RUSTFLAGS) $(CARGO) publish --dry-run --allow-dirty -p netsuke-build $(BUILD_JOBS)

# The default-feature lane. Release binaries build the default feature set,
# which excludes `lint` (`netsuke check`) until v0.2.0, so these targets lint
# and test exactly that set; `lint-clippy` and `test` above cover
# `--all-features`. See ADR-056 and "Feature-gated code" in the developers'
# guide.
test-default-features: check-build-tools | fetch ## Run every Rust test with only the default features, as release binaries build
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --workspace --all-targets $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)
	$(GATE_RUSTFLAGS) $(CARGO) test --workspace --doc $(BUILD_JOBS)

lint-default-features: check-build-tools ## Run rustdoc and Clippy with only the default features and warnings denied
	$(GATE_RUSTFLAGS) $(CARGO) doc --workspace --no-deps
	$(GATE_RUSTFLAGS) $(CARGO) clippy --workspace --all-targets -- -D warnings

test-kani-mutations: check-build-tools | fetch ## Warm Kani's build tree and check the guard, then compile each mutation patch
	@mkdir -p "$$(dirname "$$KANI_PREWARM_RECORD")"
	@rm -f "$$KANI_PREWARM_RECORD"
	$(GATE_RUSTFLAGS) NETSUKE_KANI_PREWARM_RECORD="$$KANI_PREWARM_RECORD" $(CARGO) nextest run --profile kani --test kani_mutation_evidence_tests --all-features --run-ignored ignored-only -E 'test(/^prewarm::prewarm_kani_mutation_target($$|::)/) or test(/^negative::compile_kani_tree_rejects_trees_that_do_not_compile($$|::)/)' $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS); status=$$?; sh scripts/kani-prewarm-summary.sh "$$KANI_PREWARM_RECORD" "$$status" || true; exit $$status
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --profile kani --test kani_mutation_evidence_tests --all-features --run-ignored ignored-only -E 'test(/^compile_guard::every_patched_tree_compiles_under_denied_warnings($$|::)/)' $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

# The ordinary mutation lane's selection, observed from cargo-mutants itself.
#
# `cargo mutants --list` enumerates without compiling or running a mutant, so
# this answers "what would the lane mutate?" in seconds. It is a separate target
# rather than part of `make test` for two reasons: it needs the pinned binary,
# which the test lanes do not install, and it must not run inside the mutation
# lane's own test invocation, where the tool would re-invoke itself once per
# mutant.
#
# The version check is a measurement, not a recollection: the pin file is the
# single place the expected release is written down.
#
# The wider exclusion probe reuses this target directory. Cargo does not reuse
# `cargo build` metadata for check-mode units, so a cold dependency check would
# spend the probe's whole 900-second budget before reaching the package's own
# sources. Prewarming the same target set with the same flags first leaves the
# probe, which runs from a disposable copy, rebuilding only the package's own
# units. The probe checks the identical set: library, binaries, examples, and
# test targets, with `--all-features`.
test-mutation-selection: check-build-tools | fetch ## Verify the ordinary lane's mutation selection against the pinned cargo-mutants
	@version_file='$(subst ','"'"',$(CARGO_MUTANTS_VERSION_FILE))'; \
	expected="$$(cat "$$version_file")" || { status=$$?; printf 'mutation-selection: category=pin-unreadable could not read %s\n' "$$version_file" >&2; exit "$$status"; }; \
	command -v cargo-mutants >/dev/null 2>&1 || { printf 'mutation-selection: category=tool-missing cargo-mutants is not on PATH; install version %s\n' "$$expected" >&2; exit 1; }; \
	actual="$$(cargo mutants --version 2>/dev/null | grep -oE '[0-9]+\.[0-9]+\.[0-9]+' | head -n 1)"; \
	if [ "$$actual" != "$$expected" ]; then \
		printf 'mutation-selection: category=version-mismatch expected %s from %s, found %s\n' "$$expected" "$$version_file" "$${actual:-<unparsable>}" >&2; \
		exit 1; \
	fi; \
	printf 'mutation-selection: target=test-mutation-selection cargo-mutants=%s\n' "$$actual" >&2
	$(GATE_RUSTFLAGS) $(CARGO) check --locked --all-features --lib --bins --examples --tests $(BUILD_JOBS)
	$(GATE_RUSTFLAGS) $(CARGO) nextest run --profile mutation-selection --test mutation_selection_tool_tests --all-features --run-ignored all $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

# The first uv run mirrors the exact Cuprum/Cyclopts pins in
# scripts/kani_proof_scope.py's PEP 723 metadata. The second uses compatible
# bounded ranges for those tools.
test-workflow-contracts: ## Validate the CV-005 contracts and the GitHub Actions workflow contracts
	$(CV005_CONTRACTS) check --repository .
	$(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with 'pytest>=8' $(PYTEST_XDIST_WITH) --with 'pyyaml>=6' --with 'hypothesis>=6' \
		--with 'cmd-mox==0.2.0' --with 'cuprum==0.1.0' \
		--with 'cyclopts==4.25.3' pytest $(PYTEST_XDIST_ARGS) tests/workflow_contracts -q --doctest-modules
	PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with 'pytest>=8' $(PYTEST_XDIST_WITH) --with 'hypothesis>=6' --with 'cmd-mox==0.2.0' \
		--with 'cyclopts>=4.25.3,<5' --with 'cuprum>=0.1.0,<0.2.0' \
		pytest $(PYTEST_XDIST_ARGS) scripts/tests/test_authorize_release_writes.py \
			scripts/tests/test_ensure_draft_release.py \
			scripts/tests/test_install_orthohelp.py \
			scripts/tests/test_release_write_policy.py \
			scripts/tests/test_report_glibc_floor.py \
			scripts/tests/test_resolve_wix_extension_version.py \
			scripts/authorize_release_writes.py scripts/ensure_draft_release.py \
			scripts/release_write_policy.py \
			scripts/install_orthohelp.py \
			scripts/report_glibc_floor.py scripts/resolve_wix_extension_version.py \
			scripts/hoist_binstall_archives.py \
			scripts/hoist_binstall_discovery.py -q --doctest-modules

test-windows-msi-release-rank: ## Validate Windows MSI release-rank parsing
	@PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with hypothesis==6.151.9 \
		python -m pytest $(PYTEST_XDIST_ARGS) scripts/tests/test_windows_msi_release_rank.py

test-release-admission: ## Validate the release-admission runtime contract
	@PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with hypothesis==6.151.9 \
		--with 'cmd-mox==0.2.0' --with 'cuprum==0.1.0' --with 'cyclopts==4.25.3' \
		python -m pytest $(PYTEST_XDIST_ARGS) scripts/tests/test_release_admission_metrics.py \
		scripts/tests/test_release_admission_attribution_properties.py \
		scripts/tests/test_release_admission_run_head_properties.py \
		scripts/tests/test_release_admission_metric_failures.py \
		scripts/tests/test_release_admission_invalid_configuration.py \
		scripts/tests/test_release_admission_metric_boundedness.py \
		scripts/tests/test_release_admission_process_bounds.py \
		scripts/tests/test_release_admission_environment_contract.py \
		scripts/tests/test_release_admission_configuration_resolution.py \
		scripts/tests/test_release_admission_destination_resolution.py \
		scripts/tests/test_release_admission_artefact_initialization.py \
		scripts/tests/test_release_admission_artefact_truncation.py \
		scripts/tests/test_release_admission_default_forms.py \
		scripts/tests/test_release_admission_adapter_defaults.py \
		scripts/tests/test_release_admission_status_translation.py \
		scripts/tests/test_release_admission_runner_contract.py \
		scripts/tests/test_release_admission_metric_degradation.py \
		scripts/tests/test_release_admission_wall_clock.py \
		scripts/tests/test_release_admission_manifest_parsing.py \
		scripts/tests/test_release_admission_evidence_reading.py \
		scripts/tests/test_release_admission_freshness_recheck.py \
		scripts/tests/test_release_admission_freshness_properties.py \
		scripts/tests/test_release_admission_bounded_guards.py \
		scripts/tests/test_release_admission_producer_trust.py \
		scripts/tests/test_release_admission_cross_repository.py \
		scripts/tests/test_release_admission_sink_persistence.py \
		scripts/tests/test_release_admission_pull_request_head.py \
		scripts/tests/test_release_admission_harness_isolation.py -c /dev/null \
		--rootdir=. -p no:cacheprovider

test-downstream-canary: ## Validate the downstream migration-canary tooling
	@PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with hypothesis==6.151.9 --with 'cuprum==0.1.0' \
		python -m pytest $(PYTEST_XDIST_ARGS) \
		scripts/tests/test_resolve_release_candidate.py \
		scripts/tests/test_release_candidate_properties.py \
		scripts/tests/test_downstream_canary_properties.py \
		scripts/tests/test_run_downstream_canary.py \
		scripts/tests/test_downstream_canary_core.py \
		scripts/tests/test_downstream_canary_arguments.py \
		scripts/tests/test_write_release_admission_evidence.py \
		scripts/tests/test_canary_provenance_records.py \
		.github/scripts/resolve_release_candidate.py \
		.github/scripts/write_release_admission_evidence.py \
		.github/scripts/canary_provenance_records.py \
		scripts/run_downstream_canary.py scripts/downstream_canary_arguments.py \
		scripts/downstream_canary_provenance.py scripts/downstream_canary_process.py \
		scripts/downstream_canary_isolation.py scripts/downstream_canary_state.py \
		--doctest-modules -c /dev/null \
		--rootdir=. -p no:cacheprovider

test-coverage-artifact: ## Test hostile LCOV artefact validation
	@PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) python -m pytest $(PYTEST_XDIST_ARGS) scripts/tests/test_validate_coverage_artifact.py \
		scripts/tests/test_validate_coverage_archive.py -c /dev/null --rootdir=. \
		-p no:cacheprovider

test-linux-package-metadata: ## Test Linux package metadata reading and validation
	@PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with hypothesis==6.151.9 python -m pytest $(PYTEST_XDIST_ARGS) \
		scripts/tests/test_cargo_package_metadata.py \
		scripts/tests/test_validate_linux_package_metadata.py \
		scripts/tests/test_validate_linux_package_rpm_query.py \
		scripts/tests/test_validate_linux_package_rpm_staging_errors.py \
		scripts/tests/test_validate_linux_package_rpm_properties.py \
		scripts/tests/test_linux_package_inspector.py \
		scripts/tests/test_validate_linux_package_rpm_process.py \
		scripts/tests/test_validate_linux_package_real_rpm.py -c /dev/null --rootdir=. \
		-p no:cacheprovider

test-ci-scripts: ## Test the CI helper scripts under scripts/ci with pytest and cmd-mox
	@PYTHONPATH=scripts/ci:scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with cmd-mox==0.2.0 --with hypothesis==6.151.9 \
		--with 'markdown-it-py==$(MARKDOWN_IT_VERSION)' \
		$(CI_SCRIPT_DEPS) \
		python -m pytest $(PYTEST_XDIST_ARGS) -p cmd_mox.pytest_plugin \
		scripts/tests/test_ci_archive.py \
		scripts/tests/test_ci_containment.py \
		scripts/tests/test_ci_discard_instrumented_tree.py \
		scripts/tests/test_ci_install_actionlint.py \
		scripts/tests/test_ci_install_actionlint_cache.py \
		scripts/tests/test_ci_report_sccache_stats.py \
		scripts/tests/test_ci_scripts_metadata.py \
		scripts/tests/test_ci_stage_test_shell.py \
		scripts/tests/test_ci_support.py \
		scripts/tests/test_ortho_config_guides.py \
		scripts/tests/test_ortho_config_guide_rewrites.py \
		scripts/tests/test_ortho_config_guide_block_boundaries.py \
		scripts/tests/test_ortho_config_guide_scanner.py \
		scripts/tests/test_ortho_config_guide_renderer.py \
		scripts/tests/test_ortho_config_guide_markdown_properties.py \
		scripts/tests/test_ortho_config_guides_links.py \
		-c /dev/null --rootdir=. -p no:cacheprovider

test-prover-tools-integration: ## Exercise the pinned prover-tools Verus CLI with a fake verifier
	@PROVER_TOOLS="$(PROVER_TOOLS)" $(UV_ENV) $(UV) run --no-project \
		--python $(PYTHON_BASELINE) --with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with hypothesis==6.151.9 \
		python -m pytest $(PYTEST_XDIST_ARGS) scripts/tests/test_prover_tools_integration.py -q \
		-c /dev/null --rootdir=. -p no:cacheprovider

# Release-policy modules receive names, digests, mappings, or typed transport
# observations. CLI and adapter modules own file, JSON, TOML, and provider
# formats; the suites run beside the other script tests without a network job.
#
# The source modules are named here as well as their suites, and the run
# carries --doctest-modules, so the examples in their docstrings execute.
# Without the flag pytest collects test functions only and those examples are
# prose nothing runs: deleting it breaks no import and changes no test, which
# is how they would silently stop running. `test-workflow-contracts` pairs test
# modules with doctested sources the same way.
#
# The Cuprum and Cyclopts pins are exact because the finalizer's own PEP 723
# block pins those two releases: these suites must exercise the pair the
# adapter runs on, not whichever release a range resolves to next.
test-release-publication: ## Test release-candidate identity and staged inventory exactness
	@PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with hypothesis==6.151.9 \
		--with cmd-mox==0.2.0 --with 'cuprum==0.1.0' \
		--with 'cyclopts==4.25.3' \
		--with 'pyyaml>=6' python -m pytest $(PYTEST_XDIST_ARGS) \
		scripts/tests/test_crates_io_candidate_action.py \
		scripts/tests/test_crates_io_candidate_archive_properties.py \
		scripts/tests/test_crates_io_candidate_cli.py \
		scripts/tests/test_crates_io_candidate_guards.py \
		scripts/tests/test_crates_io_candidate_metadata.py \
		scripts/tests/test_crates_io_candidate_policy.py \
		scripts/tests/test_crates_io_transport_cli.py \
		scripts/tests/test_crates_io_transport_upload.py \
		scripts/tests/test_crates_io_transport_properties.py \
		scripts/tests/test_crates_io_transport_retry.py \
		scripts/tests/test_crates_io_publish_sequence.py \
		scripts/tests/test_release_candidate.py \
		scripts/tests/test_release_candidate_cli.py \
		scripts/tests/test_package_crate_cli.py \
		scripts/tests/test_package_crate_cli_errors.py \
		scripts/tests/test_publish_crates_io_cli.py \
		scripts/tests/test_verify_release_inventory_cli.py \
		scripts/tests/test_verify_release_inventory_command.py \
		scripts/tests/test_verify_release_inventory_command_failures.py \
		scripts/tests/test_release_draft_assets.py \
		scripts/tests/test_release_draft_assets_cli.py \
		scripts/tests/test_release_github_draft_listing.py \
		scripts/tests/test_release_download_plan.py \
		scripts/tests/test_finalize_github_release_cli.py \
		scripts/tests/test_finalize_github_release_cli_status.py \
		scripts/tests/test_finalize_github_release.py \
		scripts/tests/test_finalize_github_release_publish.py \
		scripts/tests/test_finalize_github_release_publish_failures.py \
		scripts/tests/test_finalize_github_release_publish_refusals.py \
		scripts/tests/test_finalize_github_release_publish_decisions.py \
		scripts/tests/test_finalize_github_release_publish_ports.py \
		scripts/tests/test_finalize_github_release_state.py \
		scripts/tests/test_release_inventory.py \
		scripts/tests/test_release_identity_record.py \
		scripts/tests/test_release_semver.py \
		scripts/tests/test_release_digest.py \
		scripts/tests/test_release_digest_files.py \
		scripts/tests/test_verify_crates_io_bytes.py \
		scripts/tests/test_release_crates_io_adapter.py \
		scripts/tests/test_release_github_assets_adapter.py \
		scripts/tests/test_release_reconcile_crates.py \
		scripts/tests/test_release_reconcile_crates_properties.py \
		scripts/tests/test_release_reconcile_github.py \
		scripts/tests/test_release_declaration.py \
		scripts/tests/test_release_declaration_cli.py \
		scripts/tests/test_release_declaration_decode.py \
		scripts/tests/test_release_declaration_invalid_config.py \
		scripts/tests/test_release_digest_record.py \
		scripts/tests/test_release_digest_record_agreement.py \
		scripts/tests/test_release_digest_record_files.py \
		scripts/tests/test_release_staged_digests.py \
		scripts/tests/test_release_producer_provenance.py \
		scripts/tests/test_release_producer_provenance_decode.py \
		scripts/tests/test_record_producer_provenance_cli.py \
		scripts/tests/test_release_payload_names.py \
		scripts/tests/test_release_payload_selection.py \
		scripts/tests/test_release_payload_selection_properties.py \
		scripts/tests/test_release_payload_selection_origins.py \
		scripts/tests/test_release_payload_handoff.py \
		scripts/tests/test_release_payload_tree.py \
		scripts/tests/test_release_payload_regular_files.py \
		scripts/tests/test_release_payload_regular_files_properties.py \
		scripts/tests/test_release_package_origins.py \
		scripts/tests/test_select_release_payload_cli.py \
		scripts/tests/test_release_upload_plan.py \
		scripts/tests/test_release_upload_remote.py \
		scripts/tests/test_release_upload_observation.py \
		scripts/tests/test_upload_declared_assets_cli.py \
		scripts/tests/test_upload_declared_assets_diagnostics.py \
		scripts/tests/test_upload_declared_assets_properties.py \
		scripts/tests/test_upload_declared_assets_status.py \
		scripts/tests/test_release_upload_boundaries.py \
		scripts/tests/test_release_upload_timing.py \
		scripts/tests/test_release_upload_trace.py \
		scripts/tests/test_release_consumer_smoke.py \
		scripts/tests/test_release_consumer_archive_policy.py \
		scripts/tests/test_release_binstall_archive.py \
		scripts/tests/test_release_binstall_archive_tail.py \
		scripts/tests/test_release_binstall_sidecar.py \
		scripts/tests/test_release_binstall_extract.py \
		scripts/tests/test_release_binstall_probe.py \
		scripts/tests/test_consumer_smoke_cli.py \
		scripts/tests/test_consumer_smoke_evidence.py \
		scripts/crates_io_candidate_cli.py \
		scripts/crates_io_candidate_archive.py \
		scripts/crates_io_candidate_errors.py \
		scripts/crates_io_candidate_policy.py \
		scripts/crates_io_transport_cli.py \
		scripts/crates_io_registry_http.py \
		scripts/crates_io_transport_http.py \
		scripts/crates_io_upload_metadata.py \
		scripts/release_candidate.py scripts/release_candidate_cli.py \
		scripts/release_identity_record.py \
		scripts/package_crate_cli.py scripts/publish_crates_io_cli.py \
		scripts/release_crates_io_adapter.py \
		scripts/release_github_assets_adapter.py \
		scripts/verify_release_inventory_cli.py \
		scripts/release_draft_assets.py scripts/release_draft_assets_cli.py \
		scripts/release_github_draft_listing.py \
		scripts/release_download_plan.py \
		scripts/finalize_github_release_cli.py \
		scripts/finalize_github_release.py \
		scripts/finalize_github_release_decisions.py \
		scripts/finalize_github_release_inventory.py \
		scripts/finalize_github_release_io.py \
		scripts/finalize_github_release_messages.py \
		scripts/finalize_github_release_operations.py \
		scripts/finalize_github_release_plan.py \
		scripts/finalize_github_release_ports.py \
		scripts/finalize_github_release_records.py \
		scripts/finalize_github_release_reconcile.py \
		scripts/finalize_github_release_remote.py \
		scripts/finalize_github_release_stage_records.py \
		scripts/finalize_github_release_state.py \
		scripts/release_inventory.py \
		scripts/release_semver.py scripts/release_digest.py \
		scripts/release_digest_files.py \
		scripts/verify_crates_io_bytes.py \
		scripts/release_registry_response.py \
		scripts/release_reconcile_crates.py \
		scripts/release_reconcile_github.py \
		scripts/release_asset_names.py scripts/release_package_formats.py \
		scripts/release_declaration.py scripts/release_declaration_cli.py \
		scripts/release_digest_record.py \
		scripts/release_digest_record_agreement.py \
		scripts/release_digest_record_files.py \
		scripts/release_staged_digests.py \
		scripts/release_producer_claims.py \
		scripts/release_producer_assets.py \
		scripts/release_producer_provenance.py \
		scripts/release_producer_provenance_checks.py \
		scripts/release_producer_provenance_decode.py \
		scripts/release_producer_provenance_errors.py \
		scripts/record_producer_provenance_cli.py \
		scripts/record_producer_provenance_errors.py \
		scripts/record_producer_provenance_record.py \
		scripts/release_payload_errors.py scripts/release_payload_identity.py \
		scripts/release_payload_names.py \
		scripts/release_package_origins.py \
		scripts/release_payload_selection.py scripts/release_payload_handoff.py \
		scripts/release_payload_tree.py \
		scripts/release_payload_regular_files.py \
		scripts/select_release_payload_cli.py \
		scripts/release_upload_boundaries.py \
		scripts/release_upload_digests.py scripts/release_upload_plan.py \
		scripts/release_upload_messages.py \
		scripts/release_upload_failures.py scripts/release_upload_remote.py \
		scripts/release_upload_timing.py \
		scripts/release_upload_timing_files.py \
		scripts/release_upload_trace.py \
		scripts/release_upload_observation.py \
		scripts/release_upload_run.py \
		scripts/upload_declared_assets_cli.py \
		scripts/upload_declared_assets_refusals.py \
		scripts/ensure_draft_release.py \
		scripts/release_consumer_smoke.py \
		scripts/release_consumer_archive_policy.py \
		scripts/release_binstall_archive.py \
		scripts/release_binstall_members.py \
		scripts/release_binstall_sidecar.py \
		scripts/release_consumer_payload.py \
		scripts/release_binstall_extract.py \
		scripts/release_binstall_probe.py \
		scripts/release_binstall_child.py \
		scripts/consumer_smoke_evidence.py \
		scripts/consumer_smoke_ledger.py \
		scripts/consumer_smoke_options.py \
		scripts/consumer_smoke_cli.py \
		scripts/consumer_smoke_verify.py \
		-c /dev/null --rootdir=. \
		-p no:cacheprovider --doctest-modules

# Split rather than a single `target/%/$(APP)` pattern: the two profiles no
# longer share a command line. The debug build takes the standard; the release
# build is one of the two exclusions.
#
# Both select the whole workspace rather than `--bin $(APP)`. The workspace has
# no `default-members`, so a package-scoped build compiles only `netsuke-build`
# and never `build_slice_fixture`; the fixture is what compiles the production
# build-script module slice, so a package-scoped build would leave that slice
# compiled by nothing but the test commands. See ADR-0051.
target/debug/$(APP): | check-build-tools ## Build the debug binary
	$(DEBUG_RUSTFLAGS) $(CARGO) build --workspace $(BUILD_JOBS)

target/release/$(APP): ## Build the release binary on the LLVM backend
	$(RELEASE_RUSTFLAGS) $(CARGO) build --workspace $(BUILD_JOBS) --release

lint: lint-clippy lint-whitaker lint-python github-actions-lint ## Run the Rust, Python, and GitHub Actions lint suites with warnings denied

lint-python: lint-workflow-scripts interrogate ## Run Ruff, Pylint, Interrogate, the df12 house lints, and ambrleaks over the Python sources
	$(RUFF) check $(PYTHON_SOURCES)
	# Both Pylint passes run on every core. The df12 plugin is pinned to a
	# revision that registers its checkers once, so `--jobs` no longer repeats
	# a message per worker (df12-python-lints#24).
	$(PYLINT) -j 0 $(PYLINT_TARGETS)
	$(DF12_PYLINT) -j $(DF12_PYLINT_JOBS) $(PYLINT_TARGETS)
	$(AMBRLEAKS) $(PYTHON_SOURCES)

# Interrogate rounds its percentage to one decimal, so `--fail-under 100` alone
# passes a lone gap in a large repository; fail on any MISSED row as well.
interrogate: ## Require a docstring on every Python definition the repository owns
	@report="$$($(INTERROGATE) $(INTERROGATE_FLAGS) $(INTERROGATE_SOURCES))"; \
	  status=$$?; \
	  printf '%s\n' "$$report"; \
	  test "$$status" -eq 0 || exit "$$status"; \
	  if printf '%s\n' "$$report" | grep -q '| *MISSED *|'; then \
	    printf '%s\n' 'interrogate: undocumented definitions remain; see the MISSED rows above' >&2; \
	    exit 1; \
	  fi

lint-workflow-scripts: ## Load every trusted workflow module under the Python baseline
	# The trusted coverage workflow runs these through GitHub Actions' `python`
	# shell, and tests/workflow_contracts/python_shell_interpreter_test.py
	# holds that shell to the baseline. Ruff and ty read the modules; loading
	# them catches a definition-time failure -- a name used at module scope, an
	# invalid decorator -- which no pull request can fix once it is on main,
	# because the workflow runs the default branch's copy.
	#
	# Loading does NOT catch an annotation naming a TYPE_CHECKING-only import,
	# which this comment claimed until the baseline moved to 3.14: PEP 649
	# defers annotation evaluation, so such a module loads cleanly and fails
	# only when something resolves the annotation. The claim held under 3.12
	# and no longer does. Catch it by calling typing.get_type_hints, not by
	# loading; see
	# docs/adrs/adr-0038-runtime-annotation-introspection-in-workflow-contracts.md.
	@for module in .github/scripts/*.py; do \
		$(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) python -c \
			'import runpy, sys; runpy.run_path(sys.argv[1], run_name="lint_workflow_scripts")' \
			"$$module" || { echo "$$module does not load under Python $(PYTHON_BASELINE)" >&2; exit 1; }; \
	done

lint-clippy: check-build-tools ## Run rustdoc and Clippy with warnings denied
	$(GATE_RUSTFLAGS) $(CARGO) doc --workspace --no-deps
	$(GATE_RUSTFLAGS) $(CARGO) clippy $(CLIPPY_FLAGS)

# Whitaker builds on its installer-managed toolchain, which must not inherit the
# repository's development flags, so its commands take neither GATE_RUSTFLAGS
# nor the caller's flags: each clears the encoded flags and assigns the warning
# policy as its own `RUSTFLAGS`. An unset value would leave Cargo reading the
# configuration's `rustflags`.
#
# The gate runs four passes, matching the coverage Clippy's workspace-wide
# `cognitive_complexity` once gave: the application and the two fixture
# packages, then `test_support`, each with all features and again with the
# default features, because some code is selected by a feature being absent.
lint-whitaker: check-build-tools ## Run the Whitaker Dylint suite with warnings denied
	env -u CARGO_ENCODED_RUSTFLAGS DYLINT_TOML="$$(cat dylint.toml)" RUSTFLAGS="-D warnings" $(WHITAKER) $(WHITAKER_SUITE_SELECTION) --no-deps --package netsuke-build --package netsuke-build-slice-fixture --package netsuke-public-api-fixture -- --all-targets --all-features
	env -u CARGO_ENCODED_RUSTFLAGS DYLINT_TOML="$$(cat dylint.toml)" RUSTFLAGS="-D warnings" $(WHITAKER) $(WHITAKER_SUITE_SELECTION) --no-deps --package netsuke-build --package netsuke-build-slice-fixture --package netsuke-public-api-fixture -- --all-targets
	# Run from the crate directory as well so Whitaker loads the narrow
	# `test_support::fs` exemption from test_support/dylint.toml.
	cd test_support && env -u CARGO_ENCODED_RUSTFLAGS DYLINT_TOML="$$(cat dylint.toml)" RUSTFLAGS="-D warnings" $(WHITAKER) $(WHITAKER_SUITE_SELECTION) --no-deps --package test_support -- --all-targets --all-features
	cd test_support && env -u CARGO_ENCODED_RUSTFLAGS DYLINT_TOML="$$(cat dylint.toml)" RUSTFLAGS="-D warnings" $(WHITAKER) $(WHITAKER_SUITE_SELECTION) --no-deps --package test_support -- --all-targets

# actionlint is resolved in the recipe shell below, never while Make parses the
# file: only the recipe shell receives the curated PATH, so a parse-time probe
# can report a Go-installed actionlint as missing. Checking in the shell also
# keeps the diagnostic beside the invocation it explains.
github-actions-lint: ## Validate GitHub Actions workflows
	$(YAMLLINT) --config-file .yamllint.yml .github/workflows
	@command -v "$$ACTIONLINT" >/dev/null 2>&1 || { \
		printf '%s\n' \
			"actionlint could not be run: ACTIONLINT is '$$ACTIONLINT'." \
			"Install it with go (go install github.com/rhysd/actionlint/cmd/actionlint@latest)," \
			"which writes $$GO_BIN/actionlint, or set ACTIONLINT=/path/to/actionlint." >&2; \
		exit 1; \
	}
	$(ACTIONLINT)

doc-coverage: doc-coverage-test ## Verify aggregate Rustdoc doc-comment coverage meets the threshold
	# Runs under the uv-pinned baseline interpreter, not the system python3:
	# the scripts target Python 3.14 syntax and semantics. An explicit
	# DOC_COVERAGE_TOOLCHAIN still wins; otherwise the repository's one strict
	# reader supplies the channel and fails the target before Python runs.
	@toolchain="$$DOC_COVERAGE_TOOLCHAIN"; \
	if [ -z "$$toolchain" ]; then \
		toolchain="$$(bash scripts/read-toolchain-channel.sh "$$RUST_TOOLCHAIN_FILE")" || exit $$?; \
	fi; \
	$(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		scripts/doc-coverage.py --toolchain "$$toolchain" --threshold "$$DOC_COVERAGE_THRESHOLD"

doc-coverage-test: ## Run documentation-coverage pytest modules
	@PYTHONPATH=scripts $(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		--with pytest==9.0.2 $(PYTEST_XDIST_WITH) --with pytest-cov==7.0.0 --with 'hypothesis>=6' \
		python -m pytest $(PYTEST_XDIST_ARGS) scripts/tests/test_doc_coverage_model.py \
		scripts/tests/test_doc_coverage_cargo.py \
		scripts/tests/test_doc_coverage_cargo_payload.py \
		scripts/tests/test_doc_coverage_runner.py \
		scripts/tests/test_doc_coverage.py -c /dev/null --rootdir=. \
		-p no:cacheprovider --cov=doc_coverage_model --cov=doc_coverage_cargo \
		--cov=doc_coverage_runner --cov=doc_coverage_module

validate-coverage-artifact: ## Validate downloaded coverage artefact as hostile data
	$(UV_ENV) $(UV) run --no-project --python $(PYTHON_BASELINE) \
		scripts/validate_coverage_archive.py \
		--archive-dir "$(COVERAGE_ARTIFACT_DIR)" \
		--output-dir validated-coverage

fmt: ## Format Rust, Python, and Markdown sources
	$(CARGO) fmt --all
	$(RUFF) format $(PYTHON_SOURCES)
	$(RUFF) check --select I --fix $(PYTHON_SOURCES)
	$(MDTABLEFIX) --in-place $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)
	@unset FORCE_COLOR; $(MDLINT) --fix "**/*.md"
	# The Markdown behavioural harness runs this target against a synthetic
	# workspace that has no vendored guides; verify the real tree only.
	@if [ -f docs/ortho-config/provenance.json ]; then \
	  $(ORTHO_CONFIG_GUIDES) --check-pristine; \
	fi

check-fmt: ## Verify formatting
	# The Markdown behavioural harness runs this target against a synthetic
	# workspace that has no vendored guides; verify the real tree only.
	@if [ -f docs/ortho-config/provenance.json ]; then \
	  $(ORTHO_CONFIG_GUIDES) --check; \
	fi
	$(CARGO) fmt --all -- --check
	$(RUFF) format --check $(PYTHON_SOURCES)
	$(MDTABLEFIX) --check $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)

ortho-config-guides: ## Regenerate the reader-facing OrthoConfig guide copies
	$(ORTHO_CONFIG_GUIDES) --write

check-ortho-config-guides: ## Verify the generated OrthoConfig guides and pristine digests
	$(ORTHO_CONFIG_GUIDES) --check

check-ortho-config-guides-pristine: ## Verify the pristine OrthoConfig imports are unchanged
	$(ORTHO_CONFIG_GUIDES) --check-pristine

typecheck: check-build-tools typecheck-python ## Typecheck all targets and features
	$(GATE_RUSTFLAGS) $(CARGO) check --workspace --all-targets --all-features $(BUILD_JOBS)

typecheck-python: ## Typecheck the Python sources with ty
	# `uv tool run` materialises one venv holding ty plus the test-suite
	# dependencies, so ty can resolve third-party imports. `uv run --with`
	# would layer the extras through `.pth` chaining, which ty cannot follow.
	# Standalone scripts declare these runtime dependencies in PEP 723 blocks,
	# which ty does not read, so include them in its environment explicitly.
	# The bounded ranges name the band each pin sits in, so this one
	# resolution typechecks every script and helper together: the CI helper
	# scripts pin cyclopts and cuprum exactly, and `scripts/kani_proof_scope.py`
	# declares its own pins, which the Kani workflow-contract test holds this
	# target to. Both `scripts` and `.github/scripts` are named as search
	# roots because the contract tests import from them through a `sys.path`
	# insert, which ty does not follow; without the roots those imports read
	# as unresolved.
	$(UV_ENV) $(UV) tool run --python $(PYTHON_BASELINE) \
		--from ty==$(TY_VERSION) --with pytest==9.0.2 --with pytest-cov==7.0.0 \
		--with 'pyyaml>=6' --with 'hypothesis>=6' --with 'cmd-mox==0.2.0' \
		--with 'cyclopts>=4.25.3,<5' --with 'cuprum>=0.1.0,<0.2.0' \
		--with 'markdown-it-py==$(MARKDOWN_IT_VERSION)' \
		ty check --python-version $(PYTHON_BASELINE) \
		--extra-search-path scripts/ci --extra-search-path scripts \
		--extra-search-path .github/scripts \
		$(PYTHON_SOURCES)

markdownlint: spelling ## Lint Markdown and enforce en-GB-oxendict spelling
	@unset FORCE_COLOR; $(MDLINT) "**/*.md"

spelling: ## Enforce en-GB-oxendict spelling
	$(TYPOS_CONFIG_BUILDER) gate --repository .

nixie: ## Validate Mermaid diagrams
	nixie --no-sandbox

install-kani: ## Install the pinned Kani verifier
	@printf 'prover-tools: source=%s\n' '$(PROVER_TOOLS_SOURCE)' >&2
	@printf 'prover-tools: target=install-kani kani-version=%s\n' "$$(cat '$(KANI_VERSION_FILE)')" >&2
	@printf 'prover-tools: command=%s\n' '$(PROVER_TOOLS) kani install <redacted-flags>' >&2
	@PATH="$$CARGO_HOME/bin:$$PATH" $(PROVER_TOOLS) kani install $(KANI_INSTALL_FLAGS) || { status=$$?; printf 'prover-tools: target=install-kani failed exit=%s\n' "$$status" >&2; exit "$$status"; }

# A query path must stay local: read the pin, ask the installed verifier for
# its version, and compare. Resolving the shared CLI through `uv tool run` here
# would fetch a Git package and write the uv cache on a cold host, so that work
# stays in `install-kani` alone.
#
# Every failure names a stable `category=` so a caller can branch on the cause
# without parsing prose. The verifier's own output is never echoed: it comes
# from an external binary, so it could carry a secret, forge a log line or
# flood a terminal, and no bounding or escaping makes arbitrary text safe to
# print. The category and the exit status are the actionable facts; re-running
# the verifier by hand supplies the rest.
#
# The pinned payload is checked before the launcher runs. `cargo-kani` treats a
# home without `<home>/kani-<version>` as an incomplete installation and starts
# a first-time setup: it downloads a release bundle and unpacks it. That would
# make this query an installer, which is exactly what a read-only check must
# never be, so an absent payload is refused instead and the operator is pointed
# at the target that does install it.
#
# The guard and the launcher must read the same home. `cargo-kani` resolves an
# empty `KANI_HOME` to the current directory, whereas a `${KANI_HOME:-...}`
# default would resolve it to `$HOME/.kani`: the guard would pass on one
# directory while the launcher installed into another. A `KANI_HOME` that is set
# but empty is therefore refused rather than guessed at.
#
# An unset `KANI_HOME` with no `HOME` to fall back on is refused for the same
# reason one step later. The fallback below would build `/.kani`, a path no
# launcher derives, so the guard would report on a directory the verifier never
# reads: an absent payload there says nothing about the installation in use.
kani-check: ## Check the installed Kani verifier version
	@version_file='$(subst ','"'"',$(KANI_VERSION_FILE))'; \
	expected="$$(cat "$$version_file")" || { status=$$?; printf 'prover-tools: target=kani-check category=pin-unreadable could not read %s\n' "$$version_file" >&2; exit "$$status"; }; \
	printf 'prover-tools: target=kani-check kani-command=%s kani-version=%s\n' '$(KANI_SHELL_ARG)' "$$expected" >&2; \
	if [ -n "$${KANI_HOME+set}" ] && [ -z "$${KANI_HOME}" ]; then \
		printf 'prover-tools: target=kani-check category=kani-home-empty KANI_HOME is set but empty; cargo-kani reads that as the current directory, so name the home that holds the payload or unset it\n' >&2; \
		exit 1; \
	fi; \
	if [ -z "$${KANI_HOME+set}" ] && [ -z "$${HOME:-}" ]; then \
		printf 'prover-tools: target=kani-check category=home-unresolvable KANI_HOME is unset and HOME is empty, so the Kani home cannot be resolved; set KANI_HOME to the home that holds the payload, or set HOME\n' >&2; \
		exit 1; \
	fi; \
	kani_home="$${KANI_HOME:-$${HOME:-}/.kani}"; \
	if [ ! -d "$$kani_home/kani-$$expected" ]; then \
		printf 'prover-tools: target=kani-check category=payload-missing Kani %s payload is absent from %s; run make install-kani\n' "$$expected" "$$kani_home" >&2; \
		exit 1; \
	fi; \
	output="$$($(KANI) --version 2>&1)"; status=$$?; \
	if [ "$$status" -ne 0 ]; then \
		printf 'prover-tools: target=kani-check category=verifier-failed failed exit=%s\n' "$$status" >&2; \
		exit "$$status"; \
	fi; \
	actual="$$(printf '%s\n' "$$output" | grep -oE '[0-9]+\.[0-9]+\.[0-9]+' | head -n 1)"; \
	if [ -z "$$actual" ]; then \
		printf 'prover-tools: target=kani-check category=version-unparsable could not parse a Kani version from the verifier output\n' >&2; \
		exit 1; \
	fi; \
	if [ "$$actual" != "$$expected" ]; then \
		printf 'prover-tools: target=kani-check category=version-mismatch expected Kani %s from %s, found %s\n' "$$expected" "$$version_file" "$$actual" >&2; \
		exit 1; \
	fi; \
	printf 'Kani %s matches %s.\n' "$$actual" "$$version_file"

kani-full: ## Run the full Kani verification suite
	$(KANI_RUSTFLAGS) $(KANI) $(KANI_FLAGS)

kani-ir: kani-full ## Run the IR Kani verification suite

# The scope wrapper's own end-to-end suite. It drives `systemd-run --user
# --scope` at test-sized limits rather than the documented eight minutes, so it
# needs no Kani install. The strict variable is what makes this lane meaningful:
# without it a host lacking a per-user systemd manager would skip every scenario
# and still report green, which would be coverage in name only. See
# tests/kani_scope_wrapper_e2e_tests.rs for the prerequisites.
#
# It takes `KANI_RUSTFLAGS`, not `GATE_RUSTFLAGS`, and declares no
# `check-build-tools` prerequisite. Both are deliberate: the suite is an
# ordinary test binary that needs neither the build standard's linker nor the
# parallel frontend, and the target must stay reachable on a host that has only
# `rustup`. The lane that runs it, `kani-smoke`, does provision the pinned
# nightly -- its `Setup Rust` step passes the resolved channel -- and installs
# the build standard because every Linux job that runs the nextest suite must.
# That is `nextest_lane_mold_test.py`'s rule about the lane, not a prerequisite
# of this target.
KANI_SCOPE_WRAPPER_STRICT ?= 1
test-kani-scope-wrapper: ## Verify the Kani scope wrapper end to end
	NETSUKE_KANI_SCOPE_WRAPPER_STRICT=$(KANI_SCOPE_WRAPPER_STRICT) \
		$(KANI_RUSTFLAGS) $(CARGO) nextest run --test kani_scope_wrapper_e2e_tests $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

# The `kani-check` isolation boundary's own lane. The Rust suite runs the case
# as part of `make test`, but a host that forbids unprivileged user namespaces
# reports it as a skip, and a lane that skipped it would read as green. The
# strict variable turns that skip into a failure, exactly as the scope wrapper
# target above does. It takes `KANI_RUSTFLAGS` for the same reason: the suite is
# an ordinary test binary that needs neither the build standard's linker nor its
# parallel-frontend flag, and the target stays reachable with only `rustup`.
KANI_CHECK_ISOLATION_STRICT ?= 1
test-kani-check-isolation: ## Verify the kani-check boundary inside a read-only sandbox
	NETSUKE_KANI_CHECK_SANDBOX_STRICT=$(KANI_CHECK_ISOLATION_STRICT) \
		$(KANI_RUSTFLAGS) $(CARGO) nextest run --test prover_tools_kani_check_tests $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

# The real-verifier end-to-end lane. `proofs.yml` runs `make verus` in CI, but
# these Cargo test cases are an optional maintainer lane, so they skip on a host
# without the pinned install. This target is for a maintainer who has run
# `make install-verus` and wants the skip to be a failure instead.
VERUS_E2E_STRICT ?= 1
test-verus-e2e: ## Verify make verus against the pinned real verifier
	NETSUKE_VERUS_E2E_STRICT=$(VERUS_E2E_STRICT) \
		$(KANI_RUSTFLAGS) $(CARGO) nextest run --test prover_tools_verus_e2e_tests $(NEXTEST_BUILD_JOBS) $(NEXTEST_TEST_JOBS)

install-verus: ## Install the pinned Verus verifier
	@printf 'prover-tools: source=%s\n' '$(PROVER_TOOLS_SOURCE)' >&2
	@printf 'prover-tools: target=install-verus\n' >&2
	@printf 'prover-tools: command=%s\n' '$(PROVER_TOOLS) verus install <redacted-flags>' >&2
	@$(PROVER_TOOLS) verus install $(VERUS_INSTALL_FLAGS) || { status=$$?; printf 'prover-tools: target=install-verus failed exit=%s\n' "$$status" >&2; exit "$$status"; }

verus: ## Run the Verus proof entry point
	@printf 'prover-tools: source=%s\n' '$(PROVER_TOOLS_SOURCE)' >&2
	@printf 'prover-tools: target=verus\n' >&2
	@printf 'prover-tools: command=%s\n' '$(PROVER_TOOLS) verus run <redacted-flags>' >&2
	@$(PROVER_TOOLS) verus run $(VERUS_FLAGS) || { status=$$?; printf 'prover-tools: target=verus failed exit=%s\n' "$$status" >&2; exit "$$status"; }

formal-pr: ## Run pull-request formal-verification checks
	$(MAKE) kani-check

install-build-tools: ## Install the pinned mold linker and the pinned toolchain
	@scripts/install-build-tools.sh

check-build-tools: ## Check the mold linker and toolchain prerequisites
	@scripts/check-build-tools.sh

bench-build: check-build-tools ## Time clean and incremental debug builds for all three paths
	@CARGO="$(CARGO)" STANDARD_THREADS_FLAG="$(STANDARD_THREADS_FLAG)" \
		STANDARD_MOLD_FLAG="$(STANDARD_MOLD_FLAG)" scripts/bench-build.sh

bench-config-load: ## Benchmark cached configuration loading without layer copies
	$(CARGO) bench --bench config_load_cached_merge

bench-glob-expansion: ## Benchmark manifest glob expansion with an injected base
	$(CARGO) bench --bench glob_expansion

help: ## Show available targets
	@grep -E '^[a-zA-Z_-]+:.*?##' $(MAKEFILE_LIST) | \
	awk 'BEGIN {FS=":"; printf "Available targets:\n"} {printf "  %-20s %s\n", $$1, $$2}'
