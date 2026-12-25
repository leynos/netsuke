//! Named witnesses for the checked byte-charge contract.
//!
//! The cases pin the inclusive boundary, the two maximum-value states that
//! saturation cannot express, and the rule that an overflowing sum is refused
//! exactly like one that passes the limit. No case allocates or iterates in
//! proportion to the values it uses.

use proptest::prelude::*;
use rstest::rstest;

use super::super::bytes::ByteChargeError;
use super::super::charge_bytes;

#[rstest]
#[case::zero_length(3, 0, 5, Ok(3))]
#[case::empty_input_at_limit_zero(0, 0, 0, Ok(0))]
#[case::below_limit(0, 4, 5, Ok(4))]
#[case::exact_limit(3, 2, 5, Ok(5))]
#[case::one_over(5, 1, 5, Err(ByteChargeError::OverLimit))]
#[case::zero_over_an_over_limit_total(6, 0, 5, Err(ByteChargeError::OverLimit))]
#[case::maximum_minus_one_plus_one(u64::MAX - 1, 1, u64::MAX, Ok(u64::MAX))]
#[case::maximum_plus_zero(u64::MAX, 0, u64::MAX, Ok(u64::MAX))]
#[case::maximum_plus_one_overflows(u64::MAX, 1, u64::MAX, Err(ByteChargeError::Overflow))]
#[case::maximum_minus_one_plus_two_overflows(
    u64::MAX - 1,
    2,
    u64::MAX,
    Err(ByteChargeError::Overflow)
)]
fn charge_bytes_holds_the_inclusive_contract(
    #[case] total: u64,
    #[case] chunk_len: usize,
    #[case] limit: u64,
    #[case] expected: Result<u64, ByteChargeError>,
) {
    assert_eq!(
        charge_bytes(total, chunk_len, limit),
        expected,
        "charging {chunk_len} bytes to {total} under a limit of {limit} must produce {expected:?}",
    );
}

/// Generate a total and limit that are often within a few bytes of each other.
fn totals_and_limits() -> impl Strategy<Value = (u64, u64)> {
    prop_oneof![
        any::<(u64, u64)>(),
        (any::<u64>(), 0_u64..8).prop_map(|(limit, gap)| (limit.saturating_sub(gap), limit)),
        (0_u64..8).prop_map(|gap| (u64::MAX - gap, u64::MAX)),
    ]
}

proptest! {
    /// Compare each charge with the same sum taken in `u128`, which cannot
    /// overflow for these operands.
    #[test]
    fn charge_bytes_matches_unbounded_addition(
        (total, limit) in totals_and_limits(),
        chunk_len in prop_oneof![0_usize..16, any::<usize>()],
    ) {
        let chunk = u128::try_from(chunk_len).expect("usize fits in u128");
        let sum = u128::from(total) + chunk;
        let expected = match u64::try_from(sum) {
            Err(_) => Err(ByteChargeError::Overflow),
            Ok(charged) if charged > limit => Err(ByteChargeError::OverLimit),
            Ok(charged) => Ok(charged),
        };
        prop_assert_eq!(
            charge_bytes(total, chunk_len, limit),
            expected,
            "charge {} bytes to {} under a limit of {}", chunk_len, total, limit
        );
    }
}
