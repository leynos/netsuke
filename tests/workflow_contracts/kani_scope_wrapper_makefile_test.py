"""Hold the wrapper suite's Makefile wiring to the variable the suite reads.

`tests/kani_scope_wrapper_e2e_tests.rs` treats an unset
`NETSUKE_KANI_SCOPE_WRAPPER_STRICT` as "skipping is allowed". The Makefile is
what turns a skip into a failure, so the two files have to agree on the
variable's name and on a default of 1. A lane that lost the export, or that
exported a name the suite does not read, would report green while skipping
every scenario it exists to prove.

That agreement is a relationship between two files, which is what these
contracts assert. They deliberately say nothing about how either file's prose
describes it, so rewording a comment or a document cannot fail them.

Run via ``make test-workflow-contracts``.
"""

import re

from workflow_loading import MAKEFILE_PATH, REPO_ROOT

#: The Makefile target the `kani-smoke` job runs.
TARGET = "test-kani-scope-wrapper"

#: The Makefile variable holding the strict-mode switch.
STRICT_VARIABLE = "KANI_SCOPE_WRAPPER_STRICT"

#: The environment variable the suite reads, and the source that names it.
SUITE_VARIABLE = "NETSUKE_KANI_SCOPE_WRAPPER_STRICT"
SUITE_SOURCE = REPO_ROOT / "tests" / "kani_scope_wrapper_e2e_tests" / "host.rs"


def test_the_makefile_target_defaults_strict_mode_to_one() -> None:
    """Require the target, and a default that makes a skip a failure.

    A default of 0 would leave the lane green on a host that could not run a
    single scenario, which is the coverage-in-name-only case the suite's
    strict mode exists to prevent.
    """
    text = MAKEFILE_PATH.read_text(encoding="utf-8")
    assert re.search(rf"^{TARGET}:", text, re.MULTILINE), (
        f"the Makefile must keep the `{TARGET}` target"
    )
    assert re.search(rf"^{STRICT_VARIABLE}\s*\?=\s*1$", text, re.MULTILINE), (
        f"`{STRICT_VARIABLE}` must default to 1, so a skip fails the lane"
    )


def test_the_makefile_exports_the_variable_the_suite_reads() -> None:
    """Require both files to name the same variable.

    The Makefile side is read by make; the suite side is a Rust constant. If
    the two names drift apart the export becomes inert and the suite falls
    back to skipping, with nothing failing. Comparing the names across the two
    files is the check that survives any rewording of either.
    """
    makefile = MAKEFILE_PATH.read_text(encoding="utf-8")
    assert f"{SUITE_VARIABLE}=$({STRICT_VARIABLE})" in makefile, (
        f"the target must export `{SUITE_VARIABLE}` from `{STRICT_VARIABLE}`"
    )
    suite = SUITE_SOURCE.read_text(encoding="utf-8")
    assert f'"{SUITE_VARIABLE}"' in suite, (
        f"the suite must read `{SUITE_VARIABLE}`, the name the Makefile exports"
    )
