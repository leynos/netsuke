//! Named witnesses for the checked byte-charge contract.
//!
//! The cases pin the inclusive boundary, the two maximum-value states that
//! saturation cannot express, and the rule that an overflowing sum is refused
//! exactly like one that passes the limit. No case allocates or iterates in
//! proportion to the values it uses.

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
