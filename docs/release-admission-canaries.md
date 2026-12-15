# Release-admission migration canaries

The v0.1.0 release candidate is admitted against three maintained downstream
repositories, not synthetic copies in this repository. Each canary checks out a
pinned commit of a real downstream branch, builds the exact Netsuke candidate,
and runs that repository's own `Netsukefile` gates with it. The three
repositories have materially different Makefile shapes, so together they test
task-graph replacement on real build orchestration rather than on Netsuke's own
manifests and quality gates.

Admission is fail-closed: every canary that did not pass against the release
commit, for whatever reason, is declared a failure and blocks publication. Its
triage is separate. A failure that exposes a defect in behaviour v0.1.0 already
claims to support blocks the release until that defect is fixed; an
infrastructure failure is diagnosed and rerun, not reported as a product
defect. A missing ergonomic feature is a narrowly scoped follow-up, such as
[#572][issue-572], or v0.2.0 RFC work; it is never a reason to weaken the
canary or add manifest syntax to the hardening release.

## How the canaries run

The release workflow runs the canaries itself, in the `downstream-canaries` job
on `ubuntu-latest` and the `downstream-canaries-windows` job on
`windows-latest`. Both jobs call the shared
[`downstream-canary` composite action][action], which does the same thing for
every canary:

1. Check out the downstream repository at its pinned commit into
   `downstream/`. The job checks out only `.github/actions/` and `scripts/`
   from Netsuke, sparsely and with no root file, because Cargo and rustup read
   `.cargo/config.toml` and `rust-toolchain.toml` from every ancestor
   directory; a full Netsuke checkout above `downstream/` would build it with
   Netsuke's development `mold` flags and pinned nightly. That checkout is
   `leynos/netsuke` at the workflow's own commit (`job.workflow_sha`), never a
   reusable-workflow caller's, so the provenance the evidence producer trusts
   always comes from this action.
2. Build the candidate with the
   [release-candidate installer][installer], which fetches the exact commit
   from the repository the resolver read, builds it in the shipped release
   shape, and refuses a binary that reports a version other than the
   candidate's. The build selects the platform linker and releases its source
   and build workspace once it copies the binary. Selection is explicit because
   the candidate's `.cargo/config.toml` names `.cargo/mold-linker` as Cargo's
   Linux linker, and that `linker` key survives the `RUSTFLAGS` the installer
   assigns. Without the `NETSUKE_PLATFORM_LINKER=1` opt-out, the wrapper appends
   `-fuse-ld=mold` after the `-fuse-ld=lld` argument rustc forwards, and the
   hosted `ubuntu-latest` image (Ubuntu 26.04) ships no mold. The failed link
   then reports the generic `collect2: fatal error: cannot find 'ld'`, which
   reads as missing binutils even though the platform `ld` is present. The
   opt-out leaves rustc's lld selection and its bundled `gcc-ld` lookup
   untouched, so the candidate build needs no additional linker installation on
   this hosted runner. The Linux job also removes unused Android, .NET, and GHC
   SDKs from its hosted image so the downstream workspace has room for its own
   build.
3. Install only the tools that canary names, from a closed set.
4. Run `netsuke --verbose generate --output build.ninja` in the checkout, then
   `ninja -f build.ninja <target>` for each selected target.
5. Always write the bounded provenance record described below.

The candidate is resolved once per run by `release-candidate`, using
`.github/scripts/resolve_release_candidate.py`:

- A tag release and a pull request's dry run build the commit the run is for.
- A manual dispatch builds the candidate its `candidate-ref` input selects,
  which defaults to `auto`.
- A reusable-workflow rehearsal may set `release.yml`'s `candidate-ref` input
  to another ref, or to `auto`. The latter selects the newest version tag if it
  is an RC and selects `main` otherwise. It compares RC sequences numerically
  and prefers `rc.N` over `rcN` at the same rank. A stable version supersedes
  the RC for that version. Admission reports another candidate's canaries as
  failures in observation mode. Publishing runs use the run's own commit.

### Rehearsing one ref

A maintainer starts a rehearsal through the `release-rehearsal` Make target:

```sh
make release-rehearsal RELEASE_REF=main
make release-rehearsal RELEASE_REF=release/v0.1.0
```

The target requires an authenticated GitHub CLI and one explicit,
already-pushed branch or tag in `leynos/netsuke`, and passes it unchanged to
both workflow inputs. It is equivalent to:

```sh
gh workflow run release-dry-run.yml -R leynos/netsuke \
  --ref "$RELEASE_REF" -f candidate-ref="$RELEASE_REF"
```

A missing or blank value, the reserved `auto`, or a value containing whitespace
fails before `gh` runs: `auto` can select an RC other than the dispatched ref,
which is the split this target exists to prevent. The target only dispatches.
It does not push, tag or publish, and it leaves `make release` as the local
binary build.

The workflow file must exist on the default branch for GitHub to offer the
trigger; `main` is the recommended dispatch base, and `--ref` may name another
branch or tag. The Actions UI's **Run workflow** control is equivalent only when
`candidate-ref` is set to the same ref the workflow runs on. For a direct
dispatch or the Actions UI, `candidate-ref` defaults to `auto`; any other value
is an explicit tag or branch to benchmark, and `auto` is not a rehearsal of the
dispatch ref. A dispatch is always a dry run and never publishes, and it runs
its own Windows native smoke because `ci.yml` does not run for a dispatch.

The smoke, the staging release build and packaging use the dispatched ref's
`github.sha`, while the canaries build `candidate-ref`. One ref in both inputs
keeps those commits equal while the ref does not move, but the workflow still
resolves them at different moments: `--ref` when the workflow starts, and
`candidate-ref` when the canary jobs resolve it. Hold the ref still until the
run finishes; a push in between makes the resolutions disagree. See
[Verifying a rehearsal](#verifying-a-rehearsal) for the checklist.

The canaries run on every tag release. On a pull request they run only when the
pull request is marked ready for review or reopened, since each canary compiles
a whole downstream workspace, and they never gate a pull request: the jobs are
`continue-on-error` there, so a downstream failure is visible without blocking
the merge. A publishing run admits a release only when every canary passed on
the release commit, as the next section describes.

## Pinned v0.1.0 candidate set

This table records the pinned downstream revisions and their selected targets.
`tests/workflow_release_canaries.rs` holds the release workflow's matrix pins
equal to this table.

| Downstream repository      | Pinned revision                            | Selected targets                                                                                               | Recorded lane selector                                                     | Platforms      |
| -------------------------- | ------------------------------------------ | -------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- | -------------- |
| `leynos/repovec-appliance` | `e8f9d709a53f504344230ef52298aeb20b5b7721` | `all`                                                                                                          | `RUST_TEST_THREADS=1`                                                      | Linux          |
| `leynos/mxd`               | `737048017901868a885ae23dcd4c0473242eb765` | `check-fmt`, `lint`, `test`                                                                                    | `MXD_BACKEND=postgres`, `MXD_BACKEND=sqlite`, `MXD_BACKEND=wireframe-only` | Linux          |
| `leynos/ortho-config`      | `2e5c291a53720057d539fb4773efdbf25232f59f` | Linux: `check-fmt`, `lint`, `test`, `markdownlint`, `generated-config`; Windows: `powershell-wrapper-validate` | —                                                                          | Linux, Windows |

Every pin is a commit on the downstream `issue-598-v010-netsuke-canary` branch,
and is also retained by a `netsuke-canary/<commit>` tag in that repository. A
branch can be rewritten or deleted; the tag keeps the pinned commit fetchable
for as long as the release needs it. Do not move or delete a retaining tag
while a release, or a rehearsal of one, still names its commit.

A pin fixes the downstream source, not every tool that checks it. Whitaker's
lint suite is a rolling release, and the shared `install-whitaker` action
refuses to pin it, so a pinned commit can start failing `lint` with no change
on either side. That happened to OrthoConfig and Repovec Appliance in November
2026, when `bumpy_road_function` widened; the cure was a downstream commit on
the canary branch and a new pin, as the current pins record.

## Distinctive contracts

- **Repovec Appliance** runs `all`, a serial aggregate action over
  `check-fmt`, `lint`, `test`, and `package` with `dependency_order: serial`.
  Formatting and tests select the complete workspace, and the compiling gates
  deny warnings through their recipes. The `lint` gate runs
  `cargo doc --no-deps --workspace` with default features, then Clippy and
  Whitaker over the complete workspace with `--all-targets --all-features`. The
  `package` gate creates the `repovec-core` package with
  `cargo package -p repovec-core --allow-dirty --no-verify`. Whitaker runs
  unconditionally. The pinned checkout runs Cargo's test harness with
  `RUST_TEST_THREADS=1`. Its startup tests share a tracing callsite. If a test
  without a subscriber first registers that callsite while a sibling test
  captures logs, the capture can miss the systemd unit event. Running the test
  cases serially prevents that overlap. The selector is recorded in provenance
  and applies only to Repovec. It changes neither the set of tests nor the
  compiler's parallelism. Reassess it when the pin changes.
- **MXD** runs one matrix row per feature lane. `MXD_BACKEND` selects the lane,
  and the `Netsukefile` declares `lint` and `test` once per lane with a
  manifest-time `when`, so the other lanes are removed before Netsuke builds
  its graph. Each row also forbids the other lanes' feature arguments in the
  generated `build.ninja`: a match fails the canary before any target runs.
  Only the PostgreSQL row starts a PostgreSQL service.
- **OrthoConfig** runs a mixed Rust, Python, Markdown, and generated
  configuration slice on Linux, and its PowerShell wrapper validation on a
  normal GitHub-hosted Windows runner, driven through PowerShell.

## Provenance

Each canary writes one `downstream-canary-provenance.json` record and one line
in the job summary. The record names the downstream repository, the pinned and
observed downstream revisions, the Netsuke commit and version, the platform,
the lane selectors, the status of generation, lane isolation, and every
selected target, using only `passed`, `failed`, or `not_run`, and the UTC time
the run completed (`completed_at`, schema
`netsuke.downstream-canary.provenance/v2`). A run whose checkout is not at the
pinned revision cannot pass. Command output stays in the job log, and a service
connection string reaches the tools without being recorded.

Each record is uploaded as `downstream-canary-provenance-<canary>-<attempt>` on
every run, dry runs included, because the release-admission evidence producer
reads it. The attempt is the workflow run attempt, so a rerun of failed jobs
uploads the rerun canary's record beside the first attempt's rather than under
the same name, and the producer reads each canary's highest attempt. A canary
that failed and then passed on a rerun is judged by the passing run, and a
later failure is never hidden by an earlier pass. A failed or digest-mismatched
provenance download fails the producer job, which blocks admission, while a run
in which no canary uploaded a record downloads nothing and declares every
canary failed. Unlike the release-admission metrics and traces, that upload is
not gated on workflow artefact uploads. The record is a provenance artefact,
not a metric or trace series; see
[ADR-0020](adrs/adr-0020-bounded-release-admission-observability.md).

## How the canaries reach admission

The `release-admission-evidence` job runs after both canary jobs, whatever they
concluded. It reads each canary's provenance record and declares one result per
canary in the schema-1 manifest that the admission gate verifies. A canary
succeeds only when its job succeeded, and its record names that canary, reports
the release commit as its Netsuke revision, has the outcome `passed`, and
carries a UTC completion time. Anything else is declared as a failure rather
than omitted, including a missing or unreadable record, a record without a
completion time, a failed target, and a skipped or cancelled job. A success
carries the record's own completion time, not the manifest's, so a record that
an earlier attempt of the run uploaded, and that a rerun of failed jobs reuses,
is judged by the verifier's 24-hour freshness window from when the canary ran.

The job publishes the SHA-256 of the manifest bytes it wrote as its
`evidence_sha256` output. The admission job passes that digest to the gate, and
the gate admits the uploaded document only when its bytes hash to it. The
digest is the attribution: only this repository's workflow can name the
producer's output, so a document that a caller uploads under the same artefact
name cannot be admitted. The gate checks attribution after identity and
results, so such a document is refused as `untrusted_evidence` only if it
passes those checks. The workflow enables producer trust following #598's
enforcing sandbox demonstrations. Publication requires all results to pass for
the candidate and the manifest bytes to match the producer's digest.

The producer also reads two direct job outputs from the same workflow run.

- `release-history-scan` checks out the candidate with its full history and
  runs checksum-pinned Gitleaks with the built-in rules over its reachable
  commits. Gitleaks reads the Git metadata from a private runner directory,
  using the job's configuration and redacting findings in its log. The job
  emits proof after a clean scan summary with no Git read errors.
- `package-crate` produces `release_candidate` after packaging the exact
  candidate, validating the resulting crate offline, and uploading the package
  and its identity record.

Both jobs report the observed checkout SHA and actual completion time. A failed
job or mismatched record yields a failure. A successful job without a record
leaves the evidence missing. The verifier applies its 24-hour default freshness
window to each original observation, including when GitHub reuses a successful
job's output on a rerun of failed jobs.

## Verifying a rehearsal

A successful dispatch is not admission evidence, and neither is a green
report-only workflow. On a dispatch, admission is non-enforcing: the
`release-admission-canaries` job reports a failed admission in its summary
while the step still succeeds. A green run whose admission summary says
`Outcome: failure` admits nothing.

Hold the candidate ref still until the run finishes, then check all of the
following against the same commit:

1. **Dispatched commit.** Read it with
   `gh run view <run-id> -R leynos/netsuke --json headSha,conclusion`. The
   `headSha` must name the commit intended for the rehearsal. This is the
   workflow's `github.sha`, which packaging and the Windows native smoke build,
   and which the staging release validates.
2. **Resolved canary commit.** The `release-candidate` job's
   `Resolve the release candidate` step prints
   `release candidate <commit> <version> (<source>)`. Each
   `downstream-canaries (<canary>)` job summary names the Netsuke revision the
   canary built, and its provenance artefact carries the full
   `netsuke_revision`. Every one must equal the dispatched commit.
3. **Admission evidence.** Download it with
   `gh run download <run-id> -R leynos/netsuke -n release-admission-evidence
   -D <directory>`.
   The `evidence.json` `commit` must be the dispatched commit, its
   `workflow_run_id` must identify this run, and every `results` entry must
   report `outcome: success`, including `release_candidate` and `history_scan`.
4. **Admission summary.** The `Release-admission gate` section of the
   `release-admission-canaries` job summary must say `Outcome: success`. A
   green step with `Outcome: failure` is the report-only case.
5. **Packaging, staging and Windows smoke.** The `build-linux`, `build-windows`,
   `build-macos`, `package-crate`, `release` and `windows-native-recipe-smoke`
   jobs must all succeed in the same run. The packaging jobs build the
   dispatched `github.sha`, and `release` stages and validates their artefacts.
   A failure there is not redeemed by a green canary lane. Treat a skipped or
   missing required job or artefact as incomplete, not as a pass.

The evidence producer declares a canary that built a different commit as a
failure, so a moved ref normally yields failures rather than a false pass. That
does not make the run useful: a report-only workflow stays green while the
evidence is unusable, and a green job with a failed gate summary is easy to
misread. Treat the checklist as the rehearsal's evidence check, not as
publication authority: a rehearsal is report-only and does not admit a release
or authorize publication. The publishing workflow separately requires an
enforced, candidate-matched admission.

## Deliberate migration boundaries

- Repovec Appliance keeps `command: ":"` on its serial `all` action, because
  v0.1.0 requires a recipe even for a dependency-only action. [#572][issue-572]
  removes that requirement, and the v0.1.1 gate in [#597][issue-597] extends
  this canary to remove the synthetic no-op; that extension is not a
  prerequisite for v0.1.0.
- MXD keeps Whitaker in its own pinned CI job and uses warning-denied Clippy per
  lane, so the canary tests Netsuke's orchestration rather than a Dylint suite.
- OrthoConfig keeps its tool-heavy implementation in focused helpers:
  `scripts/generate_typos_config.py`, its Python tests, and
  `scripts/validate_powershell_wrapper.ps1`. Its `generated-config` target
  renders from the shared spelling dictionary at the commit that produced the
  committed `typos.toml`, so a later dictionary change cannot fail the canary.
  The broader Windows legacy-recipe shell contract is tracked in
  [#599][issue-599].
- Every canary keeps an explicit empty `targets: []`, which the v0.1.0 schema
  requires for an action-only manifest.
- Every Makefile remains for out-of-slice targets and contributor workflows.
  The selected targets execute from each `Netsukefile`, and no action delegates
  back to `make`.

Each downstream branch's `docs/netsuke-release-canary.md` records its own
retained boundaries in more detail.

## Updating a pin

1. Commit the change to the downstream `issue-598-v010-netsuke-canary` branch
   and push it.
2. Push a retaining tag for the new commit:
   `git tag netsuke-canary/<commit> <commit>` and
   `git push origin refs/tags/netsuke-canary/<commit>`. Keep the old pin's tag
   until no release or rehearsal names it.
3. Update the commit in every matrix row for that repository in
   `.github/workflows/release.yml`, in the table above, and in the matching
   `Netsukefile` link in `README.md` and its six translated editions.
4. Open the pin change as a pull request and mark it ready for review: its
   dry run then runs every canary against it without publishing.

## Release decision

Publication of v0.1.0 needs every canary to pass against the release commit.
The v0.1.0 gate in [#594][issue-594] requires a green canary run. Ergonomic
gaps remain follow-up work, and cannot weaken this admission rule or provide an
exception to it.

[action]: ../.github/actions/downstream-canary/action.yml
[installer]: ../.github/actions/install-release-candidate/action.yml
[issue-572]: https://github.com/leynos/netsuke/issues/572
[issue-594]: https://github.com/leynos/netsuke/issues/594
[issue-597]: https://github.com/leynos/netsuke/issues/597
[issue-599]: https://github.com/leynos/netsuke/issues/599
