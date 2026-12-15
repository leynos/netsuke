//! A9: the scanner and signature parser agree with a reference model.
//!
//! The installer's recursion guard rests on two claims the example tests can
//! only sample: a public name in code position is rejected even when inert
//! text surrounds it, and a name confined to quotes, comments, or raw blocks
//! is accepted; and the signature parser reports declared names in order while
//! its default-safety decision follows the engine's assignment order.
//!
//! The inert-region properties do not generate arbitrary prose: they select
//! the prefix and suffix from four fixed `INERT_BODIES`. That is enough to
//! show neither property restates the scanner — a region the scanner wrongly
//! skipped shows up as an accepted live call, and a region it wrongly scanned
//! shows up as a rejected inert name — while keeping the cases readable.

use proptest::prelude::*;

use crate::manifest::jinja_macros::{
    MacroDoubleError, ReservedNameKind, check_stand_in_source, parameter_names,
};

/// The public name the properties substitute when it appears.
const PUBLIC: &str = "m";

/// The observer global, reserved by the installer.
const OBSERVER: &str = "__netsuke_double_observe";

/// Bodies whose only mention of the public name is inert.
const INERT_BODIES: [&str; 4] = [
    "text m() more",
    "{{ 'm()' }}",
    "{# m() #}ok",
    "{% raw %}{{ m() }}{% endraw %}ok",
];

proptest! {
    /// A live call is rejected when inert text selected from `INERT_BODIES`
    /// surrounds it, so a region the scanner skips cannot also swallow a call
    /// after it. The prefix and suffix are sampled, not generated arbitrarily.
    #[test]
    fn a_live_call_is_rejected_between_inert_regions(
        prefix in prop::sample::select(INERT_BODIES.to_vec()),
        suffix in prop::sample::select(INERT_BODIES.to_vec()),
    ) {
        let body = format!("{prefix}{{{{ m() }}}}{suffix}");
        let outcome = check_stand_in_source(PUBLIC, "stub()", &body);
        prop_assert!(
            matches!(outcome, Err(MacroDoubleError::StandInRecurses { .. })),
            "a call in code position must be rejected for {body:?}, got {outcome:?}"
        );
    }

    /// A name confined to quotes, comments, or raw blocks is accepted.
    #[test]
    fn a_name_confined_to_an_inert_region_is_accepted(
        body in prop::sample::select(INERT_BODIES.to_vec()),
    ) {
        let outcome = check_stand_in_source(PUBLIC, "stub()", body);
        prop_assert!(
            outcome.is_ok(),
            "a name in inert text must be accepted for {body:?}, got {outcome:?}"
        );
    }

    /// Declared parameters come back in written order, and a trailing comma
    /// does not create a phantom parameter.
    #[test]
    fn declared_parameters_round_trip_in_order(
        names in prop::collection::vec(identifier(), 1..=6),
        trailing_comma in any::<bool>(),
    ) {
        let comma = if trailing_comma { "," } else { "" };
        let signature = format!("stub({}{comma})", names.join(", "));
        let declared = parameter_names(&signature);
        let expected: Vec<&str> = names.iter().map(String::as_str).collect();
        prop_assert_eq!(
            declared,
            Some(expected),
            "parameters should round-trip in order for {:?}",
            signature
        );
    }

    /// A default referencing the public name is rejected exactly when no
    /// later parameter assigns it, which is the order the engine uses.
    ///
    /// Every generated signature is one `MiniJinja` accepts: once a parameter
    /// carries a default, each later parameter carries one too
    /// (`stub(x=m, m)` is a parse error). The safe case declares `m` after the
    /// default with its own default, and the rejecting case declares `m`
    /// before the default as a required parameter.
    #[test]
    fn a_default_is_safe_only_when_a_later_parameter_assigns_the_name(
        filler in 0usize..3,
        later in any::<bool>(),
    ) {
        let signature = default_signature(filler, later);
        let outcome = check_stand_in_source(PUBLIC, &signature, "ok");
        let is_rejected = matches!(outcome, Err(MacroDoubleError::StandInRecurses { .. }));
        prop_assert_eq!(
            is_rejected,
            !later,
            "default safety should follow assignment order for {:?}, got {:?}",
            signature,
            outcome
        );
    }

    /// A generated name or the observer global is rejected as a collision with
    /// the installer's namespace.
    #[test]
    fn a_reserved_name_is_rejected_as_generated(name in generated_name()) {
        let body = format!("{{{{ {name}() }}}}");
        let outcome = check_stand_in_source(PUBLIC, "stub()", &body);
        prop_assert!(
            matches!(
                outcome,
                Err(MacroDoubleError::ReservedName {
                    kind: ReservedNameKind::Generated,
                    ..
                })
            ),
            "a generated name in code position must be rejected for {body:?}, got {outcome:?}"
        );
    }
}

/// Build a MiniJinja-valid signature whose defaulted slot references `m`.
///
/// Parameters are assigned last to first, and a default evaluates just before
/// its own parameter is assigned, so `m` is available to `q=m()` only when it
/// is declared *after* `q`. `MiniJinja` also requires every parameter after a
/// default to carry a default, so both signatures put all required parameters
/// first and only then the defaulted ones:
///
/// - the safe case is `p0, …, q=m(), m='Ada'` — `m` follows `q` with its own
///   default, so it is assigned before `q`'s default runs and the call is safe;
/// - the rejecting case is `m, p0, …, q=m()` — `m` precedes `q`, so it is
///   assigned after `q`'s default has already reached the global and recursed.
fn default_signature(filler: usize, later: bool) -> String {
    let required = |start: usize| (start..start + filler).map(|index| format!("p{index}"));
    let parts: Vec<String> = if later {
        required(0)
            .chain(["q=m()".to_owned(), format!("{PUBLIC}='Ada'")])
            .collect()
    } else {
        std::iter::once(PUBLIC.to_owned())
            .chain(required(0))
            .chain(["q=m()".to_owned()])
            .collect()
    };
    format!("stub({})", parts.join(", "))
}

/// A Jinja identifier that is not the public name.
fn identifier() -> impl Strategy<Value = String> {
    "[a-z][a-z0-9_]{0,6}".prop_filter("avoid the public name", |name| name != PUBLIC)
}

/// A name the installer reserves, either prefixed or the observer global.
fn generated_name() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z]{0,8}".prop_map(|tail| format!("__netsuke_double_{tail}")),
        Just(OBSERVER.to_owned()),
    ]
}
