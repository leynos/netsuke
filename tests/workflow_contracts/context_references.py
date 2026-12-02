"""Recognise a context-path reference however GitHub spells it.

A workflow expression names the same context property through a dotted path, a
bracketed string key, whitespace-separated tokens, or a computed key, and a
``run`` block may embed any of those inside shell quotes. A contract that
forbids a reference -- a write guard reading the pull request payload, say --
must therefore search a normalised form rather than one spelling.

The normalisation folds bracketed string keys into dotted paths and removes
whitespace around member-access dots. Two readers expose it: one for Actions
expressions, where ordinary string literals are removed, and one for shell
source, where they are kept because GitHub interpolates an embedded expression
before the shell sees the text.

This module is separate from :mod:`actions_expressions` so the expression
reader stays inside the repository's module-length ceiling, and because
recognising a context reference is a different question from reading an
expression's structure.
"""

import re

from actions_expressions import unquoted_positions

#: A bracketed string key, which may name the same property as a dotted one.
_BRACKETED_STRING_KEY = re.compile(r"\[\s*'((?:[^']|'')*)'\s*\]")
#: A key that can be written in dotted form. A key with an apostrophe, space,
#: or dot cannot, and must keep its original quoting so the literal scanner
#: still recognises where the key ends.
_DOTTED_KEY = re.compile(r"[A-Za-z_][A-Za-z0-9_-]*")


def _fold_key(match: re.Match[str]) -> str:
    """Fold one bracketed key when dotted syntax can spell it unchanged.

    Returns
    -------
    str
        The dotted form, or the key's original bracketed spelling.
    """
    key = match.group(1).replace("''", "'")
    return f".{key}" if _DOTTED_KEY.fullmatch(key) else match.group(0)


#: Whitespace around a member-access dot. GitHub's expression lexer ignores
#: whitespace between path tokens, so `a . b` and `a.b` name the same property.
_PATH_SEPARATOR = re.compile(r"\s*\.\s*")
#: A member access to the GitHub event payload, case-folded. The `github`
#: anchor keeps an unrelated `steps.event.outputs` read out of the match, and
#: the boundary keeps the sibling `github.event_name` property out of it.
_EVENT_MEMBER = re.compile(r"(?<![\w.-])github\.event(?![\w-])")
#: An index into `github` or into its event payload. A computed key cannot be
#: folded, so any such index in a guarded expression is refused rather than
#: assumed benign.
_INDEXED_GITHUB = re.compile(r"(?<![\w.-])(?:github\s*\[|github\s*\.\s*event\s*\[)")
#: One access chain from the event payload to the pull request payload. The gap
#: may contain member accesses, indexed keys, and call parentheses, but not an
#: operator, brace, comma, or semicolon: those end the reference, so an unrelated
#: `steps.pull_request` in the same field is not part of this chain.
_PAYLOAD_PULL_REQUEST = re.compile(
    r"(?<![\w.-])github\.event(?![\w-])[^&|=!{},;<>$]*\.pull_request(?![\w-])"
)
#: A reference to the whole event or whole `github` context, which transfers
#: every property including the pull request head. The exclusions keep a member
#: access (`github.event.action`, `github.sha`) and an indexed access (covered
#: by `_INDEXED_GITHUB`) out of the match.
_WHOLE_OBJECT = re.compile(
    r"(?<![\w.-])(?:github|github\.event)(?![\w-])(?!\s*[.\[])",
)
#: A wildcard object filter projected from the `github` context. `*` iterates
#: every property of an object, so `github.event.*.head.sha` reaches the pull
#: request head and `github.*` projects the whole context. Bracket keys are
#: accepted because the filter may be written as `['*']`.
_WILDCARD_ACCESS = re.compile(
    r"(?<![\w.-])github(?:\s*\.\s*[\w-]+|\s*\[\s*'[\w-]+'\s*\])*"
    r"\s*(?:\.\s*\*|\[\s*'\*'\s*\])"
)


def context_reference_source(value: str) -> str:
    """Return *value* with context-key spellings folded into dotted paths.

    A ``run`` block is shell source rather than an Actions expression, so its
    single quotes are shell quoting: GitHub interpolates a ``${{ }}`` expression
    inside them before the shell sees the text. Ordinary literals are therefore
    kept, and only the bracket-to-dot folding and path-separator whitespace
    normalisation apply, so a reference cannot hide inside shell quotes or
    across spaced index tokens.

    Parameters
    ----------
    value : str
        A run block, action input, or environment value as written.

    Returns
    -------
    str
        The text with every bracketed string key folded into dotted form and
        whitespace around member-access dots removed.

    Examples
    --------
    >>> reference = "github.event['pull_request'].head.sha"
    >>> "pull_request.head.sha" in context_reference_source(reference)
    True
    >>> embedded = "echo '${{ github.event.pull_request.head.sha }}'"
    >>> "pull_request.head.sha" in context_reference_source(embedded)
    True
    >>> spaced = "github.event['pull_request'] ['head'] ['sha']"
    >>> "pull_request.head.sha" in context_reference_source(spaced)
    True
    >>> quoted_key = "github['a''b'] == ''"
    >>> context_reference_source(quoted_key) == quoted_key
    True
    """
    folded = _BRACKETED_STRING_KEY.sub(_fold_key, value)
    return _PATH_SEPARATOR.sub(".", folded)


def context_reference_text(expression: str) -> str:
    """Return *expression*'s context references with ordinary literals removed.

    A contract that forbids a context path -- a write guard reading the pull
    request's head, say -- must search the expression's operators and paths, not
    a comment or an expected value that happens to spell the same text inside a
    literal.

    A bracketed string key names the same context property as a dotted one, so
    ``github.event['pull_request'].head.sha`` is folded to
    ``github.event.pull_request.head.sha`` before ordinary literals are removed.
    A detector that only removed literals would erase the segment and let the
    indexed spelling through.

    Parameters
    ----------
    expression : str
        An Actions expression, with or without the ``${{ }}`` wrapper.

    Returns
    -------
    str
        The expression's context paths with bracketed string keys folded to
        dotted form and all other string literals removed.

    Examples
    --------
    >>> quoted = "a && b == 'pull_request.head.sha'"
    >>> "pull_request.head.sha" in context_reference_text(quoted)
    False
    >>> reference = "github.event['pull_request'].head.sha"
    >>> "pull_request.head.sha" in context_reference_text(reference)
    True
    >>> dotted = "github.event.pull_request.head.sha != ''"
    >>> "pull_request.head.sha" in context_reference_text(dotted)
    True
    """
    unfolded = context_reference_source(expression)
    return "".join(unfolded[index] for index, _ in unquoted_positions(unfolded))


def reads_event_payload(expression: str) -> bool:
    """Return whether an expression reads the GitHub event payload.

    A write guard or the enforcement expression must be authorized by the
    gate's outputs, never by event data. The rule is stated over the payload
    rather than over one spelling of the pull request head: context keys are
    case-insensitive, and a computed key hides the property it reads, so the
    reader refuses any member access to the payload and any index into
    ``github`` or its event payload.

    A quoted ``'pull_request'`` is an ordinary literal -- an event-name
    comparison, say -- and is removed before the search. The sibling
    ``github.event_name`` property is not a payload read and is allowed.

    Parameters
    ----------
    expression : str
        An Actions expression, with or without the ``${{ }}`` wrapper.

    Returns
    -------
    bool
        Whether the expression reads a member of the event payload, or indexes
        ``github`` or its event payload with a key that cannot be folded.

    Examples
    --------
    >>> reads_event_payload("github.event.pull_request.head.sha == github.sha")
    True
    >>> reads_event_payload("github.event.PULL_REQUEST.head.sha != ''")
    True
    >>> computed = "github.event[format('{0}_{1}', 'pull', 'request')].head.sha"
    >>> reads_event_payload(computed)
    True
    >>> reads_event_payload("github['event']['pull_request'].head.sha")
    True
    >>> reads_event_payload("steps.event.outputs.ready == 'true'")
    False
    >>> reads_event_payload("github.event_name == 'pull_request'")
    False
    >>> apostrophe = "github['a''b'] == '' && github.event.pull_request.head.sha != ''"
    >>> reads_event_payload(apostrophe)
    True
    >>> reads_event_payload("github.event.*.head.sha")
    True
    >>> reads_event_payload("github.*.pull_request.head.sha")
    True
    >>> reads_event_payload("contains(toJSON(github), 'release')")
    True
    >>> reads_event_payload("github.sha == 'abc'")
    False
    >>> reads_event_payload("matrix.github.event.action == 'opened'")
    False
    """
    text = context_reference_text(expression).casefold()
    return bool(
        _EVENT_MEMBER.search(text)
        or _INDEXED_GITHUB.search(text)
        or _WILDCARD_ACCESS.search(text)
        or _WHOLE_OBJECT.search(text)
    )


def expression_carries_payload_read(expression: str) -> bool:
    """Return whether an Actions expression reads the pull request payload.

    The expression may reach the payload through a dotted, indexed, or
    case-varied chain; through a computed key or wildcard object filter; or by
    transferring the whole event or ``github`` object. A step or job output
    merely named ``pull_request`` is not a payload read, and a quoted
    ``'github.event.pull_request.head.sha'`` is fixed text rather than a
    reference, so ordinary literals are removed first.

    Parameters
    ----------
    expression : str
        An Actions expression, with or without the ``${{ }}`` wrapper.

    Returns
    -------
    bool
        Whether the expression reads the pull request payload, indexes
        ``github`` or its event payload with a key that cannot be folded, uses
        a wildcard object filter, or transfers a whole object.

    Examples
    --------
    >>> expression_carries_payload_read(
    ...     "${{ github.event.pull_request.head.sha }}"
    ... )
    True
    >>> expression_carries_payload_read(
    ...     "${{ github.event['pull_request'] ['head'] ['sha'] }}"
    ... )
    True
    >>> expression_carries_payload_read("${{ steps.pull_request.outputs.ready }}")
    False
    >>> expression_carries_payload_read(
    ...     "${{ 'github.event.pull_request.head.sha' }}"
    ... )
    False
    >>> nested = "${{ matrix.github.event.pull_request.head.sha }}"
    >>> expression_carries_payload_read(nested)
    False
    >>> compared = "${{ github.event.action > steps.pull_request.outputs.head }}"
    >>> expression_carries_payload_read(compared)
    False
    """
    text = context_reference_text(expression).casefold()
    return bool(
        _PAYLOAD_PULL_REQUEST.search(text)
        or _INDEXED_GITHUB.search(text)
        or _WHOLE_OBJECT.search(text)
        or _WILDCARD_ACCESS.search(text)
    )
