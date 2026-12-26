# Audit of MiniJinja network and command helpers

This note captures a quick security and resilience review of the helper
functions exposed to MiniJinja templates from the `network` and `command`
stdlib modules. Each finding summarizes the observed behaviour, the risk it
introduces, and concrete remediation tasks that would harden the helpers.

## Network helper findings

- [x] **Cache directories lack target validation and isolation.** *(Status:
  remediated in PR #219 on 19 October 2025.)* The `fetch` helper lets templates
  pick any `cache_dir`, accepts absolute paths, and opens them using the
  ambient filesystem capability (`open_cache_dir` / `write_cache`). A malicious
  manifest can therefore point the cache at arbitrary system locations such as
  `/etc/netsuke-cache` and plant attacker controlled data. *Remediation tasks:*
  - Require caches to reside under a dedicated workspace-relative directory
    (reject absolute or parent-relative paths) and create them via a sandboxed
    `Dir` root.
  - Consider exposing cache configurability only via trusted configuration,
    not per-template input.
  - **Remediation:** caches are now rooted beneath `.netsuke/fetch` within the
    workspace via `StdlibConfig`, which opens directories through a sandboxed
    `Dir` handle. Template code can no longer pass `cache_dir`, so per-template
    overrides now raise an error instead of redirecting caches outside the
    workspace.
- [x] **Outbound requests lack scheme and host validation.** *(Status:
  remediated on 20 October 2025.)* Because `fetch` accepts any URL, manifests
  can reach link-local metadata services (for example,
  `http://169.254.169.254/`) or other internal resources, yielding SSRF.
  *Remediation tasks:*
  - Provide an allowlist / blocklist mechanism (e.g. only `https://` hosts or
    specific domains) and allow administrators to disable outbound requests
    entirely for untrusted manifests.
  - **Remediation:** outbound requests now default to `https://` and are
    vetted against `--fetch-allow-scheme`, `--fetch-allow-host`, and
    `--fetch-block-host` CLI options. `--fetch-default-deny` switches the
    policy to "block by default" with an explicit allowlist. Policy violations
    surface as `InvalidOperation` errors without opening a network connection.
- [x] **Project configuration could downgrade operator default-deny policy.**
  *(Status: remediated for issue #644.)* Generic configuration precedence
  previously allowed a project `.netsuke.toml` to override a user-supplied
  `fetch_default_deny = true` with `false`. The fetch-policy merge now captures
  fields from the primary project file before generic merging: project
  `fetch_default_deny = true` may tighten the operator policy, while project
  `false` cannot widen it when `trust_project_fetch_policy` is disabled. When
  an operator enables that opt-in, reconciliation applies a present project
  `fetch_default_deny` value directly, including `false`; the opt-in therefore
  governs this scalar as well as project grants.
- [x] **Project configuration could widen explicit fetch
  allowlists.** *(Status: remediated for issue #644.)* Append semantics
  previously let project `fetch_allow_scheme` and `fetch_allow_host` entries
  survive a more-trusted environment or CLI policy. The primary project layer
  now has its grants quarantined before generic merging. Grants are ignored
  unless an operator enables `trust_project_fetch_policy` from system or user
  configuration, the environment, or the CLI. With that explicit opt-in,
  project grants append deliberately; a project cannot set the opt-in for
  itself. Project `fetch_block_host` remains cumulative and continues to
  override allows.
- [x] **Manifest rendering could ingest arbitrary environment secrets.**
  *(Status: remediated for issue #666.)* The Jinja `env()` helper previously
  read any process environment variable requested by a manifest. Operators can
  now configure exact `env_allow_var` and `env_block_var` entries through the
  normal configuration layers, `NETSUKE_` environment variables, or CLI flags.
  Allow entries from the primary project file and every file reached through
  `extends` in an automatically discovered project chain are quarantined, so a
  checkout cannot grant itself access. Project block entries remain cumulative
  restrictions. Operator chains retain grants, and explicitly selected ancestor
  occurrences retain operator authority. Empty lists preserve default-allow
  compatibility; a non-empty allowlist enables default-deny, and an exact
  blocklist entry always overrides an allowlist entry. Denied reads fail before
  the process reader runs and expose only a fixed localized diagnostic. This
  reduces secret ingress into rendered fields but does not make permitted
  rendered values safe to log; existing output and logging discipline remains
  required.
- [x] **Redirects bypass outbound request policy.** *(Status: remediated in
  issue #647.)* An allowed HTTP endpoint could redirect `fetch` to a target
  that the initial policy would block, including link-local metadata services.
  **Remediation:** ureq automatic redirects are disabled. Netsuke resolves and
  evaluates every `Location` target before opening its connection, bounds
  chains to five hops, detects loops, strips cross-origin URL credentials, and
  redacts redirect diagnostics. Cached responses retain the original requested
  URL as their key; every cache miss validates its complete redirect chain
  before a response body is stored.
- [x] **Response bodies are read without a size limit.** `fetch_remote` reads
  the entire HTTP response into memory before returning or caching it. An
  attacker controlling the endpoint can stream unbounded data and exhaust
  memory or disk. *Remediation tasks:*
  - Impose a configurable maximum response size, aborting once the budget is
    exceeded and describing the limit in the error message so template authors
    understand the constraint.
  - Stream large downloads directly to cache files without buffering the whole
    body in memory.
  - **Remediation:** fetch now enforces a configurable byte budget (default
    8 MiB) and aborts requests once the limit is exceeded, quoting the
    configured threshold in the error. Cached downloads stream directly to disk
    and removal of partial files is attempted when errors occur (best-effort: a
    removal failure is logged and the original error is returned); cache reads
    reuse the same size limit, so stale oversized entries fail fast.

## Command helper findings

- [ ] **Arbitrary command execution is always enabled.** The `shell` and `grep`
  filters launch external programmes via the system shell, with a five-second
  timeout. There is no option to disable them or to restrict the commands that
  can run. If templates originate from untrusted sources this yields instant
  remote command execution. *Remediation tasks:*
  - Allow integrators to opt out of registering these filters when the
    template is not fully trusted.
  - Provide an allowlist-based command runner (e.g. declarative mapping of
    helper names to binaries) so manifests can reference vetted utilities
    without shell access.
- [x] **Helpers buffer stdout/stderr without limits.** *(Status: done.)* Both
  filters capture the entire command output into memory before returning it. A
  command that writes an unbounded stream will lead to memory exhaustion or at
  least prolonged blocking. *Remediation tasks:*
  - Enforce maximum output sizes with clear errors when exceeded.
  - Stream results to temporary files when callers opt in to large outputs.
  - **Remediation:** `StdlibConfig` now exposes
    `with_command_max_output_bytes` and `with_command_max_stream_bytes` so
    integrators can tailor command limits. The `shell` and `grep` filters
    honour those limits, reporting the configured byte budget when commands
    exceed it. Templates can request streaming by passing
    `{'mode': 'tempfile'}` as an options argument, which spools stdout to a
    temporary file guarded by the streaming limit. Pipe readers enforce their
    budgets incrementally so long-running commands fail fast once the
    configured allowance is exceeded.

## File helper findings

- [x] **File-reading filters read unbounded, untrusted entries.** *(Status:
  remediated in the bounded file-read policy.)* The `contents`, `linecount`,
  `hash`, and `digest` filters opened caller-supplied paths and read them to
  EOF without a byte budget or a file-type check. A contributor who replaced a
  trusted manifest's input path with a huge regular file, a symlink to
  `/dev/zero`, or a FIFO could exhaust Netsuke's memory, consume unbounded CPU
  and I/O, or block a build worker indefinitely. *Remediation tasks:*
  - Enforce a configurable byte budget while streaming, not only from metadata
    observed before the read.
  - Open the final entry without following symlinks and verify the opened
    object is a regular file.
  - Count lines incrementally instead of loading the entire file.
  - **Remediation:** the reading filters now share one policy. The final path
    component is opened without following symlinks (`O_NOFOLLOW` on Unix,
    where the open is also non-blocking so a FIFO or device cannot wedge a
    build worker; `FILE_FLAG_OPEN_REPARSE_POINT` on Windows, so the open
    returns the reparse point itself instead of traversing it), and the
    opened handle must be a regular file. On Windows the handle is also
    refused when it carries `FILE_ATTRIBUTE_REPARSE_POINT`, which rejects
    junctions, volume mount points, and every other reparse tag rather than
    only those `std` reports as symlinks. Because the judgement and the read
    share one handle, there is no check-then-open window between them.
    `contents`, `linecount`, `hash`, and
    `digest` stream against a running byte total anchored to
    `StdlibConfig::with_file_max_read_bytes` (default 8 MiB). `linecount`
    counts terminators incrementally instead of materializing the file.
    Per-call `max_bytes` may narrow the ceiling and a named
    `follow_symlinks=true` opt-in waives that final-component refusal; budget
    rejections name the path and the applicable limit, and file-type
    rejections name only the path; neither discloses file contents.

- [x] **File-reading filters escaped the workspace capability.** *(Status:
  remediated; issue #968.)* The four filters opened the caller-selected parent
  directory with ambient authority, so an absolute path or a `..` path could
  read any file the process could reach, whatever workspace `StdlibConfig`
  described. A link in an intermediate component had the same effect even when
  the final component was checked. *Remediation:* every request now resolves
  through the workspace capability. A relative request is read beneath the
  workspace root, an absolute request is accepted only when lexically beneath
  that root, and a `..` escape or a capability escape is refused before any
  read with one localized diagnostic naming the path and the boundary. See
  [Configure file reading limits](users-guide.md#configure-file-reading-limits)
  and
  [File-reading filter boundary](developers-guide.md#file-reading-filter-boundary).

## Next steps

The remaining command-helper hardening tasks can be implemented incrementally.
Making those capabilities opt-in would further protect hosts that evaluate
manifests from semi-trusted sources. The network-policy boundary and fetch
resource limits above are already enforced; subsequent work can focus on
command allowlists and other execution controls.
