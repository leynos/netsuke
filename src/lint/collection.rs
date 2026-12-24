//! Account for raw findings before suppression, sorting or report truncation.

use super::finding::{Finding, Location};
use bytebudget::{ByteBudget, ByteCount};

/// Maximum raw findings from all stages and directive passes together.
const FINDINGS: usize = 65_536;
/// Maximum logical UTF-8 bytes in messages and detached locations.
const TEXT_BYTES: u64 = 16 * 1024 * 1024;

/// A checked run cannot supply a complete report.
pub(crate) enum Failure {
    /// Indexing could not recover the manifest's source spans.
    Parse(super::ParseFailure),
    /// A raw finding exceeded the collection allowance.
    Limit(Refusal),
}

/// The first collection ceiling exceeded by the command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    /// The next finding would exceed the count ceiling.
    Count,
    /// The next finding would exceed the logical text ceiling.
    Text,
}

impl Refusal {
    /// Return the fixed diagnostic stage and inclusive limit.
    pub(crate) const fn diagnostic(self) -> (&'static str, u64) {
        match self {
            Self::Count => ("lint-findings", FINDINGS as u64),
            Self::Text => ("lint-finding-bytes", TEXT_BYTES),
        }
    }
}

/// Share one allowance across the entire command, including suppressed findings.
pub(crate) struct Budget {
    /// Number of findings still admissible across all stages.
    remaining: usize,
    /// Shared allowance for message and location text.
    text: ByteBudget,
    /// Preserve the first refusal for the command diagnostic.
    refusal: Option<Refusal>,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            remaining: FINDINGS,
            text: ByteBudget::new(ByteCount::new(TEXT_BYTES)),
            refusal: None,
        }
    }
}

impl Budget {
    /// Build an allowance small enough for a fixture to exhaust.
    #[cfg(test)]
    pub(super) const fn with_limits(findings: usize, text_bytes: u64) -> Self {
        Self {
            remaining: findings,
            text: ByteBudget::new(ByteCount::new(text_bytes)),
            refusal: None,
        }
    }

    /// Return the first refusal so the caller can discard incomplete results.
    pub(crate) const fn refusal(&self) -> Option<Refusal> {
        self.refusal
    }

    /// Charge both counters together and latch the first failure.
    pub(super) fn admit(&mut self, finding: &Finding) -> bool {
        if self.refusal.is_some() {
            return false;
        }
        let symbol = match &finding.location {
            Location::Symbol(name) => name.len(),
            Location::Span(_) | Location::Global(_) => 0,
        };
        if let Err(reason) = self.charge(finding.message.len(), symbol) {
            self.refusal = Some(reason);
            return false;
        }
        true
    }

    /// Reserve the text only after the count check succeeds.
    ///
    /// # Errors
    ///
    /// Reject either overflow without changing either allowance.
    fn charge(&mut self, message: usize, symbol: usize) -> Result<(), Refusal> {
        let next = self.remaining.checked_sub(1).ok_or(Refusal::Count)?;
        let bytes = message
            .checked_add(symbol)
            .and_then(|len| ByteCount::try_from(len).ok())
            .ok_or(Refusal::Text)?;
        self.text.try_reserve(bytes).map_err(|_| Refusal::Text)?;
        self.remaining = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Check inclusive limits and transactional refusal.
    use super::*;

    #[test]
    fn refusal_does_not_spend_the_other_allowance() {
        let mut budget = Budget {
            remaining: 1,
            text: ByteBudget::new(ByteCount::new(4)),
            refusal: None,
        };
        assert_eq!(
            budget.charge(usize::MAX, 1),
            Err(Refusal::Text),
            "overflow must fail"
        );
        assert_eq!(budget.charge(4, 1), Err(Refusal::Text), "symbols count too");
        budget
            .charge(3, 1)
            .expect("the exact allowance must remain");
        assert_eq!(
            budget.charge(0, 0),
            Err(Refusal::Count),
            "empty messages consume a slot"
        );
    }
}
