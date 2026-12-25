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
            let length = line_end(remaining).unwrap_or(remaining.len());
            let (segment, tail) = remaining.split_at(length);
            remaining = tail;
            Some(segment)
        }
    })
}

/// Return the length of the first newline-terminated slice in `bytes`.
///
/// This is the only delimiter search behind [`segments`], so test builds can
/// account for every byte it examines: through the match, or the whole of
/// `bytes` when there is none.
fn line_end(bytes: &[u8]) -> Option<usize> {
    let end = memchr::memchr(b'\n', bytes).map(|index| index + 1);
    #[cfg(test)]
    scan_work::record(end.unwrap_or(bytes.len()));
    end
}

#[cfg(test)]
mod scan_work;
#[cfg(test)]
mod tests;
