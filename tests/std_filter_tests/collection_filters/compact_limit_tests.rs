//! Consumption limits for the `compact` filter.
//!
//! `compact` used to collect every member of its subject. `MiniJinja`'s lazy
//! sequence repetition (`[none] * n`) makes a short expression name an
//! arbitrarily large logical input, so collecting first let a manifest request
//! unbounded CPU and memory before template evaluation resumed. These tests pin
//! the fix: a standalone registration enforces the documented per-call member
//! ceiling even when no manifest-wide budget exists, and it charges a member
//! before deciding whether to retain it.
//!
//! The counted source below distinguishes the plausible incorrect
//! implementations. Charging only retained members lets an all-blank
//! repetition run forever, and the hard guard turns that defect into a fast
//! failure rather than a hung test. Charge-before-append ordering is
//! structural: a failed call discards the vector, so the observable guarantee
//! is the pull count and the ceiling on retained members.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use anyhow::{Context, Result, bail, ensure};
use minijinja::{
    ErrorKind, context,
    value::{Value, ValueKind},
};
use rstest::rstest;
use test_support::fluent::normalize_fluent_isolates;

use super::fallible;

/// The documented per-call member ceiling for one collection filter call.
///
/// The integration-test crate sees the public stdlib surface only, so the
/// number is restated here. `docs/users-guide.md` states the same ceiling, and
/// the manifest budget unit tests pin the crate-internal constants against the
/// documented values.
const PER_CALL_LIMIT: usize = 100_000;

/// A source several times the ceiling, so a bounded filter must stop early.
const OVERSIZED_SOURCE: usize = PER_CALL_LIMIT * 3;

/// Pull members from a shared source, counting and guarding every pull.
///
/// The guard is one past the ceiling: the filter is allowed to pull the member
/// that discovers exhaustion, but a filter that keeps pulling has lost the
/// bound and must fail the test immediately rather than run to completion.
struct CountedSource {
    /// Members left in this finite source.
    remaining: usize,
    /// Shared count of members pulled so far.
    consumed: Arc<AtomicUsize>,
    /// Highest pull count the filter may reach before this fixture panics.
    guard: usize,
    /// Member value this source yields.
    member: Value,
}

impl Iterator for CountedSource {
    type Item = Value;

    fn next(&mut self) -> Option<Value> {
        if self.remaining == 0 {
            return None;
        }
        let count = self.consumed.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(
            count <= self.guard,
            "compact pulled {count} members, past the {guard}-member guard; the consumption \
             limit did not stop the filter",
            guard = self.guard
        );
        self.remaining -= 1;
        Some(self.member.clone())
    }
}

/// Build a finite iterable that counts its pulls and guards its upper bound.
///
/// The source is finite and several times the ceiling; without the guard a
/// filter that ignored the limit would still terminate, so the guard turns lost
/// bounding into a fast, named failure rather than a slow comparison.
fn counted_source(total: usize, member: Value) -> (Value, Arc<AtomicUsize>) {
    let consumed = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&consumed);
    let source = Value::make_iterable(move || CountedSource {
        remaining: total,
        consumed: Arc::clone(&counter),
        guard: PER_CALL_LIMIT + 1,
        member: member.clone(),
    });
    (source, consumed)
}

/// Render one compact expression under the standalone stdlib environment.
fn compacted_length(
    env: &minijinja::Environment<'_>,
    source: &Value,
) -> Result<usize, minijinja::Error> {
    let expression = env.compile_expression("source | compact | length")?;
    let rendered = expression.eval(context!(source => source))?;
    rendered.as_usize().ok_or_else(|| {
        minijinja::Error::new(
            ErrorKind::InvalidOperation,
            "compact length did not render as a number",
        )
    })
}

/// The reported trigger: a lazy repetition one member over the ceiling fails.
///
/// `[none] * 100001` names 100,001 logical members in a few source bytes. The
/// filter must stop at the ceiling and report the resource limit rather than
/// collect the whole repetition.
#[test]
fn compact_rejects_a_repetition_one_member_over_the_per_call_limit() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let count = PER_CALL_LIMIT + 1;
    let template = format!("{{{{ ([none] * {count}) | compact | length }}}}");
    let Err(error) = env.render_str(&template, context! {}) else {
        bail!("compact must reject a repetition of {count} members");
    };

    ensure!(
        error.kind() == ErrorKind::OutOfFuel,
        "compact should report OutOfFuel, but was {:?}",
        error.kind()
    );
    let message = normalize_fluent_isolates(&error.to_string());
    ensure!(
        message.contains("resource budget exhausted"),
        "the error must report the resource limit: {message}"
    );
    ensure!(
        message.contains("during collection"),
        "the error must name the collection stage: {message}"
    );
    Ok(())
}

/// A repetition exactly at the ceiling is supported.
#[test]
fn compact_accepts_a_repetition_exactly_at_the_per_call_limit() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let count = PER_CALL_LIMIT;
    let template = format!("{{{{ ([none] * {count}) | compact | length }}}}");
    let output = env
        .render_str(&template, context! {})
        .context("a repetition at the per-call ceiling must render")?;

    ensure!(
        output == "0",
        "every member of the all-blank repetition must be dropped, but the surviving length \
         was {output}"
    );
    Ok(())
}

/// An oversized source stops at the ceiling, whatever its members are.
///
/// The blank case is the discriminator for charging before the blank check: a
/// filter that charged only retained members would pull that source to
/// exhaustion without ever charging. The retained case shows that a source
/// whose members all survive still stops at the ceiling; the charge sits
/// before the append in the same iteration, so the retained vector cannot
/// outgrow the ceiling. That ordering is structural: a failed call discards
/// the vector, so no assertion can observe it independently of the pull
/// count.
///
/// The stage assertion belongs to the blank case because only that case proves
/// the charge happened before the member was classified; the retained case
/// shares the remaining expectations.
#[rstest]
#[case::blank(Value::from(""), true)]
#[case::retained(Value::from("kept"), false)]
fn compact_charges_every_member_before_it_acts(
    #[case] member: Value,
    #[case] checks_stage: bool,
) -> Result<()> {
    let env = fallible::stdlib_env()?;
    let (source, consumed) = counted_source(OVERSIZED_SOURCE, member);

    let error = compacted_length(&env, &source)
        .expect_err("an oversized source must exhaust the per-call ceiling");
    ensure!(
        error.kind() == ErrorKind::OutOfFuel,
        "compact should report OutOfFuel, but was {:?}",
        error.kind()
    );
    if checks_stage {
        ensure!(
            normalize_fluent_isolates(&error.to_string()).contains("during collection"),
            "the error must name the collection stage: {error}"
        );
    }
    ensure!(
        consumed.load(Ordering::SeqCst) == PER_CALL_LIMIT + 1,
        "the filter must stop after the pull that discovers exhaustion, but pulled {} members",
        consumed.load(Ordering::SeqCst)
    );
    Ok(())
}

/// A source below the ceiling is examined in full.
///
/// Every examined member is charged, so a successful call consumes exactly the
/// source's length and retains only its non-blank members.
#[test]
fn compact_examines_and_charges_every_member_of_a_mixed_source() -> Result<()> {
    const TOTAL: usize = 1_000;
    /// Half of [`TOTAL`], written out so the expectation needs no arithmetic.
    const RETAINED: usize = 500;
    let env = fallible::stdlib_env()?;
    let consumed = Arc::new(AtomicUsize::new(0));
    // The counter increments as each member is *yielded*, not while building
    // the fixture: an eager `collect` inside the factory would count every
    // member before `compact` pulled one, and the assertion below could not
    // then distinguish a filter that read the source from one that did not.
    let shared = Arc::clone(&consumed);
    let source = Value::make_iterable(move || {
        // A fresh handle per call: the factory is an `Fn`, so the shared count
        // cannot be moved into the iterator it returns.
        let counter = Arc::clone(&shared);
        // An explicit alternating flag rather than index arithmetic: the crate
        // denies `%` and `/` on integers, and the intent is "blank, kept,
        // blank, kept" rather than anything about divisibility.
        let mut is_blank = true;
        (0..TOTAL).map(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            let member = if is_blank {
                Value::from("")
            } else {
                Value::from("kept")
            };
            is_blank = !is_blank;
            member
        })
    });

    let length = compacted_length(&env, &source).context("a mixed source below the ceiling")?;

    ensure!(
        length == RETAINED,
        "compact must retain the non-blank half of a mixed source, but retained {length}"
    );
    ensure!(
        consumed.load(Ordering::SeqCst) == TOTAL,
        "compact must examine every member of a source below the ceiling, but examined {}",
        consumed.load(Ordering::SeqCst)
    );
    Ok(())
}

/// The counted fixture really is an iterable subject.
///
/// `compact` gates on `ValueKind::Seq` and `ValueKind::Iterable`, and the
/// counted tests above would fail for the wrong reason if the fixture were
/// rejected by that gate before the limit was consulted.
#[test]
fn counted_source_is_an_iterable_subject() {
    let (source, _consumed) = counted_source(4, Value::from(""));
    assert_eq!(
        source.kind(),
        ValueKind::Iterable,
        "the counted fixture must reach compact through the iterable arm"
    );
}

/// A repetition of an empty sequence is supported and yields nothing.
///
/// The count is deliberately small. `MiniJinja` scans the whole repetition
/// count inside one `next()` when the source is empty, and reports an
/// unchecked `len * n` size hint, so a huge count is an engine-level CPU
/// hazard that this filter's per-member charge cannot intercept. ADR-0050
/// Addendum H records that constraint.
#[test]
fn compact_accepts_a_small_empty_repetition() -> Result<()> {
    let env = fallible::stdlib_env()?;
    let output = env
        .render_str("{{ ([] * 5) | compact | length }}", context! {})
        .context("an empty repetition must compact to an empty sequence")?;
    ensure!(
        output == "0",
        "an empty repetition must yield an empty compacted sequence, but produced {output}"
    );
    Ok(())
}

/// A sliced subject is compacted in its sliced order, in either direction.
///
/// Distinct retained values make the assertions order-sensitive: identical
/// members would survive a reordering just as well. The positive direction is
/// a lazy `skip`; a very large start still costs the engine one scan inside
/// `next()`. The reverse direction materialises its source inside the iterator
/// factory that `try_iter()` invokes, before `compact` can charge a member.
/// ADR-0050 Addendum H records both upstream constraints.
#[rstest]
#[case::reverse("{{ (['a', 'b', 'c', ''])[::-1] | compact | join(',') }}", "c,b,a")]
#[case::positive("{{ (['', 'a', 'b', 'c'])[2:] | compact | join(',') }}", "b,c")]
fn compact_preserves_a_sliced_subjects_order(
    #[case] template: &str,
    #[case] expected: &str,
) -> Result<()> {
    let env = fallible::stdlib_env()?;
    let output = env
        .render_str(template, context! {})
        .context("a sliced subject must compact in sliced order")?;
    ensure!(
        output == expected,
        "compact must retain the sliced members in order, but rendered {output}"
    );
    Ok(())
}

/// A zero size hint does not hide an iterator's members.
///
/// `MiniJinja` computes a repetition's hint with unchecked `len * n`, so a
/// non-empty source can report `(0, Some(0))`. The fixture below deliberately
/// reports that hint while yielding one retained member, which is the defect a
/// shortcut on the hint would introduce. `compact` must look at the members,
/// not the hint.
#[test]
fn compact_retains_a_member_behind_a_zero_size_hint() -> Result<()> {
    struct LyingHint {
        emitted: bool,
    }

    impl Iterator for LyingHint {
        type Item = Value;

        fn next(&mut self) -> Option<Value> {
            if self.emitted {
                return None;
            }
            self.emitted = true;
            Some(Value::from("kept"))
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            // Deliberately under-reports: this models the engine's unchecked
            // arithmetic, not a correct iterator.
            (0, Some(0))
        }
    }

    let env = fallible::stdlib_env()?;
    let source = Value::make_iterable(|| LyingHint { emitted: false });
    let length = compacted_length(&env, &source)
        .context("a member behind a zero size hint must still be examined")?;

    ensure!(
        length == 1,
        "compact must retain the member despite the zero size hint, but retained {length}"
    );
    Ok(())
}
