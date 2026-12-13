# Template standard library for YAML and Jinja

Netsuke extends MiniJinja with helpers for paths, collections, host files,
time, commands, executable discovery, environment variables, and globbing.
These helpers run while Netsuke expands a `Netsukefile`, before Ninja runs the
generated build graph.

## Read YAML in a `Netsukefile`

A `Netsukefile` is a YAML mapping. Write `key: value` for a field, indent
nested content with spaces rather than tabs, and introduce each list item with
`-`. Netsuke rejects duplicate keys, unknown fields, and missing required
fields. The top-level `netsuke_version` and `targets` fields are required.

Quote version numbers and strings containing Jinja. In particular, quote a
value beginning with `{{` because an unquoted `{` has meaning in YAML. Use `|`
for a multi-line string that preserves line breaks, or `>-` to fold lines into
one string and remove the final newline. This example shows mappings, a list,
quoted template text, and a folded command:

<!-- tested-example: stdlib-yaml-syntax-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  greeting: Hello
  recipients:
    - Netsuke
    - Ninja

targets:
  - name: greeting.txt
    command: >-
      printf '%s\n'
      "{{ greeting }}, {{ recipients | first }}!"
      > {{ outs }}

defaults:
  - greeting.txt
```

See the [yaml.info YAML tutorial](https://www.yaml.info/learn/index.html) for a
deeper introduction to mappings, sequences, scalars, quoting, and block style.

## Read Jinja inside YAML

Netsuke uses MiniJinja to render string fields. Put an expression inside
`{{ ... }}`, read values declared under `vars` by name, pass a value through a
filter with `|`, call a function with parentheses, and apply a test with `is`.
Undefined values are errors. Apart from `{{ ins }}` and `{{ outs }}`, rendered
values are not automatically quoted for the host shell.

The manifest control keys are deliberately different: `foreach` and `when` take
direct Jinja expressions without `{{ ... }}`. Netsuke evaluates them before
typed AST deserialization, IR generation, and Ninja execution. They select
manifest entries rather than branch at build time; put build-time branching in
recipe commands or scripts unless a separate feature explicitly models runtime
conditions. Structural Jinja statements such as `{% for ... %}` cannot reshape
the YAML document; use those control keys or Netsuke's declared macros instead.

<!-- tested-example: stdlib-jinja-syntax-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  artifact: report.tmp
  labels:
    - alpha
    - alpha
    - beta

targets:
  - name: "{{ artifact | with_suffix('.txt') }}"
    when: labels | length > 0
    command: "printf '%s\\n' '{{ labels | uniq | join(',') }}' > {{ outs }}"

defaults:
  - report.txt
```

The [Jinja introduction and variable-substitution tutorial][jinja-tutorial]
provides a more detailed introduction. It describes Jinja2, so remember that
Netsuke exposes MiniJinja plus Netsuke-specific manifest control keys.

[jinja-tutorial]: https://ttl255.com/jinja2-tutorial-part-1-introduction-and-variable-substitution/

Use host-observing helpers only in trusted manifests. Netsuke bounds output
from network and command helpers, but it does not sandbox template evaluation.

## Read the signatures

Signatures below use `value | filter(arguments)` for filters,
`function(arguments)` for functions, and `value is test` for Jinja tests.
Arguments in square brackets are optional. “Pure” means the result depends only
on the supplied value and arguments. “Host-observing” helpers read the clock,
environment, filesystem, network, or subprocess state; `fetch` with a cache may
also write beneath Netsuke's cache directory.

## Transform paths

Path filters accept UTF-8 strings and return UTF-8 strings. Path parsing uses
the host platform's separator rules, so do not assume that Windows and Unix
split the same input identically.

- `path | basename` is pure and returns the final path component. For example,
  `{{ 'reports/daily.csv' | basename }}` produces `daily.csv`.
- `path | dirname` is pure and returns the parent, using `.` when the path has
  no explicit parent. For example, `{{ 'reports/daily.csv' | dirname }}`
  produces `reports`.
- `path | with_suffix(suffix[, count[, separator]])` is pure. `count` defaults
  to `1`, and `separator` defaults to `.`. For example,
  `{{ 'archive.tar.gz' | with_suffix('.zip', 2) }}` produces `archive.zip`.
- `path | relative_to(root)` is pure and requires `path` to be beneath `root`.
  For example, `{{ 'reports/daily.csv' | relative_to('reports') }}` produces
  `daily.csv`.
- `path | realpath` is host-observing. It canonicalizes an existing path,
  resolving links, and fails when the path cannot be resolved. The result may
  be relative or absolute: `.` produces the canonical absolute workspace path,
  and a relative link may resolve to an absolute target. Do not rely on the
  input's relativity being preserved. For example,
  `{{ 'input-link' | realpath }}`.
- `path | expanduser` is host-observing because it reads the home-directory
  environment. It expands `~` and `~/...`; named-user forms such as `~alice`
  are unsupported. The filter tries a platform-specific ladder of variables and
  uses the first one that resolves, treating an empty value as set (not
  skipped) except in the `HOMEDRIVE`/`HOMEPATH` case noted below:
  - POSIX hosts: `HOME`, then `USERPROFILE`.
  - Windows hosts: `HOME`, then `USERPROFILE`, then `HOMEDRIVE` joined with
    `HOMEPATH`, then `HOMESHARE`. The joined pair is used only when both
    halves are non-empty because an empty `HOMEPATH` would yield a bare
    drive letter (`C:`) and an empty `HOMEDRIVE` would yield a
    current-drive path (`\me`); an incomplete pair falls through to
    `HOMESHARE`.
  - If none of these resolve, the filter fails with an error.

  For example, `{{ '~/cache' | expanduser }}`.

## Read and identify files

These filters inspect the host filesystem and fail when their input cannot be
read. Relative paths are resolved from the workspace in which Netsuke runs.

- `path | contents([encoding])` returns file text. The default is `utf-8`;
  `utf8` is accepted as an alias, and no other encoding is currently supported.
  Example: `{{ 'fixtures/message.txt' | contents }}`.
- `path | size` returns the file length in bytes. Example:
  `{{ 'fixtures/message.txt' | size }}`.
- `path | linecount` counts text lines. It validates the file as strict UTF-8
  as the bytes arrive, so undecodable input is rejected rather than counted as
  opaque bytes, and a final sequence left incomplete at end of file is an
  error. A line ends at each LF byte, a trailing fragment after the last LF is
  a line of its own, an empty file has no lines, and a leading byte-order mark
  counts as content rather than a stripped prefix. Example:
  `{{ 'fixtures/message.txt' | linecount }}`.
- `path | hash([algorithm])` returns the full hexadecimal digest. The default
  is `sha256`; `sha512` is also available. Example:
  `{{ 'fixtures/message.txt' | hash('sha512') }}`.
- `path | digest([length[, algorithm]])` returns a prefix of the hash. Length
  defaults to `8` and the algorithm defaults to `sha256`. Example:
  `{{ 'fixtures/message.txt' | digest(12, 'sha512') }}`.

All four filters share one safety policy: the final path component is opened
without following symlinks, the opened object must be a regular file, and each
read stops at a shared byte budget (8 MiB by default). The budget counts bytes
and is inclusive: empty input and input exactly at the limit are accepted, one
byte more is refused, and every positive `u64` including `u64::MAX` is valid. A
read that exceeds the budget fails with a localized diagnostic quoting the path
and the byte limit, and returns no truncated content. `linecount` alone
validates bytes incrementally as it counts: a read that would itself exceed the
budget fails before those bytes are validated, so the budget diagnostic wins
for an over-limit chunk, while malformed input in an earlier admitted chunk is
reported even when the file would later exceed the budget. `contents` instead
validates the admitted bytes at end of file, so a later budget failure can
precede an earlier invalid byte, and `hash` and `digest` never validate UTF-8.
An object that opens but is not a regular file (a FIFO or a device node) is
refused with a diagnostic quoting the path alone; on Unix the open is
non-blocking, so a FIFO cannot wedge the render worker first. A symlink final
component is refused on both platforms, but not with the same diagnostic: on
Unix the default open declines to follow it, so the failure comes from the open
itself and names the path together with the platform's symbolic-link detail,
while on Windows the open declines to traverse the reparse point, so the
refusal comes from the opened handle and reuses the not-a-regular-file
diagnostic. On Unix the refusal is stated to both the kernel flag and cap-std's
logical resolver policy, so it also holds on macOS and on any host where
`openat2` is unavailable and the path is resolved one component at a time. That
Windows refusal covers every reparse tag, not only symlinks, and a
relative-target link is the supported opt-in case. Two optional keyword
arguments narrow a call:

- `max_bytes` lowers the budget for one call (a value above the configured
  budget is clamped to it). Example:
  `{{ 'fixtures/big.bin' | contents(max_bytes=1024) }}`.
- `follow_symlinks=true` waives that final-component refusal. The link must be
  the final component and its target must be relative; a directory component in
  the middle of the path is resolved by the capability that anchors the read,
  not waived by this argument. Example:
  `{{ 'version.txt' | contents(follow_symlinks=true) }}`.

See
[Configure file reading limits](users-guide.md#configure-file-reading-limits)
for the defaults, the full policy, and the trust model.

MD5 and SHA-1 are available only in builds compiled with Cargo feature
`legacy-digests`. Without that feature, `hash('md5')`, `hash('sha1')`, and their
`digest` equivalents fail with a feature-specific diagnostic. New manifests
should use SHA-256 or SHA-512.

## Transform collections

Collection filters are pure and preserve input order.

- `values | uniq` removes later duplicate values. Example:
  `{{ ['alpha', 'alpha', 'beta'] | uniq | join(',') }}` produces `alpha,beta`.
- `values | flatten` recursively flattens nested sequences. The subject and
  each immediate member of it must be a sequence or iterable; an immediate
  member that is a scalar is an error. Scalars reached *inside* a sequence are
  the values being collected and are retained in the result. Example:
  `{{ [[1, 2], [3]] | flatten | join(',') }}` produces `1,2,3`, whose leaves
  are the scalars `1`, `2`, and `3`. Leaves are kept depth-first from left to
  right, a shared value is expanded once per occurrence, and a string or map
  member is retained as a leaf rather than descended into.
- `values | group_by(attribute)` groups objects by an attribute while
  preserving first-seen key order. Missing attributes are errors. Example:
  `{{ ([{'kind': 'tool'}, {'kind': 'tool'}] | group_by('kind')).tool | length }}`
  produces `2`.
- `values | compact` removes `none`, undefined, and empty strings, preserving
  order. It drops nothing else: `0`, `false`, `[]`, `{}`, and a whitespace-only
  string are retained. That is what distinguishes it from MiniJinja's `select`,
  which keeps only truthy values and so also discards `0`, `false`, and empty
  sequences. Example: `{{ ['a', none, '', 'b'] | compact | join(',') }}`
  produces `a,b`. The filter charges 100,000 members per call and 1,000,000
  members per manifest. When the per-call ceiling binds, a call fails with
  `Manifest resource budget exhausted during collection` after the 100,001st
  pull; when the manifest allowance runs out first, the call fails earlier at
  the `collection_aggregate` stage, however small its input. No call retains
  more than 100,000 members. Members are counted as they are examined, so an
  all-blank subject is bounded too. Engine work that happens before a member
  exists is outside the bound: a repetition of an empty sequence scans its
  count, a slice with a very large start index skips the preceding members, and
  a reverse slice `values[::-1]` is materialized. Those costs are tracked in
  [#1228](https://github.com/leynos/netsuke/issues/1228).

`flatten` is bounded by fixed ceilings: at most 1,000,000 traversal visits
(containers included), at most 100,000 retained leaves, and a nesting depth of
at most 128. A breach raises an `InvalidOperation` error naming the ceiling
through `stdlib.collections.flatten.visit_limit`,
`stdlib.collections.flatten.item_limit`, or
`stdlib.collections.flatten.depth_limit`.

The visit and leaf ceilings are shared by every `flatten` call in one manifest
load, so a template loop that calls the filter repeatedly draws from the same
allowance rather than multiplying its work by the iteration count. The depth
ceiling applies to each traversal. The ceilings are identical during manifest
discovery, including `netsuke help targets`, and during full build rendering,
and they are not configurable.

The ceilings exist because MiniJinja sequences share their descendants, so a
compact template can describe an expansion far larger than the template that
built it, and because MiniJinja fuel counts engine instructions rather than
work performed inside a native filter. One cost stays unbounded: a single
`next()` call on a custom host object can block or allocate as much as the
object's implementation chooses. The traversal bounds how many items it asks
for, not the cost of one item.

`uniq` and `group_by` bound the keys they hash. Each call may traverse at most
100,000 value occurrences, reach a key depth of 128, and its validation walk
may charge at most 8 MiB of string and byte payload across its candidates. An
admitted key can still be hashed more than once by the native table. A value
the engine marks invalid is refused rather than hashed, because its error
detail is not exposed for a byte charge. The walk counts every occurrence,
including a descendant shared by two parents and the synthetic index a sequence
yields, because those are the nodes `MiniJinja` hashing visits. A breach raises
an `InvalidOperation` error naming the filter and the ceiling. A lookup on a
`group_by` result is checked under the same ceilings and returns no match when
its key is refused. The ceilings are per call, fixed, and separate from the
`compact` and `flatten` allowances. The walk assumes stable enumeration and
cannot interrupt work inside an iterator factory or a single `next()` call. It
bounds structural hashing, not equality comparisons between distinct keys that
collide in the native table; equal-length sequences built from empty sequences
and maps share one hash.

The following complete manifest exercises every path and collection filter. Its
filesystem inputs are created by the documentation test before Netsuke is run.

<!-- tested-example: stdlib-path-and-collection-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  records:
    - kind: tool
    - kind: tool
    - kind: input

targets:
  - name: stdlib-paths.txt
    command: >-
      printf '%s\n'
      "{{ 'fixtures/report.tmp' | basename }}"
      "{{ 'fixtures/report.tmp' | dirname }}"
      "{{ 'fixtures/report.tmp' | with_suffix('.txt') }}"
      "{{ 'fixtures/report.tmp' | relative_to('fixtures') }}"
      "{{ 'fixtures/message-link' | realpath }}"
      "{{ '~/notes.txt' | expanduser }}"
      "{{ 'fixtures/message.txt' | contents }}"
      "{{ 'fixtures/message.txt' | size }}"
      "{{ 'fixtures/message.txt' | linecount }}"
      "{{ 'fixtures/message.txt' | hash }}"
      "{{ 'fixtures/message.txt' | digest }}"
      "{{ ['alpha', 'alpha', 'beta'] | uniq | join(',') }}"
      "{{ [[1, 2], [3]] | flatten | join(',') }}"
      "{{ (records | group_by('kind')).tool | length }}"
      > {{ outs }}

defaults:
  - stdlib-paths.txt
```

## Test file types

File tests are host-observing and have signature `path is test`. A missing path
or a non-string value yields `false`; an inspection error is reported.

- `path is file` identifies regular files: `{{ 'input.txt' is file }}`.
- `path is dir` identifies directories: `{{ 'fixtures' is dir }}`.
- `path is symlink` identifies symbolic links without following them:
  `{{ 'input-link' is symlink }}`.
- `path is pipe` identifies named pipes on Unix:
  `{{ 'events.pipe' is pipe }}`.
- `path is block_device` identifies Unix block devices:
  `{{ '/dev/loop0' is block_device }}`.
- `path is char_device` identifies Unix character devices:
  `{{ '/dev/null' is char_device }}`.
- `path is device` identifies either block or character devices on Unix:
  `{{ '/dev/null' is device }}`.

The four special-file tests (`pipe`, `block_device`, `char_device`, and
`device`) always return `false` on non-Unix platforms. The runnable example
therefore demonstrates the portable tests and the Unix behaviour separately.

<!-- tested-example: stdlib-file-tests-manifest -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: stdlib-file-tests.txt
    command: >-
      printf '%s\n'
      "{{ 'fixtures/message.txt' is file }}"
      "{{ 'fixtures' is dir }}"
      "{{ 'fixtures/message-link' is symlink }}"
      "{{ 'fixtures/events.pipe' is pipe }}"
      "{{ 'fixtures/message.txt' is block_device }}"
      "{{ '/dev/null' is char_device }}"
      "{{ '/dev/null' is device }}"
      > {{ outs }}

defaults:
  - stdlib-file-tests.txt
```

## Work with time

- `now([offset=...])` is host-observing and returns the current timestamp.
  With no offset it uses UTC; `offset` accepts `Z` or `z` for UTC and signed
  ISO 8601 numeric offsets such as `+02:00`. The absolute whole-hour component
  must be below 24; `+24:00` and `-24:00` are invalid and return the existing
  invalid-offset error. The value exposes `iso8601`, `unix_timestamp`, and
  `offset`. Example: `{{ now(offset='+02:00').iso8601 }}`.
- `timedelta(**components)` is pure. It accepts `weeks`, `days`, `hours`,
  `minutes`, `seconds`, `milliseconds`, `microseconds`, and `nanoseconds`.
  Every component defaults to zero and may be negative. The result exposes
  `iso8601`, whole `seconds`, and subsecond `nanoseconds`. Example:
  `{{ timedelta(days=1, minutes=30).iso8601 }}`.

These helpers represent values during template expansion; they do not delay or
schedule build work.

<!-- tested-example: stdlib-time-manifest -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: stdlib-time.txt
    command: >-
      printf '%s\n'
      "{{ now(offset='+02:00').iso8601 }}"
      "{{ timedelta(days=1, hours=2, minutes=30).iso8601 }}"
      > {{ outs }}

defaults:
  - stdlib-time.txt
```

## Build shell recipe text

A recipe becomes shell text, so a value interpolated into a command is split on
whitespace and re-read by the shell unless it is encoded first. `shell_quote`
and `shell_join` perform that encoding; they are the supported alternative to
hand-rolled escaping and to shell parameter expansion, neither of which works
across shells.

- `value | shell_quote(dialect='sh')` renders `value` as exactly one shell word
  for the named dialect. The value must be a string; numbers, booleans,
  sequences, mappings, `none`, and undefined are all errors rather than being
  stringified. The empty string renders as `''`, not as nothing. Tab, escape,
  and non-ASCII text are preserved; NUL, carriage return, and line feed are
  rejected, because a Ninja binding is single-line by construction. One word is
  a promise about the shell, not only about the rendered text: for
  `dialect='sh'` a POSIX shell splitting that text produces exactly one field,
  byte-identical to the input. `tests/shell_filter_property_tests/` discharges
  that against a real `sh`, and its companion control proves the check can fail
  by feeding it a naive double-quoted witness.
- `values | shell_join(dialect='sh')` renders a list as one command line, with
  exactly one space between elements. Every element must be a string, and no
  element is dropped — `['']` renders as one empty word, which is why `compact`
  is a separate filter rather than an option here. Nested lists are not
  flattened. The filter accumulates into one buffer and stops at a fixed 1 MiB
  ceiling on the encoded command line. A join that would exceed the ceiling
  fails with `netsuke::jinja::shell::join_limit`, naming the ceiling and the
  member that could not fit without repeating that member's content. The
  ceiling is not configurable and applies to `help targets` and build rendering
  alike.
- `dialect` accepts `sh` and `powershell`. Omit it and the dialect is the one
  implied by the recipe's shell: `sh` on Unix, `powershell` on Windows. Pin it
  when the generated text must be byte-stable, because the default depends on
  the host and on configuration. `bash` is deliberately not accepted; `sh`
  output is valid Bash, and a real `bash` dialect would mean something
  different if it were added later.
- `compact` is the usual companion. `env('RUSTFLAGS', default='')` yields an
  empty string when the variable is unset, and `compact` removes it, so the
  shell word count does not change with the host's environment.

Both filters are pure given a dialect, and both have no function form: they are
filters only. **Their output is correct only in unquoted argv position.** A
value interpolated inside the shell's own double quotes is *data* to the shell,
so the quotes these filters emit would arrive literally and corrupt the
argument. Neither filter can detect that mistake, and neither protects a value
interpolated anywhere other than as a complete argv word.

The following manifest constructs a `RUSTFLAGS` value from an optional
environment override without any shell parameter expansion, and pins
`dialect='sh'` so its output is the same on every host.

<!-- tested-example: stdlib-optional-rustflags-manifest -->

```yaml
netsuke_version: "1.0.0"

vars:
  base_flags:
    - -D
    - warnings

targets:
  - name: rustflags.txt
    command: >-
      printf 'RUSTFLAGS=%s\n' {{ [base_flags | join(' '), env('RUSTFLAGS', default='')]
        | compact | join(' ') | shell_quote(dialect='sh') }} > {{ outs }}

defaults:
  - rustflags.txt
```

## Run commands and inspect the host

These helpers observe the host and should appear only in trusted manifests.

- `value | shell(command[, options])` sends `value` to a host shell command's
  standard input. Capture mode is the default and returns the command's
  standard output. Pass `{'mode': 'tempfile'}` (also spelled `stream` or
  `streaming`) to write bounded output to a persisted temporary file; these
  modes return the temporary file's path, not its contents. Example:
  `{{ 'hello' | shell('uppercase') | trim }}`.
- `value | grep(pattern[, flags[, options]])` runs the host `grep` executable
  over `value`. `flags` is a sequence such as `['-i']`; options have the same
  modes and return values as `shell`, including a persisted temporary-file path
  in `tempfile`, `stream`, or `streaming` mode. Availability and flag spelling
  are platform-dependent. Example:
  `{{ 'alpha\nbeta\n' | grep('beta') | trim }}`.
- `which(name, **options)` and `name | which(**options)` search for an
  executable and fail when none is found. Boolean options `all`, `canonical`,
  and `fresh` default to `false`; `cwd_mode` defaults to `auto` and also accepts
  `always` or `never`. With `all=true`, the result is a list. Example:
  `{{ which('guide-tool', canonical=true) }}`.
- `command_available(name, **options)` accepts the same options as `which` but
  returns `true` or `false` for ordinary misses. Example:
  `{{ command_available('guide-tool', cwd_mode='never') }}`.
- `env(name)` returns one environment variable, and `env(name, default='...')`
  returns `default` instead when the variable is missing. A present variable
  always takes precedence over the default, and an empty string is a present
  value, so it yields `''` rather than the default. The default is consulted
  only for a missing variable: a non-Unicode value is still an error, and a
  variable refused by the access policy is still refused. The default must be a
  string; a number, boolean, list, or map is rejected rather than stringified.
  Omitting the default, passing `default=none`, or passing an undefined default
  supplies no fallback at all: each behaves exactly as if the argument had not
  been written. Examples: `{{ env('NETSUKE_STDLIB_TOKEN') }}` and
  `{{ env('CC', default='cc') }}`.
- `glob(pattern)` returns matching workspace paths. It is host-observing;
  matches and separator syntax depend on workspace contents and platform.
  Example: `{{ glob('fixtures/*.txt') | join(',') }}`.

The executable example uses stub commands and a controlled `PATH`, environment
variable, and fixture directory, so it never depends on developer-installed
tools.

<!-- tested-example: stdlib-host-context-manifest -->

```yaml
netsuke_version: "1.0.0"

targets:
  - name: stdlib-host-context.txt
    command: >-
      printf '%s\n'
      "{{ 'hello' | shell('uppercase') | trim }}"
      "{{ 'alpha\nbeta\n' | grep('beta') | trim }}"
      "{{ which('guide-tool') }}"
      "{{ command_available('guide-tool', cwd_mode='never') }}"
      "{{ env('NETSUKE_STDLIB_TOKEN') }}"
      "{{ glob('fixtures/*.txt') | join(',') }}"
      > {{ outs }}

defaults:
  - stdlib-host-context.txt
```

## Fetch network content

`fetch(url[, cache=false])` is host-observing and retrieves a URL, returning
text for UTF-8 responses and bytes otherwise. HTTPS is the only allowed scheme
by default. `cache=true` enables the on-disk response cache. The response limit
counts bytes and is inclusive: an empty body and a body exactly at the limit
are accepted, one byte more is refused, and every positive `u64` including
`u64::MAX` is valid. A refused live response returns no content rather than a
truncated prefix; a refused cache read returns no content, and an entry that
grows after its metadata check is still refused. Network policy can be narrowed
or extended with Netsuke's `--fetch-*` options; see
[Configure network access](users-guide.md#configure-network-access).

The expression below is registry-tested for documentation drift but
deliberately not executed by the test suite: documentation tests must not make
network requests. Use a stable, policy-approved URL in a trusted manifest.

<!-- tested-example: stdlib-fetch-expression -->

```jinja
{{ fetch('https://example.com/toolchain.json', cache=true) }}
```

## Choose pure planning where practical

Pure helpers make generated build graphs reproducible. Host-observing helpers
are useful for discovery and conditional planning, but their results can vary
between machines or invocations. Prefer explicit manifest inputs when a value
is part of the build's reproducibility contract, and keep network or command
execution out of untrusted `Netsukefile` content.
