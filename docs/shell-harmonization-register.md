# Shell harmonization register

This register tracks [RFC 0036, section 8.2][rfc] for
[the programme](https://github.com/leynos/netsuke/issues/1104). The source
baseline is `32f569a19`. Each entry separates the original regression from the
work needed to move its contract to a shared implementation. The original tests
remain acceptance cases throughout migration.

## Production responsibilities

- [IR interpolation](../src/ir/cmd_interpolate/mod.rs) admits marker positions.
  Commands enter through `interpolate_command_with_bindings` and scripts through
  `interpolate_script_with_bindings`. Both must use the same dialect and
  source coordinates. Preserve script variables under ADR-0034. The command
  rejection checks, POSIX lexical tracker and separate script and command
  substitution walks remain under IR ownership until #1093 and #1094 replace
  their independent classifications.
- [Shell words](../src/shell_word.rs) own admissibility and encoding under
  ADR-0041. `encode_into` and `quote_word` must agree for the same dialect and
  input. [Recipe shell](../src/recipe_shell/mod.rs) selects the dialect. A word
  encoder cannot decide whether a source position accepts a word.
- [Glob expansion](../src/manifest/glob/mod.rs) owns path identity and
  conversion into template paths. #1095 must distinguish restrictions needed
  for template transport from restrictions on paths returned by the library.
- [The runner](../src/runner/recipe_shell/mod.rs) resolves Windows legacy
  interpreters. [Ninja generation](../src/ninja_gen/recipe_shell/mod.rs)
  serializes commands, scripts, command lists and response-file variants.
  Direct library generation must observe the same binding contract as the
  runner. #1095 owns reconciliation of default and explicit interpreter
  selection. Preserve the separate Ninja escaping step under ADR-0014.
- [Lint shell scanning](../src/lint/rules/shellscan/mod.rs) provides advice.
  Its segment and word boundaries cannot authorize execution. #1098 must
  account for retained advisory differences and remove redundant admission
  logic once the production paths have migrated.

[RFC 0026][binding] owns the resolved operation and interpreter identity.
ADR-0019 governs allow-listed structured shells. Keep structured arguments
structured. Where a recipe actually contains shell text, #1092 must attach the
admission result to that same resolved operation. The backend must use the
selected interpreter without another resolution or quoting pass.

## Original regressions and migration decisions

Each linked commit contains the original tests. The disposition in each entry
is the target for review. No migration PR has landed at this baseline. Record
its link, qualified platform evidence and final disposition before closing an
entry under #1098.

- **#967** landed in #1049 ([a74320e86][c967]). Preserve script bytes through
  the POSIX `printf` transport, including dollar signs and backslashes. Keep
  the script tests in `tests/ninja_dollar_escaping_tests/scripts.rs`. Ninja
  transport retains this check under ADR-0014 and ADR-0034. #1093 checks the
  resulting bytes against the selected shell.
- **#971** landed in #1058 ([974428fef][c971]). A hash within a word and a
  comment opener at a token boundary have different meanings. Carry the POSIX
  lexical boundary and tracker tests into #1093. Subsume both command and
  script classification in IR admission under ADR-0041 and #1100.
- **#980** landed in #1082 ([c876cb79e][c980]). Keep Windows interpreter
  selection independent of workspace search order. Preserve the default
  interpreter and library binding tests. The runner and direct generation paths
  must retain trusted absolute binding under ADR-0071. #1095 and #1101 own the
  shared resolution contract.
- **#984** landed in #1075 ([0f41b0197][c984]). Preserve active backslash
  parity before path markers. Use the IR marker cases and Ninja backslash tests
  together. #1093 subsumes classification in POSIX IR admission, leaving
  contextual encoding with the ADR-0041 word encoder and #1100.
- **#990** landed in #1076 ([83dcb492d][c990]). A Unix backslash within a
  filename must survive glob expansion. Keep the glob identity and property
  tests at the path adapter under #1095. Preserve path bytes before the
  ADR-0041 encoder sees them.
- **#998** landed in #1081 ([10fa3ce13][c998]). Preserve POSIX delimiter
  word boundaries in here-documents. Carry the delimiter word and script tests
  into #1093. Subsume delimiter classification in the qualified IR traversal
  under #1099 and #1100.
- **#1017** landed in #1130 ([a14a8475b][c1017]). Retain the template glob
  comma rejection and its expansion and property tests until #1094 and #1095
  qualify PowerShell argument transport. The glob adapter owns this
  restriction. Record any relaxation under #1103 and ADR-0041.
- **#1029** remains open without a fix PR or landing. Preserve empty native
  arguments and embedded quotes across legacy PowerShell invocation. #1094 must
  compare the actual arguments recorded by a native Windows process. Parser
  acceptance cannot establish this property. Ninja transport owns the native
  boundary under #1101, separately from ADR-0071 interpreter selection.

## Evidence and decision gates

The linked tests establish the regression inventory. They do not establish
equivalence across interpreters. For each entry, #1091 must record the pinned
parser and interpreter versions, dialect, operating system and corpus results.
Issue #1092 must link the production function to its independent oracle and
record unsupported syntax. Include generated cases for path identity, marker
positions and quoting. Record disagreements before accepting a candidate under
[parser selection](https://github.com/leynos/netsuke/issues/1099).

[Insertion roles](https://github.com/leynos/netsuke/issues/1100) must define
admitted contexts before encoding changes.
[Interpreter and transport policy](https://github.com/leynos/netsuke/issues/1101)
must account for the shell, native argument decoder and Ninja as external
implementations. [Compatibility](https://github.com/leynos/netsuke/issues/1103)
must record observable changes and migration examples before rollout.

[Proof policy](https://github.com/leynos/netsuke/issues/1102) must reconcile the
[verification guide](formal-verification-methods-in-netsuke.md) and
[developer guidance](developers-guide.md) before requiring new gates. Keep
ADR-0047's small production-connected Kani bounds explicit in #1096. For #1097,
identify the production representation, independent semantic model, premises
and preservation or composition lemma for each kernel. Record which inputs
trigger each workflow and which failures block a change. Neither bounded
exploration nor a kernel proof establishes the behaviour of an external
interpreter. No new proof obligation is marked discharged here.

[rfc]: rfcs/rfc-0036-shell-parsing-and-verified-transformations.md
[binding]: rfcs/rfc-0026-harden-the-compiler-and-execution-boundaries.md
[c967]: https://github.com/leynos/netsuke/commit/a74320e86ef17e01d90d3217ed5518063f7044bd
[c971]: https://github.com/leynos/netsuke/commit/974428fefad54a237266df783acde5a9531f64a5
[c980]: https://github.com/leynos/netsuke/commit/c876cb79e910a345e130e59da57e54e3526863bb
[c984]: https://github.com/leynos/netsuke/commit/0f41b01971fecd0905cee669b5f389c17d32d177
[c990]: https://github.com/leynos/netsuke/commit/83dcb492ddf33c4b6a2a3c336377b8899c051e1a
[c998]: https://github.com/leynos/netsuke/commit/10fa3ce13f6478d7951f3c99b29e97395d047b80
[c1017]: https://github.com/leynos/netsuke/commit/a14a8475b0c79f5c58c34e1bdf9e06a534baddc9
