//! Streams rendered template output through manifest-owned byte accounting.

use super::{ManifestBudget, ManifestBudgetExhaustion, ManifestBudgetKind, ManifestBudgetStage};
use std::{cell::Cell, io};

/// Write rendered bytes into a bounded value buffer.
pub(crate) struct CappedWriter<'a> {
    /// Shares aggregate accounting with the rest of the manifest parse.
    budget: &'a ManifestBudget,
    /// Holds only bytes accepted below both configured ceilings.
    output: Vec<u8>,
    /// Preserves the exact local exhaustion when `MiniJinja` maps I/O to `WriteFailure`.
    exhaustion: Cell<Option<ManifestBudgetExhaustion>>,
}

impl<'a> CappedWriter<'a> {
    /// Construct an empty bounded rendered-value buffer.
    pub(super) const fn new(budget: &'a ManifestBudget) -> Self {
        Self {
            budget,
            output: Vec::new(),
            exhaustion: Cell::new(None),
        }
    }

    /// Return the accepted bytes as UTF-8 after `MiniJinja` finishes rendering.
    pub(crate) fn into_string(self) -> Result<String, std::string::FromUtf8Error> {
        String::from_utf8(self.output)
    }

    /// Return the resource exhaustion captured by a failed write.
    pub(crate) const fn exhaustion(&self) -> Option<ManifestBudgetExhaustion> {
        self.exhaustion.get()
    }
}

impl io::Write for CappedWriter<'_> {
    /// Accept a whole `MiniJinja` write only when it fits all byte ceilings.
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // The accepted buffer length is the local ledger. A candidate does
        // not become visible until the shared charge has also succeeded.
        // A ceiling or length that `u64` cannot represent refuses the write.
        let ceiling = u64::try_from(self.budget.limits.rendered_value_bytes);
        let admitted = matches!(
            (u64::try_from(self.output.len()), ceiling),
            (Ok(total), Ok(limit)) if crate::stdlib::charge_bytes(total, bytes.len(), limit).is_ok()
        );
        if !admitted {
            self.exhaustion.set(Some(ManifestBudget::exhaustion(
                ManifestBudgetKind::ValueBytes,
                ManifestBudgetStage::Render,
                // Saturation only labels the diagnostic; nothing is admitted.
                ceiling.unwrap_or(u64::MAX),
            )));
            return Err(io::Error::other("manifest rendered value budget exhausted"));
        }
        if let Err(exhaustion) = self.budget.charge_rendered_bytes(bytes.len()) {
            self.exhaustion.set(Some(exhaustion));
            return Err(io::Error::other("manifest rendered byte budget exhausted"));
        }
        self.output.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    /// Flush the in-memory buffer without side effects.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Exercise compound admission through the writer interface.
    use super::*;
    use crate::manifest::ManifestBudgetLimits;
    use rstest::rstest;
    use std::io::Write;

    #[rstest]
    #[case::value(3, 4, ManifestBudgetKind::ValueBytes)]
    #[case::aggregate(4, 3, ManifestBudgetKind::RenderedBytes)]
    fn refusal_preserves_both_allowances(
        #[case] value: usize,
        #[case] aggregate: usize,
        #[case] kind: ManifestBudgetKind,
    ) {
        let budget = ManifestBudget::new(ManifestBudgetLimits {
            rendered_value_bytes: value,
            rendered_manifest_bytes: aggregate,
            ..ManifestBudgetLimits::default()
        })
        .expect("positive limits must validate");
        let mut writer = budget.capped_writer();
        writer.write_all(b"ab").expect("prefix fits both budgets");
        writer
            .write_all(b"cd")
            .expect_err("one limit must reject the chunk");
        assert_eq!(
            writer.exhaustion().map(|error| error.kind),
            Some(kind),
            "report the rejecting ledger"
        );
        writer
            .write_all(b"e")
            .expect("refusal must preserve the final byte");
        assert_eq!(
            writer.into_string().expect("ASCII is valid UTF-8"),
            "abe",
            "no refused bytes may be appended"
        );
    }
}
