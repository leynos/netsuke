//! Byte-bounded in-memory buffering for rendered graph artefacts.
//!
//! The graph runner renders into memory before it publishes the artefact, and
//! the `--json` route embeds that artefact in a second in-memory document.
//! [`BoundedBuffer`] retains at most `limit` bytes and refuses the write that
//! would cross the ceiling, so the renderer stops at the boundary instead of
//! finishing work whose output can never be published. The runner reports the
//! typed overflow in preference to the I/O error the refusal surfaces as.

use std::io::{self, Write};

use thiserror::Error;

use crate::localization::{self, LocalizedMessage, keys};

/// In-memory writer that retains at most `limit` bytes.
#[derive(Debug)]
pub(crate) struct BoundedBuffer {
    /// Bytes retained so far, never longer than `limit`.
    bytes: Vec<u8>,
    /// Ceiling this buffer enforces.
    limit: usize,
    /// Whether a write attempted to exceed the ceiling.
    exceeded: bool,
    /// Lower bound on the bytes the refused stream would have produced.
    ///
    /// The buffer stops accepting writes at the ceiling, so the refused
    /// artefact's exact size is never known. The crossing write's length is
    /// counted fully, which makes this a lower bound rather than an exact
    /// total.
    required: usize,
}

impl BoundedBuffer {
    /// Create a buffer that retains at most `limit` bytes.
    #[must_use]
    pub(crate) const fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            exceeded: false,
            required: 0,
        }
    }

    /// Finish buffering, refusing output that exceeded the ceiling.
    ///
    /// A refusal reports the ceiling and a lower bound on the required bytes:
    /// the retained prefix plus the whole crossing write. Rendering stops at
    /// the ceiling, so the exact refused size is never known and must not be
    /// presented as one.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactBudgetError`] when more than the ceiling was written
    /// or the retained bytes are not valid UTF-8.
    pub(crate) fn into_string(self) -> Result<String, ArtifactBudgetError> {
        if self.exceeded {
            return Err(ArtifactBudgetError::exceeded(self.limit, self.required));
        }
        String::from_utf8(self.bytes).map_err(ArtifactBudgetError::from)
    }
}

impl Write for BoundedBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let remaining = self.limit.saturating_sub(self.bytes.len());
        if buf.len() > remaining {
            // Charge the prefix retained before this crossing write plus the
            // whole crossing write. Measuring the prefix after appending would
            // count the retained slice of `buf` twice.
            let retained_before = self.bytes.len();
            let head = buf.get(..remaining).unwrap_or(buf);
            self.bytes.extend_from_slice(head);
            if !self.exceeded {
                self.required = retained_before.saturating_add(buf.len());
            }
            self.exceeded = true;
            return Err(io::Error::other(
                "rendered graph artefact exceeds its byte budget",
            ));
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Refusal raised when a rendered graph artefact outgrows its byte ceiling.
#[derive(Debug, Error)]
pub(crate) enum ArtifactBudgetError {
    /// More bytes were written than the ceiling admits.
    #[error("{message}")]
    Exceeded {
        /// Localized diagnostic naming the ceiling and required lower bound.
        message: LocalizedMessage,
        /// Byte ceiling that was exceeded.
        limit: usize,
        /// Lower bound on the bytes the refused artefact needed: the retained
        /// prefix plus the whole crossing write. Not an exact total, because
        /// rendering stops at the ceiling.
        required: usize,
    },
    /// Retained bytes were not valid UTF-8.
    #[error("rendered graph artefact is not valid UTF-8")]
    NotUtf8 {
        /// The conversion failure.
        #[source]
        source: std::string::FromUtf8Error,
    },
}

impl ArtifactBudgetError {
    /// Build the localized refusal for an exceeded artefact ceiling.
    fn exceeded(limit: usize, required: usize) -> Self {
        Self::Exceeded {
            message: localization::message(keys::GRAPH_RENDER_BUDGET_EXCEEDED)
                .with_arg("required", required)
                .with_arg("limit", limit),
            limit,
            required,
        }
    }
}

impl From<std::string::FromUtf8Error> for ArtifactBudgetError {
    fn from(source: std::string::FromUtf8Error) -> Self {
        Self::NotUtf8 { source }
    }
}

#[cfg(test)]
mod tests {
    //! Boundary tests for the bounded artefact buffer.

    use std::io::Write;

    use anyhow::{Result, ensure};

    use super::BoundedBuffer;

    #[test]
    fn exact_limit_is_admitted() -> Result<()> {
        let mut buffer = BoundedBuffer::new(4);
        buffer.write_all(b"four")?;
        let text = buffer.into_string()?;
        ensure!(text == "four", "exact-limit output must survive: {text}");
        Ok(())
    }

    /// Return the `(limit, required)` fields of an exceeded-artefact refusal.
    fn refusal(error: &super::ArtifactBudgetError) -> (usize, usize) {
        match error {
            super::ArtifactBudgetError::Exceeded {
                limit, required, ..
            } => (*limit, *required),
            other @ super::ArtifactBudgetError::NotUtf8 { .. } => {
                panic!("the refusal must be a byte-budget overflow: {other}")
            }
        }
    }

    #[test]
    fn overflow_refuses_the_crossing_write() -> Result<()> {
        let mut buffer = BoundedBuffer::new(4);
        buffer.write_all(b"four")?;
        let write_error = buffer
            .write_all(b"more")
            .expect_err("the crossing write must be refused");
        ensure!(
            write_error.to_string().contains("byte budget"),
            "the I/O refusal must identify the budget: {write_error}"
        );
        let error = buffer
            .into_string()
            .expect_err("output past the ceiling must be refused");
        ensure!(
            refusal(&error) == (4, 8),
            "a four-byte prefix plus a four-byte write needs eight bytes: {error}"
        );
        Ok(())
    }

    #[test]
    fn a_crossing_write_into_an_empty_buffer_reports_its_own_length() -> Result<()> {
        let mut buffer = BoundedBuffer::new(4);
        buffer
            .write_all(b"abcdef")
            .expect_err("a write past the ceiling must be refused");
        let error = buffer
            .into_string()
            .expect_err("the retained prefix must not be published");
        ensure!(
            refusal(&error) == (4, 6),
            "a six-byte write into an empty four-byte buffer needs six bytes, not ten: {error}"
        );
        Ok(())
    }

    #[test]
    fn a_write_larger_than_the_limit_retains_only_the_prefix() -> Result<()> {
        let mut buffer = BoundedBuffer::new(2);
        buffer
            .write_all(b"abcdef")
            .expect_err("a write past the ceiling must be refused");
        ensure!(
            buffer.bytes.as_slice() == b"ab",
            "the buffer must retain only the prefix before the ceiling"
        );
        let error = buffer
            .into_string()
            .expect_err("the retained prefix must not be published");
        ensure!(
            refusal(&error) == (2, 6),
            "a six-byte write against a two-byte limit needs six bytes: {error}"
        );
        Ok(())
    }

    #[test]
    fn later_writes_do_not_raise_the_reported_lower_bound() -> Result<()> {
        let mut buffer = BoundedBuffer::new(2);
        buffer
            .write_all(b"abc")
            .expect_err("the crossing write must be refused");
        buffer
            .write_all(b"unbounded tail")
            .expect_err("every write after the crossing must also be refused");
        let error = buffer
            .into_string()
            .expect_err("the retained prefix must not be published");
        ensure!(
            refusal(&error) == (2, 3),
            "the first crossing write fixes the required lower bound: {error}"
        );
        Ok(())
    }
}

#[cfg(test)]
mod error_tests {
    //! Non-UTF-8 refusal coverage for the bounded buffer.

    use std::io::Write as _;

    use super::{ArtifactBudgetError, BoundedBuffer};

    #[test]
    fn invalid_utf8_is_reported_as_a_not_utf8_refusal() {
        let mut buffer = BoundedBuffer::new(8);
        buffer
            .write_all(b"\xff")
            .expect("the single byte is within the ceiling");
        let error = buffer
            .into_string()
            .expect_err("invalid UTF-8 must be refused");
        assert!(
            matches!(error, ArtifactBudgetError::NotUtf8 { .. }),
            "invalid UTF-8 must report the NotUtf8 refusal: {error}"
        );
    }
}
