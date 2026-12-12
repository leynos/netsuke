//! A refinement proof for trusted search-path admission.
//!
//! Admission partitions a trusted `PATH` component sequence into the admissible
//! subsequence, in order, and the inadmissible indexes, ascending. The contract
//! is stated over whole sequences without a traversal; the scan models restate
//! production's left-to-right classification, and the lemmas prove the scan
//! meets the contract at every length.
//!
//! The classifier is a `spec_fn` parameter, so the statements do not depend on
//! what admission accepts: the production predicate is pinned by the production
//! tests instead. A `spec_fn` argument is a closure value, not a named
//! `spec fn` item.
//!
//! No `assume`, `admit`, external body, or axiom beyond `vstd`'s own appears.

use vstd::prelude::*;

verus! {

pub type Component = Seq<u8>;

pub open spec fn kept_prefix(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    processed: int,
) -> Seq<int>
    decreases processed,
{
    if processed <= 0 {
        Seq::empty()
    } else if ok(components[processed - 1]) {
        kept_prefix(components, ok, processed - 1).push(processed - 1)
    } else {
        kept_prefix(components, ok, processed - 1)
    }
}

pub open spec fn kept_of(components: Seq<Component>, ok: spec_fn(Component) -> bool) -> Seq<int> {
    kept_prefix(components, ok, components.len() as int)
}

pub open spec fn strictly_ascending(indexes: Seq<int>) -> bool {
    forall |i: int, j: int| 0 <= i < j < indexes.len() ==> indexes[i] < indexes[j]
}

pub open spec fn kept_ok(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    kept: Seq<int>,
) -> bool {
    &&& strictly_ascending(kept)
    &&& forall |i: int| 0 <= i < kept.len()
            ==> 0 <= kept[i] < components.len() && ok(#[trigger] components[kept[i]])
    &&& forall |x: int| 0 <= x < components.len() && ok(#[trigger] components[x])
            ==> kept.contains(x)
}
pub open spec fn skipped_prefix(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    processed: int,
) -> Seq<int>
    decreases processed,
{
    if processed <= 0 {
        Seq::empty()
    } else if ok(components[processed - 1]) {
        skipped_prefix(components, ok, processed - 1)
    } else {
        skipped_prefix(components, ok, processed - 1).push(processed - 1)
    }
}

pub open spec fn skipped_of(components: Seq<Component>, ok: spec_fn(Component) -> bool) -> Seq<int> {
    skipped_prefix(components, ok, components.len() as int)
}

pub open spec fn skipped_ok(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    skipped: Seq<int>,
) -> bool {
    &&& strictly_ascending(skipped)
    &&& forall |i: int| 0 <= i < skipped.len()
            ==> 0 <= skipped[i] < components.len() && !ok(#[trigger] components[skipped[i]])
    &&& forall |x: int| 0 <= x < components.len() && !ok(#[trigger] components[x])
            ==> skipped.contains(x)
}

pub proof fn kept_prefix_bounds(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    processed: int,
)
    requires 0 <= processed <= components.len(),
    ensures
        strictly_ascending(kept_prefix(components, ok, processed)),
        forall |i: int| 0 <= i < kept_prefix(components, ok, processed).len()
            ==> 0 <= #[trigger] kept_prefix(components, ok, processed)[i] < processed,
    decreases processed,
{
    if processed > 0 {
        kept_prefix_bounds(components, ok, processed - 1);
        if ok(components[processed - 1]) {
            let previous = kept_prefix(components, ok, processed - 1);
            let next = previous.push(processed - 1);
            assert(strictly_ascending(next)) by {
                assert forall |i: int, j: int| 0 <= i < j < next.len()
                    implies next[i] < next[j] by {
                    if j < previous.len() {
                    } else {
                        assert(next[j] == processed - 1);
                        assert(next[i] == previous[i]);
                    }
                }
            }
        }
    }
}

pub proof fn skipped_prefix_bounds(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    processed: int,
)
    requires 0 <= processed <= components.len(),
    ensures
        strictly_ascending(skipped_prefix(components, ok, processed)),
        forall |i: int| 0 <= i < skipped_prefix(components, ok, processed).len()
            ==> 0 <= #[trigger] skipped_prefix(components, ok, processed)[i] < processed,
    decreases processed,
{
    if processed > 0 {
        skipped_prefix_bounds(components, ok, processed - 1);
        if !ok(components[processed - 1]) {
            let previous = skipped_prefix(components, ok, processed - 1);
            let next = previous.push(processed - 1);
            assert(strictly_ascending(next)) by {
                assert forall |i: int, j: int| 0 <= i < j < next.len()
                    implies next[i] < next[j] by {
                    if j < previous.len() {
                    } else {
                        assert(next[j] == processed - 1);
                        assert(next[i] == previous[i]);
                    }
                }
            }
        }
    }
}

pub proof fn kept_prefix_complete(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    processed: int,
)
    requires 0 <= processed <= components.len(),
    ensures
        forall |i: int| 0 <= i < kept_prefix(components, ok, processed).len()
            ==> ok(#[trigger] components[kept_prefix(components, ok, processed)[i]]),
        forall |x: int| 0 <= x < processed && ok(#[trigger] components[x])
            ==> kept_prefix(components, ok, processed).contains(x),
    decreases processed,
{
    if processed > 0 {
        broadcast use vstd::seq_lib::lemma_seq_contains_after_push;
        kept_prefix_complete(components, ok, processed - 1);
        if ok(components[processed - 1]) {
            let previous = kept_prefix(components, ok, processed - 1);
            let next = previous.push(processed - 1);
            assert forall |i: int| 0 <= i < next.len()
                implies ok(#[trigger] components[next[i]]) by {
                if i < previous.len() {
                } else {
                    assert(next[i] == processed - 1);
                }
            }
            assert forall |x: int| 0 <= x < processed && ok(#[trigger] components[x])
                implies next.contains(x) by {
            }
        } else {
            let next = kept_prefix(components, ok, processed - 1);
            assert forall |x: int| 0 <= x < processed && ok(#[trigger] components[x])
                implies next.contains(x) by {
                assert(x != processed - 1);
            }
        }
    }
}

pub proof fn skipped_prefix_complete(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    processed: int,
)
    requires 0 <= processed <= components.len(),
    ensures
        forall |i: int| 0 <= i < skipped_prefix(components, ok, processed).len()
            ==> !ok(#[trigger] components[skipped_prefix(components, ok, processed)[i]]),
        forall |x: int| 0 <= x < processed && !ok(#[trigger] components[x])
            ==> skipped_prefix(components, ok, processed).contains(x),
    decreases processed,
{
    if processed > 0 {
        broadcast use vstd::seq_lib::lemma_seq_contains_after_push;
        skipped_prefix_complete(components, ok, processed - 1);
        if ok(components[processed - 1]) {
            let next = skipped_prefix(components, ok, processed - 1);
            assert forall |x: int| 0 <= x < processed && !ok(#[trigger] components[x])
                implies next.contains(x) by {
                assert(x != processed - 1);
            }
        } else {
            let previous = skipped_prefix(components, ok, processed - 1);
            let next = previous.push(processed - 1);
            assert forall |i: int| 0 <= i < next.len()
                implies !ok(#[trigger] components[next[i]]) by {
                if i < previous.len() {
                } else {
                    assert(next[i] == processed - 1);
                }
            }
            assert forall |x: int| 0 <= x < processed && !ok(#[trigger] components[x])
                implies next.contains(x) by {
            }
        }
    }
}

/// Admission partitions every component sequence (`L-ADMIT-FILTER`).
pub proof fn admission_partitions(components: Seq<Component>, ok: spec_fn(Component) -> bool)
    ensures
        kept_ok(components, ok, kept_of(components, ok)),
        skipped_ok(components, ok, skipped_of(components, ok)),
{
    kept_prefix_bounds(components, ok, components.len() as int);
    kept_prefix_complete(components, ok, components.len() as int);
    skipped_prefix_bounds(components, ok, components.len() as int);
    skipped_prefix_complete(components, ok, components.len() as int);
}

} // verus!
