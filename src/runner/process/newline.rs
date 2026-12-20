//! Split newly arrived process bytes without retaining any stream state.

/// Yield newline-terminated slices and any final fragment of this read.
///
/// For example, `segments(b"a\nb")` yields `b"a\n"` followed by `b"b"`.
/// The caller owns incomplete lines and its protocol's overflow policy.
pub(super) fn segments(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn({
        let mut remaining = bytes;
        move || {
            if remaining.is_empty() {
                return None;
            }
            let length =
                memchr::memchr(b'\n', remaining).map_or(remaining.len(), |index| index + 1);
            let (segment, tail) = remaining.split_at(length);
            remaining = tail;
            Some(segment)
        }
    })
}

#[cfg(test)]
mod tests {
    //! Check that every returned span consumes new bytes exactly once.

    use super::segments;
    use rstest::rstest;

    #[rstest]
    #[case(b"x", 1)]
    #[case(b"\n", 8192)]
    #[case(b"x\n", 8192)]
    fn scans_disjoint_spans(#[case] pattern: &[u8], #[case] expected: usize) {
        let bytes = pattern.repeat(8192);
        let mut consumed = 0;
        let mut calls = 0;
        for span in segments(&bytes) {
            assert_eq!(
                span.as_ptr(),
                bytes.split_at(consumed).1.as_ptr(),
                "span must start at the next byte"
            );
            consumed += span.len();
            calls += 1;
        }
        assert_eq!(
            consumed,
            bytes.len(),
            "the scan should cover the read exactly"
        );
        assert_eq!(calls, expected, "each line or fragment needs one search");
    }
}
