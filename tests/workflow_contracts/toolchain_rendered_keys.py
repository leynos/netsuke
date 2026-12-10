"""Check rendered cache keys carry the channel they were rendered for.

The renderers produce strings, so the contract reads the strings: every key
and prefix a lane restores must contain the channel the resolver supplied,
and each key must extend its own prefix. The two-channel fixture is what makes
a hardcoded literal visible, because it can match one channel and not the
other.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import typing as typ

from toolchain_contract_types import ENV_SCOPE, OUTPUT_SCOPE, Rendered, Violation

if typ.TYPE_CHECKING:
    import collections.abc as cabc


@dataclasses.dataclass(frozen=True, slots=True)
class Family:
    """The key names and prefix relationships one renderer writes.

    Attributes
    ----------
    names
        Every key and prefix that must contain the rendered channel.
    prefix_pairs
        ``(prefix, key)`` pairs where the key must start with the prefix.
    scope
        Destination file the family writes: ``output`` or ``env``.
    """

    names: tuple[str, ...]
    prefix_pairs: tuple[tuple[str, str], ...]
    scope: str


#: Every renderer's output shape. The Windows profiles share one action and
#: therefore one shape.
FAMILIES: typ.Final[dict[str, Family]] = {
    "linux": Family(
        ("registry", "registry-prefix"),
        (("registry-prefix", "registry"),),
        OUTPUT_SCOPE,
    ),
    "coverage": Family(
        ("CARGO_CACHE_KEY", "CARGO_CACHE_PREFIX"),
        (("CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),),
        ENV_SCOPE,
    ),
    "netsukefile": Family(
        ("CARGO_CACHE_KEY", "CARGO_CACHE_PREFIX"),
        (("CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),),
        ENV_SCOPE,
    ),
    **{
        profile: Family(
            ("registry", "registry-prefix", "sccache", "sccache-prefix"),
            (
                ("registry-prefix", "registry"),
                ("sccache-prefix", "sccache"),
            ),
            OUTPUT_SCOPE,
        )
        for profile in ("windows-gate", "windows-lint", "windows-smoke")
    },
}


def check_rendered(
    outputs: cabc.Mapping[str, Rendered], channel: str
) -> list[Violation]:
    """Require every rendered key family to carry the expected channel."""
    found: list[Violation] = []
    for renderer, family in FAMILIES.items():
        rendered = outputs.get(renderer)
        if rendered is None:
            found.append(Violation("missing-renderer-output", renderer))
            continue
        found.extend(_channel_violations(renderer, rendered, family, channel))
        found.extend(_prefix_violations(renderer, rendered, family))
    return found


def _channel_violations(
    renderer: str,
    rendered: Rendered,
    family: Family,
    channel: str,
) -> list[Violation]:
    """Report every key or prefix missing the rendered channel."""
    return [
        Violation(
            "renderer-missing-channel",
            f"{renderer} {name} is {rendered.value(name, family.scope)!r}, "
            f"expected {channel!r}",
        )
        for name in family.names
        if channel not in rendered.value(name, family.scope)
    ]


def _prefix_violations(
    renderer: str,
    rendered: Rendered,
    family: Family,
) -> list[Violation]:
    """Report every key that does not extend its own prefix."""
    return [
        Violation(
            "renderer-key-prefix-mismatch",
            f"{renderer} {key_name} does not start with {prefix_name}",
        )
        for prefix_name, key_name in family.prefix_pairs
        if not _key_extends_prefix(
            rendered.value(prefix_name, family.scope),
            rendered.value(key_name, family.scope),
        )
    ]


def _key_extends_prefix(prefix: str, key: str) -> bool:
    """Return whether ``key`` begins with a non-empty ``prefix``."""
    return bool(prefix) and bool(key) and key.startswith(prefix)
