//! Quote-aware scanning of authored shell text.
//!
//! Lint rules must not fire on a construct that appears inside a shell quote,
//! where it is ordinary text rather than syntax. The scanner tracks the three
//! states that matter — outside quotes, inside single quotes, inside double
//! quotes — and reports only the positions that are shell-active. It also
//! skips Jinja delimiters, so a `|` inside `{{ items | join(' ') }}` is a
//! template filter rather than a pipeline.

use std::collections::{BTreeSet, HashSet};

/// One shell-active occurrence of a scanned pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    /// Byte offset of the occurrence within the scanned text.
    pub start: usize,
    /// Length of the occurrence in bytes.
    pub len: usize,
}

impl Match {
    /// Build a match at `start` spanning `len` bytes.
    #[must_use]
    pub const fn new(start: usize, len: usize) -> Self {
        Self { start, len }
    }
}

/// Quote state while walking shell text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    /// Outside any quote.
    None,
    /// Inside a single-quoted string, where nothing is special.
    Single,
    /// Inside a double-quoted string, where a backslash still escapes.
    Double,
}

/// Which byte positions of a scanned text are shell-active.
///
/// The mask is the shared primitive: every scan below filters candidate
/// positions through it rather than re-implementing quote tracking.
#[derive(Debug, Clone)]
pub struct Mask {
    /// One flag per byte of the scanned text.
    active: Vec<bool>,
}

impl Mask {
    /// Build the mask for `text`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut state = Scan::new(text.len());
        let mut characters = text.char_indices().peekable();
        while let Some((index, character)) = characters.next() {
            let follower = characters.peek().map(|(_, next)| *next);
            if state.step(index, character, follower) {
                characters.next();
            }
        }
        Self {
            active: state.active,
        }
    }

    /// Report whether the byte at `offset` is shell-active.
    #[must_use]
    pub fn is_active(&self, offset: usize) -> bool {
        self.active.get(offset).copied().unwrap_or_default()
    }
}

/// Mutable state of one mask-building pass.
struct Scan {
    /// One flag per byte, filled in as the pass proceeds.
    active: Vec<bool>,
    /// The current quote state.
    quote: Quote,
    /// Whether the pass is inside a Jinja delimiter pair.
    in_jinja: bool,
    /// Whether the pass is inside a shell comment.
    in_comment: bool,
    /// Whether the previous character was whitespace or the text began.
    after_space: bool,
}

impl Scan {
    /// Start a pass over a text of `len` bytes.
    fn new(len: usize) -> Self {
        Self {
            active: vec![false; len],
            quote: Quote::None,
            in_jinja: false,
            in_comment: false,
            after_space: true,
        }
    }

    /// Consume one character, reporting whether the next one is also consumed.
    fn step(&mut self, index: usize, character: char, follower: Option<char>) -> bool {
        if self.in_comment {
            self.in_comment = character != '\n';
            self.after_space = true;
            return false;
        }
        if self.in_jinja {
            self.in_jinja = !closes_jinja(character, follower);
            return !self.in_jinja;
        }
        if self.quote == Quote::None && opens_jinja(character, follower) {
            self.in_jinja = true;
            return true;
        }
        if self.is_escape(character) {
            self.after_space = false;
            return true;
        }
        if self.opens_comment(character) {
            self.in_comment = true;
            return false;
        }
        self.update_quote(character);
        self.mark(index);
        self.after_space = character.is_whitespace();
        false
    }

    /// Report whether `character` opens a shell comment.
    ///
    /// A `#` only starts a comment at the beginning of a word, so `a#b` stays
    /// ordinary text. Everything from there to the newline is prose the shell
    /// never runs, and reporting a construct found in it would fail a build
    /// over a comment.
    const fn opens_comment(&self, character: char) -> bool {
        character == '#' && matches!(self.quote, Quote::None) && self.after_space
    }

    /// Report whether `character` escapes the next one in the current state.
    const fn is_escape(&self, character: char) -> bool {
        character == '\\' && !matches!(self.quote, Quote::Single)
    }

    /// Advance the quote state for `character`.
    const fn update_quote(&mut self, character: char) {
        self.quote = match (self.quote, character) {
            (Quote::None, '\'') => Quote::Single,
            (Quote::None, '"') => Quote::Double,
            (Quote::Single, '\'') | (Quote::Double, '"') => Quote::None,
            (current, _) => current,
        };
    }

    /// Record whether the byte at `index` is shell-active.
    fn mark(&mut self, index: usize) {
        if let Some(slot) = self.active.get_mut(index) {
            *slot = self.quote == Quote::None;
        }
    }
}

/// Report whether a Jinja delimiter opens at this character pair.
const fn opens_jinja(character: char, follower: Option<char>) -> bool {
    character == '{' && matches!(follower, Some('{' | '%' | '#'))
}

/// Report whether a Jinja delimiter closes at this character pair.
const fn closes_jinja(character: char, follower: Option<char>) -> bool {
    matches!(character, '}' | '%' | '#') && matches!(follower, Some('}'))
}

/// Find every shell-active occurrence of `needle`.
#[must_use]
pub fn find_all(text: &str, needle: &str) -> Vec<Match> {
    if needle.is_empty() {
        return Vec::new();
    }
    let mask = Mask::new(text);
    matches_with_mask(text, needle, &mask).collect()
}

/// Find every occurrence of `needle` that starts at a shell-active byte.
fn matches_with_mask<'text>(
    text: &'text str,
    needle: &'text str,
    mask: &'text Mask,
) -> impl Iterator<Item = Match> + 'text {
    text.match_indices(needle)
        .filter(move |(start, _)| mask.is_active(*start))
        .map(|(start, matched)| Match::new(start, matched.len()))
}

/// Find every shell-active occurrence of `needle` bounded by non-word bytes.
///
/// Word boundaries keep a rule from firing on a substring: `make` must not
/// match inside `makeinfo`, and a declared path `out` must not match inside
/// `output`.
#[must_use]
pub fn find_words(text: &str, needle: &str) -> Vec<Match> {
    find_all(text, needle)
        .into_iter()
        .filter(|found| is_word_bounded(text, found.start, found.len))
        .collect()
}

/// Report whether `start..start + len` is delimited by non-word bytes.
#[must_use]
pub fn is_word_bounded(text: &str, start: usize, len: usize) -> bool {
    let bytes = text.as_bytes();
    let before = start.checked_sub(1).and_then(|index| bytes.get(index));
    let after = bytes.get(start.saturating_add(len));
    !before.is_some_and(|byte| is_word_byte(*byte))
        && !after.is_some_and(|byte| is_word_byte(*byte))
}

/// Report whether `byte` can appear inside a path or identifier word.
const fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'/')
}

/// A fixed set of needles indexed for repeated shell-aware matching.
///
/// Searching one text once per candidate needle rebuilds the quote mask for
/// every candidate, so a rule with many candidates pays their count times the
/// text length for every recipe. This index builds the mask once per text.
/// Needles made only of word bytes are found by tokenizing the text's
/// shell-active word runs and probing a hash set; a needle containing any
/// other byte falls back to an exact bounded search over the same mask.
///
/// [`Needles::find`] preserves [`find_words`]' semantics exactly: a needle
/// matches only when it occurs at a shell-active position and is delimited by
/// non-word bytes.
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
    pub fn find(&self, text: &str, found: &mut BTreeSet<&'a str>) {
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
fn occurs(text: &str, needle: &str, mask: &Mask) -> bool {
    matches_with_mask(text, needle, mask)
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

/// Split `text` into shell-active command segments.
///
/// Segments are separated by `;`, `&&`, `||`, `|`, and newlines, which is
/// enough to find the leading word of each command without implementing a
/// shell grammar. Each segment is returned with its byte offset.
#[must_use]
pub fn segments(text: &str) -> Vec<(usize, &str)> {
    let mask = Mask::new(text);
    let mut segments = Vec::new();
    let mut start = 0usize;
    let mut skip_until = 0usize;
    for (index, character) in text.char_indices() {
        if index < skip_until {
            continue;
        }
        let follower = text.get(index..).and_then(|rest| rest.chars().nth(1));
        let width = separator_width(character, follower, mask.is_active(index));
        if width == 0 {
            continue;
        }
        segments.push((start, slice(text, start, index)));
        skip_until = index.saturating_add(width);
        start = skip_until;
    }
    segments.push((start, text.get(start..).unwrap_or_default()));
    segments
}

/// Borrow `text` between two byte offsets, yielding nothing on a bad range.
fn slice(text: &str, start: usize, end: usize) -> &str {
    text.get(start..end).unwrap_or_default()
}

/// Report the width of a command separator, or zero when there is none.
const fn separator_width(character: char, follower: Option<char>, is_active: bool) -> usize {
    if !is_active {
        return 0;
    }
    match (character, follower) {
        ('&', Some('&')) | ('|', Some('|')) => 2,
        (';' | '|' | '\n', _) => 1,
        _ => 0,
    }
}

/// Report the leading word of `segment` with its offset within it.
///
/// A leading `NAME=value` assignment is skipped, because the command it
/// prefixes is the word a caller is looking for.
#[must_use]
pub fn leading_word(segment: &str) -> Option<(usize, &str)> {
    // The offset is tracked while scanning rather than recovered with `find`,
    // because the command can repeat text from an assignment that precedes it:
    // in `CC=gcc gcc -c a.c`, searching for `gcc` would report the one inside
    // `CC=gcc` and point the diagnostic at the wrong word.
    let mut cursor = 0usize;
    for word in segment.split_inclusive(char::is_whitespace) {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            cursor = cursor.saturating_add(word.len());
            continue;
        }
        if !trimmed.contains('=') {
            let lead = word.len().saturating_sub(word.trim_start().len());
            return Some((cursor.saturating_add(lead), trimmed));
        }
        cursor = cursor.saturating_add(word.len());
    }
    None
}

#[cfg(test)]
mod proptests;
#[cfg(test)]
mod tests;
