//! Indexed shell-active matching across many candidate needles.
//!
//! A rule that searches one text for many candidates would rebuild the quote
//! mask once per candidate. This module builds it once and matches all
//! candidates in one pass, preserving the single-needle scanner's quoting and
//! word-boundary semantics.

use std::collections::{BTreeSet, HashSet};

use super::{Mask, is_word_bounded, is_word_byte, matches_with_mask};

/// A fixed set of needles indexed for repeated shell-aware matching.
///
/// Searching one text once per candidate needle rebuilds the quote mask for
/// every candidate, so a rule with many candidates pays their count times the
/// text length for every recipe. This index builds the mask once per text.
/// Needles made only of word bytes are found by tokenizing the text's
/// shell-active word runs and probing a hash set; a needle containing any
/// other byte falls back to an exact bounded search over the same mask.
///
/// [`Needles::find`] preserves [`super::find_words`]' semantics exactly: a
/// needle matches only when it occurs at a shell-active position and is
/// delimited by non-word bytes.
pub struct Needles<'a> {
    /// Needles whose bytes are all word bytes, matched by exact word token.
    plain: HashSet<&'a str>,
    /// Needles containing a byte outside the word alphabet, matched exactly.
    special: BTreeSet<&'a str>,
    /// Number of special needles, recorded so [`Self::cost`] stays `const`.
    ///
    /// Calling `BTreeSet::len` from a `const fn` needs a newer nightly than the
    /// one Whitaker's Dylint driver pins.
    special_count: usize,
}

impl<'a> Needles<'a> {
    /// Index `candidates` for repeated matching against shell text.
    #[must_use]
    pub fn new(candidates: impl IntoIterator<Item = &'a str>) -> Self {
        let mut plain = HashSet::new();
        let mut special = BTreeSet::new();
        for needle in candidates {
            if needle.is_empty() {
                continue;
            }
            if needle.bytes().all(is_word_byte) {
                plain.insert(needle);
            } else {
                special.insert(needle);
            }
        }
        let special_count = special.len();
        Self {
            plain,
            special,
            special_count,
        }
    }

    /// Report the scanning work one [`find`](Self::find) over `text` performs.
    ///
    /// A caller that bounds cumulative work charges this before scanning. The
    /// count is in text bytes examined: one pass builds the mask, one walks the
    /// active word runs, and each special needle searches the text once more.
    #[must_use]
    pub const fn cost(&self, text: &str) -> usize {
        text.len()
            .saturating_mul(2usize.saturating_add(self.special_count))
    }

    /// Add every indexed needle that occurs in `text` as a shell-active word.
    ///
    /// Empty text costs nothing to scan and can contain no word, so it is
    /// rejected before the special-needle pass. Without that guard a recipe
    /// with many empty command entries could visit every special needle for
    /// free.
    pub fn find(&self, text: &str, found: &mut BTreeSet<&'a str>) {
        if text.is_empty() {
            return;
        }
        let mask = Mask::new(text);
        found.extend(active_words(text, &mask).filter_map(|word| self.plain.get(word).copied()));
        found.extend(
            self.special
                .iter()
                .filter(|needle| occurs(text, needle, &mask))
                .copied(),
        );
    }
}

/// Report whether `needle` occurs in `text` as a shell-active, bounded word.
///
/// A needle longer than the text cannot occur, and skipping it avoids paying
/// the exact search's needle-setup work for candidates that cannot match. The
/// cumulative cost model charges only text bytes, so this keeps the charged
/// work a true upper bound on the work performed.
fn occurs(text: &str, needle: &str, mask: &Mask) -> bool {
    needle.len() <= text.len()
        && matches_with_mask(text, needle, mask)
            .any(|occurrence| is_word_bounded(text, occurrence.start, occurrence.len))
}

/// Yield the maximal runs of word bytes that begin at a shell-active byte.
///
/// A path made only of word bytes can only be word-bounded when it is exactly
/// one such run, and a quote, escape, or whitespace byte never appears inside
/// a run, so the run's first byte decides activity for the whole run.
fn active_words<'text>(
    text: &'text str,
    mask: &'text Mask,
) -> impl Iterator<Item = &'text str> + 'text {
    let bytes = text.as_bytes();
    let mut index = 0usize;
    std::iter::from_fn(move || {
        loop {
            while bytes.get(index).is_some_and(|byte| !is_word_byte(*byte)) {
                index += 1;
            }
            let start = index;
            while bytes.get(index).is_some_and(|byte| is_word_byte(*byte)) {
                index += 1;
            }
            if start == index {
                return None;
            }
            if mask.is_active(start) {
                // Word bytes are ASCII, so both ends of the run are character
                // boundaries even when the surrounding text is not ASCII.
                return text.get(start..index);
            }
        }
    })
}
