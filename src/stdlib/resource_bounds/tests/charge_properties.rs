//! Generated cases for the checked byte-charge contract.
//!
//! `charge_bytes` is arithmetic over the whole `u64` range, so a table of
//! witnesses cannot by itself show that refusal happens exactly when the sum
//! leaves the representable-and-admitted space. The law below compares every
//! generated case with an independent `u128` oracle, weights the strategy
//! towards the maximum and zero boundaries a random draw would almost never
//! reach, and repeats each call so a stateful implementation would show. A
//! seed-pinned tripwire then proves the strategy reaches all three outcomes
//! rather than only the admitted one.

use std::cell::Cell;

use anyhow::{Result, anyhow, ensure};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};

use super::super::bytes::ByteChargeError;
use super::super::charge_bytes;

/// Cases the arithmetic law runs.
const PROPERTY_CASES: u32 = 256;

/// Cases the outcome tripwire runs.
///
/// Higher than [`PROPERTY_CASES`] because the sample is fixed: a class that
/// survives in the strategy but becomes rare must still show up, and there is
/// no later run to catch what this sample misses.
const COVERAGE_CASES: u32 = 512;

/// Seed for the outcome tripwire.
///
/// Arbitrary and free to change; it is fixed so the same sample is judged on
/// every run. Its one obligation is to reach all three outcomes, which the
/// tripwire checks.
const COVERAGE_SEED: u64 = 0x1216;

/// A `u64` weighted towards the states saturation cannot express.
fn boundary_u64_strategy() -> impl Strategy<Value = u64> {
    prop_oneof![
        4 => any::<u64>(),
        1 => Just(0u64),
        1 => Just(u64::MAX - 1),
        1 => Just(u64::MAX),
    ]
}

/// A chunk length weighted towards the empty and widest chunks.
fn chunk_strategy() -> impl Strategy<Value = usize> {
    prop_oneof![
        4 => any::<usize>(),
        1 => Just(0usize),
        1 => Just(1usize),
        1 => Just(usize::MAX),
    ]
}

/// Any three-value charge request.
fn request_strategy() -> impl Strategy<Value = (u64, usize, u64)> {
    (
        boundary_u64_strategy(),
        chunk_strategy(),
        boundary_u64_strategy(),
    )
}

/// The outcome class a charge produced.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Outcome {
    /// The sum fits `u64` and stays within the limit.
    Admitted,
    /// The sum fits `u64` but exceeds the limit.
    Exceeded,
    /// The sum does not fit `u64`.
    Overflow,
}

impl Outcome {
    /// The whole outcome set, in reporting order.
    const ALL: [Self; 3] = [Self::Admitted, Self::Exceeded, Self::Overflow];

    /// Classify one charge result.
    const fn of(result: Result<u64, ByteChargeError>) -> Self {
        match result {
            Ok(_) => Self::Admitted,
            Err(ByteChargeError::OverLimit) => Self::Exceeded,
            Err(ByteChargeError::Overflow) => Self::Overflow,
        }
    }

    /// The one-bit mask that records this outcome in a set.
    const fn bit(self) -> u8 {
        match self {
            Self::Admitted => 0b001,
            Self::Exceeded => 0b010,
            Self::Overflow => 0b100,
        }
    }
}

/// The charge that independent `u128` arithmetic says must happen.
///
/// The final conversion only fails when the sum is above `u64::MAX`, which the
/// branch before it already classifies as overflow, so a conversion failure is
/// reported as the same refusal rather than as a third state.
fn oracle(total: u64, chunk_len: usize, limit: u64) -> Result<u64, ByteChargeError> {
    let sum = u128::from(total) + u128::from(chunk_len);
    if sum > u128::from(u64::MAX) {
        return Err(ByteChargeError::Overflow);
    }
    if sum > u128::from(limit) {
        return Err(ByteChargeError::OverLimit);
    }
    u64::try_from(sum).map_err(|_| ByteChargeError::Overflow)
}

/// Property: the kernel equals the `u128` oracle and is a function of its input.
#[test]
fn charge_bytes_matches_the_arithmetic_oracle() -> Result<()> {
    let mut runner = TestRunner::new(Config {
        cases: PROPERTY_CASES,
        ..Config::default()
    });
    runner
        .run(&request_strategy(), |(total, chunk_len, limit)| {
            let produced = charge_bytes(total, chunk_len, limit);
            prop_assert_eq!(
                produced,
                oracle(total, chunk_len, limit),
                "charging {} bytes to {} under a limit of {} must match the u128 oracle",
                chunk_len,
                total,
                limit,
            );
            prop_assert_eq!(
                charge_bytes(total, chunk_len, limit),
                produced,
                "a repeated charge must answer the same"
            );
            if let Ok(next) = produced {
                prop_assert!(
                    next >= total,
                    "an admitted charge must not shrink the total: {} then {}",
                    total,
                    next,
                );
                prop_assert!(
                    next <= limit,
                    "an admitted charge must stay within the limit: {} > {}",
                    next,
                    limit,
                );
                prop_assert_eq!(
                    u128::from(next),
                    u128::from(total) + u128::from(chunk_len),
                    "an admitted charge must add exactly the chunk"
                );
            }
            Ok(())
        })
        .map_err(|error| anyhow!("{error}"))?;
    Ok(())
}

/// Tripwire: the strategy reaches every outcome, not only the admitted one.
#[test]
fn charge_strategy_reaches_every_outcome() -> Result<()> {
    let mut runner = TestRunner::new(Config {
        cases: COVERAGE_CASES,
        rng_seed: RngSeed::Fixed(COVERAGE_SEED),
        ..Config::default()
    });
    let seen = Cell::new(0u8);
    runner
        .run(&request_strategy(), |(total, chunk_len, limit)| {
            let produced = charge_bytes(total, chunk_len, limit);
            prop_assert_eq!(
                produced,
                oracle(total, chunk_len, limit),
                "coverage is only coverage of a correct kernel"
            );
            seen.set(seen.get() | Outcome::of(produced).bit());
            Ok(())
        })
        .map_err(|error| anyhow!("{error}"))?;
    let mask = seen.get();
    for outcome in Outcome::ALL {
        ensure!(
            (mask & outcome.bit()) != 0,
            "the charge strategy must reach the {outcome:?} outcome; seen mask: {mask:#05b}"
        );
    }
    Ok(())
}
