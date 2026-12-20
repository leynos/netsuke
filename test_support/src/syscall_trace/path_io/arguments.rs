//! Split syscall arguments and decode directory descriptors for path resolution.
//!
//! An `*at` call's relative path is relative to the directory descriptor in
//! the argument immediately before it, not always to the process's current
//! directory. `strace -y` annotates decoded descriptors as `3</tmp>` or
//! `AT_FDCWD</tmp>`; this module isolates the comma splitting and descriptor
//! interpretation needed to find that base without disturbing quoted paths or
//! bracketed argument vectors.
//!
//! Scope and reuse policy: local to [`super`]'s path reader. It exposes only
//! the parsed segments and descriptor base; callers decide whether an
//! unresolved descriptor fails closed.

use super::super::strings::decode_escaped;
use std::path::PathBuf;

/// The base directory a descriptor argument selects.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Base {
    /// A decoded directory, such as `3</tmp>`.
    Directory(PathBuf),
    /// `AT_FDCWD`, with its directory when `-y` decoded it.
    Current(Option<PathBuf>),
}

/// Accumulate syscall argument segments while tracking quoting and nesting.
#[derive(Default)]
struct Splitter {
    /// Completed argument segments.
    segments: Vec<String>,
    /// The segment currently being built.
    current: String,
    /// Whether the scanner is inside a quoted string.
    in_quotes: bool,
    /// Whether the previous quoted character was an unescaped backslash.
    escaped: bool,
    /// Nesting depth of `[]`, `{}` and `()`.
    brackets: i32,
    /// Nesting depth of `<>` descriptor annotations.
    angle: i32,
}

impl Splitter {
    /// Push one character into the argument scanner.
    fn push(&mut self, ch: char) {
        if self.in_quotes {
            self.push_quoted(ch);
        } else {
            self.push_unquoted(ch);
        }
    }

    /// Push one character while inside a quoted string.
    fn push_quoted(&mut self, ch: char) {
        self.current.push(ch);
        if self.escaped {
            self.escaped = false;
        } else if ch == '\\' {
            self.escaped = true;
        } else if ch == '"' {
            self.in_quotes = false;
        }
    }

    /// Push one character outside quotes, updating nesting or splitting.
    fn push_unquoted(&mut self, ch: char) {
        match ch {
            '"' => {
                self.in_quotes = true;
                self.current.push(ch);
            }
            '[' | '{' | '(' => self.shift_brackets(ch, 1),
            ']' | '}' | ')' => self.shift_brackets(ch, -1),
            '<' => self.shift_angle(ch, 1),
            '>' => self.shift_angle(ch, -1),
            ',' => self.split_at_comma(),
            _ => self.current.push(ch),
        }
    }

    /// Adjust bracket depth and keep the character in the current segment.
    fn shift_brackets(&mut self, ch: char, delta: i32) {
        self.brackets += delta;
        self.current.push(ch);
    }

    /// Adjust angle-bracket depth and keep the character in the current segment.
    fn shift_angle(&mut self, ch: char, delta: i32) {
        self.angle += delta;
        self.current.push(ch);
    }

    /// Split at a comma only when it is not nested inside quotes or brackets.
    fn split_at_comma(&mut self) {
        if self.brackets == 0 && self.angle == 0 {
            self.finish_segment();
        } else {
            self.current.push(',');
        }
    }

    /// Finish the current segment and start a new one.
    fn finish_segment(&mut self) {
        self.segments.push(std::mem::take(&mut self.current));
    }

    /// Return the segments, dropping a trailing whitespace-only remainder.
    fn into_segments(mut self) -> Vec<String> {
        if !self.current.trim().is_empty() {
            self.segments.push(self.current);
        }
        self.segments
    }
}

/// Split a syscall's argument text at top-level commas.
///
/// Commas inside quoted strings, angle-bracket descriptor annotations, square
/// or curly brackets, and parentheses do not separate arguments.
pub(super) fn split_arguments(arguments: &str) -> Vec<String> {
    let mut splitter = Splitter::default();
    for ch in arguments.chars() {
        splitter.push(ch);
    }
    splitter.into_segments()
}

/// Interpret a descriptor argument as `-y` renders it.
///
/// The decoded directory inside the annotation is unquoted, so any escape
/// `strace` used for a non-printing character is decoded before constructing
/// the base path.
pub(super) fn descriptor_directory(argument: &str) -> Option<Base> {
    if argument == "AT_FDCWD" {
        return Some(Base::Current(None));
    }
    let (name, annotation) = argument.split_once('<')?;
    let directory = annotation.strip_suffix('>')?;
    if directory.is_empty() {
        return None;
    }
    let decoded = PathBuf::from(decode_escaped(directory));
    if name.trim() == "AT_FDCWD" {
        Some(Base::Current(Some(decoded)))
    } else if name.trim().parse::<i32>().is_ok() {
        Some(Base::Directory(decoded))
    } else {
        None
    }
}
