# Architectural decision record (ADR) 0091: Query a private RPM copy through a fixed operand

## Status

Accepted. The Linux package metadata validator stages one immutable, read-only
copy of the built `.rpm` in a private directory and queries that copy through
the fixed operand `./package.rpm`, with `--nomanifest` and `--` on every
invocation. The copy's lead magic is checked before RPM runs, so textual
manifests are rejected rather than interpreted. The validator's diagnostics
continue to name the caller's original package basename.

## Date

2026-12-04.

## Context and problem statement

Issue #989 reports a medium-severity command-injection finding (CWE-78) in
`scripts/validate_linux_package_metadata.py`. The validator selected the sole
`.rpm` in the `--dist` directory and passed its pathname to
`rpm -qp --queryformat %{TAG}`. RPM treats a non-package file as a manifest and
macro-expands macro syntax in both manifest lines and pathname operands, so a
built artefact could execute shell code with the validating user's privileges.
The finding ID is `e0f45c93-6623-40c2-b9d6-56858b786d5c`, fingerprint
`7a2a6c7760e009dae0b05824dc52187930c22f1a219de89ff68b933c2dff1271`, reported
against revision `e52d3ef49429392eebeb484aa4d6622ca79782dd`.

Two vectors were reproduced against RPM 4.19.1.1 during implementation:

- A non-RPM file whose first line is `%(touch${IFS}/tmp/canary)` executed the
  command when passed to `rpm -qp`.
- A pathname operand containing `%(...)` executed its command before RPM
  opened anything, even when the file did not exist.

The obvious flags are not sufficient on their own. `--nomanifest` stops RPM
from interpreting non-package input as a manifest, and the `--` terminator
stops the operand being read as an option, but neither stops RPM's macro
expansion of the pathname operand: both vectors still fired under
`--nomanifest -- ./%(...)` on the development host. A filename suffix check
also proves nothing about the file's contents. The validator needs an operand
that carries no caller-controlled syntax, and it needs to establish that the
input is a binary RPM before asking RPM to parse it.

## Decision drivers

- No caller-controlled path, basename, or macro syntax may reach the RPM
  argument vector.
- The check must remain a query of the built artefact, not a parser written by
  this repository, and must preserve the five existing tag comparisons.
- Non-RPM content must fail with one classified diagnostic rather than being
  handed to RPM on the assumption that RPM will refuse it safely.
- Diagnostics must keep naming the original package basename so the workflow's
  failure message still identifies the artefact.
- The remedy must work with the distribution `rpm` the release dry run
  installs, without new Python dependencies.

## Options considered

### Option A: Add `--nomanifest` and the `--` terminator to the existing argv

This is the smallest change and closes the manifest vector. It does not close
the pathname vector, because RPM expands macros in operands after option
parsing. It also leaves a non-RPM file in the dist directory reaching RPM as a
query input, relying on RPM's own refusal to be safe.

### Option B: Stage an immutable private copy and query a fixed operand

The validator opens the source once with `O_RDONLY | O_NOFOLLOW | O_NONBLOCK`
and `O_CLOEXEC`, rechecks with `fstat` that the descriptor is a regular file,
and copies it into a `tempfile.TemporaryDirectory` (mode `0700`). The copy is
created with `O_CREAT | O_EXCL | O_NOFOLLOW`, mode `0600`, then made read-only
(`0400`). The copy must start with the four-byte RPM lead magic
(`ed ab ee db`); content without that prefix is classified as non-RPM and RPM
is never launched. The prefix check does not validate the remaining headers.
All five queries use
`rpm -qp --nomanifest --queryformat %{TAG} -- ./package.rpm` with the private
directory as the child working directory. Tool paths resolved through
`shutil.which` are converted to absolute paths so a relative `PATH` entry still
works after the child changes directory. The directory lives for all five
queries and is removed afterwards; cleanup is suppressed from replacing an
earlier validation error.

### Option C: Read the package header with a library that never evaluates macros

A dedicated RPM header reader would avoid launching RPM at all. The repository
has no such dependency, `librpm` Python bindings are not in the standard
library, and the release image does not install them. Adding a native
dependency for five tag reads is disproportionate, so this remains a future
option rather than the decision.

| Topic                  | Option A | Option B                  | Option C            |
| ---------------------- | -------- | ------------------------- | ------------------- |
| Manifest vector        | Closed   | Closed                    | Closed              |
| Pathname vector        | Open     | Closed                    | Closed              |
| New dependency         | None     | None                      | Native RPM bindings |
| Original basename kept | Yes      | Yes, from the source path | Yes                 |
| Real RPM still queried | Yes      | Yes                       | No                  |

_Table 1: Comparison of the three remediation options._

## Decision outcome / proposed direction

Option B is accepted. `scripts/linux_package_rpm_copy.py` owns staging, the
lead-magic check and the hardened query argv;
`scripts/linux_package_inspector.py` owns the shared subprocess and UTF-8
handling; `scripts/linux_package_validation_errors.py` owns the classified
issues. The entry-point script keeps the Debian checks, the five RPM
comparisons, the CLI and the workflow contract unchanged. The regression tests
in `scripts/tests/test_validate_linux_package_rpm_query.py`,
`scripts/tests/test_validate_linux_package_rpm_process.py` and
`scripts/tests/test_validate_linux_package_real_rpm.py` hold the argv, staging,
cleanup and real-tool behaviour.

## Known risks and limitations

- Real-tool behaviour is exercised by the optional pytest checks against the
  `rpm` on `PATH` (RPM 4.19.1.1 on the development host at the time of writing)
  and by the release dry run, whose Ubuntu 24.04 runner installs RPM 4.18.2.
  Other RPM or popt builds may reject `--nomanifest` or `--`; such a build
  fails every query with a classified command failure rather than silently
  weakening the check.
- The copy is taken from one descriptor, but a concurrent writer can still
  modify the source during copying: `shutil.copyfileobj` reads incrementally,
  so the staged bytes can combine source states. Once the copy is complete,
  later source changes do not alter it; the queried bytes are that snapshot,
  not a guarantee about the source at any other time.
- RPM remains a trusted tool in a trusted environment: it reads its own
  configuration, macro files and `HOME`-dependent settings, and those are
  outside this validator's control.
- The copy has no size limit, and queries have no per-query timeout. The dist
  directory is produced by the build job, and the workflow step's own runtime
  bounds apply.
- Any copy that passes the lead-magic prefix check is parsed by RPM's own
  header reader, which this repository does not sandbox. The prefix check
  separates content that begins with the RPM lead from textual manifests; it
  does not validate the complete package or authenticate provenance.
- Real-RPM pytest coverage is optional because `rpm` and `rpmbuild` are not
  installed on every development host. The release dry run is the mandatory
  real-tool path.

## Architectural rationale

The validator is an adapter at the release boundary: its job is to compare
already-built artefacts with Cargo metadata, not to implement RPM semantics.
Staging turns an untrusted path into a value the domain policy can reason about
(a snapshot with a fixed identity), while the lead-magic check turns a content
question into a classified refusal before the external tool is invoked. The
flags and the `--` terminator narrow how RPM interprets its input, and the
fixed operand removes the input channel the flags cannot close. Keeping the
original basename in diagnostics preserves the operator-facing contract, and
keeping the tool paths absolute preserves the check when the child working
directory changes.
