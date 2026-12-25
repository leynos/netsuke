//! Checked byte accounting for bounded readers.
//!
//! A bounded read charges each chunk to a running total before it appends or
//! writes anything, so a refused chunk leaves no accepted prefix of itself
//! behind. The charge is deliberately not saturating: an inclusive limit may
//! be [`u64::MAX`], where saturation cannot represent either an over-limit
//! total or the extra sentinel byte a caller might otherwise ask for. A sum
//! that overflows `u64` is therefore refused exactly like one that passes the
//! limit, because both prove the input is over any representable budget.
//!
//! The helper reads no environment, clock, or filesystem state. Consumers map
//! every refusal to their own localized limit diagnostic; the variants exist
//! so tests can distinguish the arithmetic that caused the refusal.

use bytebudget::ByteCount;

/// Why a byte charge was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ByteChargeError {
    /// Adding the chunk to the running total overflows `u64`, or the chunk
    /// length is itself unrepresentable as a `u64`.
    ///
    /// No supported target has a `usize` wider than `u64`, so the conversion
    /// case is unreachable in practice; a length that could not convert would
    /// still be above every representable limit, which is why it shares this
    /// variant instead of earning an unconstructed one.
    Overflow,
    /// The representable sum exceeds the inclusive limit.
    OverLimit,
}

/// Charge `chunk_len` bytes against `limit`, returning the new total.
///
/// The total is returned only when the chunk length converts to `u64`, the
/// checked sum does not overflow, and the sum does not exceed `limit`. Every
/// other outcome is a [`ByteChargeError`], and because this function is pure
/// the caller's running total is untouched on refusal.
///
/// # Errors
///
/// Returns [`ByteChargeError::Overflow`] when the checked sum overflows or
/// `chunk_len` cannot be converted, and [`ByteChargeError::OverLimit`] when
/// the sum exceeds `limit`.
pub(crate) fn charge_bytes(
    total: u64,
    chunk_len: usize,
    limit: u64,
) -> Result<u64, ByteChargeError> {
    let amount = ByteCount::try_from(chunk_len).map_err(|_| ByteChargeError::Overflow)?;
    let sum = ByteCount::new(total)
        .checked_add(amount)
        .ok_or(ByteChargeError::Overflow)?
        .get();
    if sum > limit {
        Err(ByteChargeError::OverLimit)
    } else {
        Ok(sum)
    }
}
