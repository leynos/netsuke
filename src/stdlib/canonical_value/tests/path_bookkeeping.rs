//! Bounded admission: the cost of tracking where admission currently is.
//!
//! The node and byte ceilings bound the value admission materializes, not the
//! bookkeeping it performs to report a refusal. This battery pins that
//! distinction: a wide collection beneath very long member names stays inside
//! every ceiling, so it must be admitted, and admitting it must cost work
//! proportional to its occurrences rather than to the ancestor bytes each
//! descendant could copy.
//!
//! A refusal is the one place the location is rendered, so the battery also
//! pins that a long name in the elided middle leaves the message and the
//! refusal precedence unchanged through `canonical_eq` and
//! `stable_deduplicate`.
//!
//! The cases drive the public surface, so they measure the traversal the
//! canonicalizer really runs rather than a stand-in for it.

use std::sync::atomic::Ordering;

use anyhow::{Result, ensure};
use minijinja::value::Value;
use rstest::rstest;

use super::*;

use super::{CountedSequence, counted_sequence, map_of, pair_map};

use crate::stdlib::canonical_value::path::take_step_clones;

/// Bytes of each member name in the wide-under-long-names fixture.
///
/// Four names this size charge exactly half the production byte ceiling, so the
/// fixture is admitted while every descendant's path carries megabytes of
/// ancestor names.
const PATH_NAME_BYTES: usize = 1 << 20;

/// Mappings stacked above the leaf sequence in the wide-under-long-names
/// fixture.
const PATH_LEVELS: usize = 4;

/// Items in the leaf sequence of the wide-under-long-names fixture.
///
/// Sized so the fixture clears the production node ceiling with a wide margin —
/// one root, four mapped occurrences, and this many items — while staying cheap
/// to build.
const PATH_LEAF_WIDTH: usize = 90_000;

/// Build a distinct member name of [`PATH_NAME_BYTES`] bytes for `level`.
///
/// The one-byte prefix keeps the four names distinct while the padding keeps
/// each level's byte charge identical, so no level is singled out by the
/// fixture.
fn long_member_name(level: usize) -> String {
    format!("{level}{}", "x".repeat(PATH_NAME_BYTES - 1))
}

/// Build a wide leaf sequence beneath [`PATH_LEVELS`] long-named mappings.
///
/// The counters record how many items admission pulled from the leaf and how
/// often it asked the leaf to enumerate, so a case can show that the work
/// tracks occurrences rather than the name bytes above them.
fn wide_leaf_under_long_names() -> (Value, CountedSequence) {
    let counted = counted_sequence(PATH_LEAF_WIDTH);
    let mut current = counted.value.clone();
    for level in 0..PATH_LEVELS {
        current = pair_map(
            vec![(Value::from(long_member_name(level)), current)],
            Some(1),
        );
    }
    (current, counted)
}

/// Admission's path bookkeeping does not copy ancestor names.
///
/// Traversal carries a borrowed chain, so extending a path for a child costs a
/// reference and an index or name reference however many bytes the ancestors'
/// names hold. Only a refusal collects the chain into a path. That temporary
/// path still borrows the member names, and the diagnostic owns the text
/// rendered from it. Extending an owned path per child instead would clone
/// every ancestor step once per descendant — four 1 MiB names above a
/// 90,000-item sequence — and the clone counter below is what makes that
/// difference observable rather than a matter of elapsed time.
///
/// The pull count is the second half of the claim. Work follows occurrences,
/// not name bytes, so the leaf is pulled once per item and never re-read.
#[rstest]
fn path_bookkeeping_does_not_copy_ancestor_names() -> Result<()> {
    let (
        value,
        CountedSequence {
            pulls,
            enumerations,
            ..
        },
    ) = wide_leaf_under_long_names();
    // Reset the thread's counter, so the measurement covers only this case.
    let _ = take_step_clones();
    let key = canonical_key(&value).expect("the fixture is inside every default ceiling");
    let clones = take_step_clones();
    ensure!(
        clones == 0,
        "admission must not clone path steps, got {clones} clones",
    );
    ensure!(
        key.as_bytes().len() > PATH_NAME_BYTES,
        "the key must carry the four member names, got {} bytes",
        key.as_bytes().len(),
    );
    let pulled = pulls.load(Ordering::SeqCst);
    ensure!(
        pulled == PATH_LEAF_WIDTH,
        "the leaf must be pulled once per item, got {pulled} pulls",
    );
    let calls = enumerations.load(Ordering::SeqCst);
    ensure!(
        calls == 1,
        "the leaf must be enumerated exactly once, got {calls} calls",
    );
    Ok(())
}

/// The text of a refusal nine edges down, whose middle three are elided.
const ELIDED_REFUSAL: &str = concat!(
    "value of kind `bytes` has no canonical JSON form at ",
    r#"["m8"]["m7"]["m6"] … (3 more) … ["m2"]["m1"]["m0"]"#,
);

/// Build a refused value whose elided middle edge carries a very long name.
///
/// The leaf sits nine edges down, one past the render limit, and the long name
/// is the fifth edge from either end, so rendering must omit it.
fn refused_beneath_an_elided_long_name() -> Value {
    (0..9).fold(Value::from_bytes(vec![1]), |inner, level| {
        let name = if level == 4 {
            long_member_name(level)
        } else {
            format!("m{level}")
        };
        map_of(vec![(name, inner)])
    })
}

/// A public operation reaching the long-named refusal past accepted input.
#[derive(Clone, Copy, Debug)]
enum RefusingOperation {
    /// `canonical_eq` with both operands refused; the left must be named.
    EqualityLeftFirst,
    /// `canonical_eq` with an accepted left operand.
    EqualityRight,
    /// `stable_deduplicate` after accepted inputs and before a later refusal.
    Deduplication,
}

/// Every public operation reports the elided location with the same text.
///
/// The other refused value in each case is `undefined` at the root, so an
/// operation that reported it instead would produce a different message.
#[rstest]
#[case::equality_left_first(RefusingOperation::EqualityLeftFirst)]
#[case::equality_right(RefusingOperation::EqualityRight)]
#[case::deduplication(RefusingOperation::Deduplication)]
fn an_elided_long_name_leaves_the_refusal_unchanged(
    #[case] operation: RefusingOperation,
) -> Result<()> {
    let refused = refused_beneath_an_elided_long_name();
    let accepted = Value::from("accepted");
    let refusal = match operation {
        RefusingOperation::EqualityLeftFirst => {
            canonical_eq(&refused, &Value::UNDEFINED).expect_err("both operands are refused")
        }
        RefusingOperation::EqualityRight => {
            canonical_eq(&accepted, &refused).expect_err("the right operand is refused")
        }
        RefusingOperation::Deduplication => {
            let inputs = [accepted.clone(), accepted, refused, Value::UNDEFINED];
            stable_deduplicate(&inputs).expect_err("the third input is refused")
        }
    };
    let rendered = refusal.to_string();
    ensure!(
        rendered == ELIDED_REFUSAL,
        "{operation:?} must report the elided location, got {rendered}",
    );
    Ok(())
}
