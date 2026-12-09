//! Fast test for the retained-output truncation notice.
//!
//! The failure text is what a reader sees when the observed compile fails;
//! when the retained prefix dropped bytes, the notice must say so.

use std::sync::Mutex;

use anyhow::{Result, ensure};

use super::assemble::{RETAINED_BYTES, StreamCapture};
use super::config::lock;
use super::failure::failure_text;

#[test]
fn a_truncated_retained_prefix_is_announced() -> Result<()> {
    let stdout = Mutex::new(StreamCapture::new());
    let stderr = Mutex::new(StreamCapture::new());
    let oversized = vec![b'x'; RETAINED_BYTES.saturating_add(1)];
    lock(&stdout).absorb(&oversized, |_| {});

    let text = failure_text(&stdout, &stderr);

    ensure!(
        text.contains("retained output was truncated at its size cap"),
        "a truncated prefix must be announced, got {text:?}"
    );
    Ok(())
}
