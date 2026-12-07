"""Check rendered cache keys carry the channel they were rendered for.

The renderers produce strings, so the contract reads the strings: every key
and prefix a lane restores must contain the channel the resolver supplied,
and each key must extend its own prefix. The two-channel fixture is what makes
a hardcoded literal visible, because it can match one channel and not the
other.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

from toolchain_contract_types import Violation

if typ.TYPE_CHECKING:
    import collections.abc as cabc


def check_rendered(
    outputs: cabc.Mapping[str, cabc.Mapping[str, str]], channel: str
) -> list[Violation]:
    """Require every rendered key family to carry the expected channel."""
    found: list[Violation] = []
    families = {
        "linux": ("registry", "registry-prefix"),
        "coverage": ("CARGO_CACHE_KEY", "CARGO_CACHE_PREFIX"),
        "netsukefile": ("CARGO_CACHE_KEY", "CARGO_CACHE_PREFIX"),
        "windows-gate": (
            "registry",
            "registry-prefix",
            "sccache",
            "sccache-prefix",
        ),
        "windows-lint": (
            "registry",
            "registry-prefix",
            "sccache",
            "sccache-prefix",
        ),
        "windows-smoke": (
            "registry",
            "registry-prefix",
            "sccache",
            "sccache-prefix",
        ),
    }
    for renderer, names in families.items():
        rendered = outputs.get(renderer)
        if rendered is None:
            found.append(Violation("missing-renderer-output", renderer))
            continue
        for name in names:
            value = rendered.get(name, "")
            if channel not in value:
                found.append(
                    Violation(
                        "renderer-missing-channel",
                        f"{renderer} {name} is {value!r}, expected {channel!r}",
                    )
                )
        for prefix_name, key_name in _prefix_pairs(renderer):
            prefix = rendered.get(prefix_name, "")
            key = rendered.get(key_name, "")
            if not _key_extends_prefix(prefix, key):
                found.append(
                    Violation(
                        "renderer-key-prefix-mismatch",
                        f"{renderer} {key_name} does not start with {prefix_name}",
                    )
                )
    return found


def _key_extends_prefix(prefix: str, key: str) -> bool:
    """Return whether ``key`` begins with a non-empty ``prefix``."""
    return bool(prefix) and bool(key) and key.startswith(prefix)


def _prefix_pairs(renderer: str) -> tuple[tuple[str, str], ...]:
    """Return each renderer's prefix-to-key pairs."""
    match renderer:
        case "linux":
            return (("registry-prefix", "registry"),)
        case "coverage" | "netsukefile":
            return (("CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),)
        case _:
            return (
                ("registry-prefix", "registry"),
                ("sccache-prefix", "sccache"),
            )
