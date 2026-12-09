//! HTML escaping helpers shared by the SVG, outline, and `<noscript>` writers.

use std::io::{self, Write};

/// Escape `input` for HTML, escaping double-quote and single-quote characters
/// as HTML entities when `attr` is `true`.
fn escape_html(input: &str, attr: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            '\'' if attr => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Escape `input` for HTML text content.
pub(super) fn escape_text(input: &str) -> String {
    escape_html(input, false)
}

/// Escape `input` for a double-quoted HTML attribute value.
pub(super) fn escape_attr(input: &str) -> String {
    escape_html(input, true)
}

/// Writer that HTML-escapes text content as it forwards it to `inner`.
///
/// Streaming the `<noscript>` DOT through this writer keeps the intermediate
/// allocation to one write chunk instead of a complete DOT copy and its
/// escaped form.
pub(super) struct EscapeTextWriter<'a> {
    /// Destination receiving the escaped bytes.
    inner: &'a mut dyn Write,
}

impl<'a> EscapeTextWriter<'a> {
    /// Wrap `inner` in a streaming HTML text escaper.
    pub(super) fn new(inner: &'a mut dyn Write) -> Self {
        Self { inner }
    }
}

impl Write for EscapeTextWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut start = 0;
        for (index, &byte) in buf.iter().enumerate() {
            let replacement: &[u8] = match byte {
                b'&' => b"&amp;",
                b'<' => b"&lt;",
                b'>' => b"&gt;",
                _ => continue,
            };
            self.inner.write_all(buf.get(start..index).unwrap_or(&[]))?;
            self.inner.write_all(replacement)?;
            start = index + 1;
        }
        self.inner.write_all(buf.get(start..).unwrap_or(&[]))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for streaming HTML text escaping.

    use std::io::Write as _;

    use super::EscapeTextWriter;

    #[test]
    fn streaming_writer_escapes_specials_across_chunks() {
        let mut out = Vec::new();
        {
            let mut writer = EscapeTextWriter::new(&mut out);
            writer
                .write_all(b"a<b")
                .expect("first chunk must be written");
            writer
                .write_all(b"&c>d")
                .expect("second chunk must be written");
        }
        assert_eq!(
            out.as_slice(),
            b"a&lt;b&amp;c&gt;d".as_slice(),
            "streaming escape must match text escaping"
        );
    }
}
