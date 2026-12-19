//! Decode the string literals `strace` writes in a syscall's argument list.
//!
//! `strace` quotes every path and every element of an `argv` array as a
//! double-quoted C string, so a reader that split on commas or quotes would
//! misread a path that contains either. These helpers walk the quoted runs the
//! way `strace` wrote them: a backslash escapes the next character, and an
//! octal escape (`\123`) stands for one byte.
//!
//! Scope and reuse policy: test-only trace reading. Callers reach these through
//! [`super`] rather than reimplementing a splitter, because the escaping rules
//! are the part that silently corrupts a path when they are approximated.

/// Return every double-quoted string in `text`, decoded, in order.
///
/// An unterminated quote — the shape `strace` leaves when it truncates a line —
/// yields nothing for that run rather than a partial string, so a truncated
/// path never becomes a plausible-looking shorter one.
///
/// # Examples
///
/// ```
/// use test_support::syscall_trace::strings::quoted;
///
/// let args = r#"AT_FDCWD, "/tmp/a\"b", O_WRONLY)"#;
/// assert_eq!(quoted(args), vec![r#"/tmp/a"b"#.to_owned()]);
/// ```
#[must_use]
pub fn quoted(text: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        match read_quoted(&mut chars) {
            Some(value) => strings.push(value),
            None => break,
        }
    }
    strings
}

/// Read one quoted run whose opening quote has already been consumed.
///
/// Returns `None` when the run is unterminated, which is how a truncated trace
/// line reads.
fn read_quoted(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    let mut value = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(value),
            '\\' => value.push(read_escape(chars)?),
            other => value.push(other),
        }
    }
    None
}

/// Read the character an escape sequence stands for.
///
/// `strace` writes the usual C escapes plus octal byte escapes. An escape it
/// cannot express is kept literally so the reader never drops a character
/// silently.
fn read_escape(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<char> {
    let escaped = chars.next()?;
    Some(match escaped {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        '0'..='7' => read_octal(escaped, chars),
        other => other,
    })
}

/// Read the rest of an octal byte escape whose first digit is `first`.
///
/// A byte that is not valid UTF-8 on its own becomes the replacement character
/// rather than aborting the read: the surrounding text is still evidence, and
/// the caller compares paths, not raw bytes.
fn read_octal(first: char, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> char {
    let mut value = first.to_digit(8).unwrap_or(0);
    for _ in 0..2 {
        match chars.peek().and_then(|c| c.to_digit(8)) {
            Some(digit) => {
                value = value * 8 + digit;
                let _consumed = chars.next();
            }
            None => break,
        }
    }
    char::from(u8::try_from(value).unwrap_or(0))
}

/// Return `text` with every quoted run removed.
///
/// `strace` quotes the path in each call that takes one, so a name inside a
/// quoted run is path text rather than a flag or an address selector. An
/// unterminated quote — a line `strace` truncated mid-write — ends the retained
/// text, since nothing after it can be read as an argument. A backslash inside
/// a quoted run escapes the next character, as `strace` writes `\"` in a path.
///
/// # Examples
///
/// ```
/// use test_support::syscall_trace::strings::unquoted;
///
/// let arguments = r#"AT_FDCWD, "/repo/O_CREAT.log", O_RDONLY"#;
/// assert!(!unquoted(arguments).contains("O_CREAT"));
/// ```
#[must_use]
pub fn unquoted(text: &str) -> String {
    let (mut kept, mut quoted, mut chars) = (String::new(), false, text.chars());
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (_, '"') => quoted = !quoted,
            (true, '\\') => {
                let _escaped = chars.next();
            }
            (false, _) => kept.push(c),
            (true, _) => {}
        }
    }
    kept
}

/// Return the element of an `argv` array as `strace` writes it.
///
/// The array is the first bracketed group in `text`; its elements are quoted
/// strings. Returning `None` when no array is present keeps a scalar-argument
/// call from reading as an empty program.
///
/// # Examples
///
/// ```
/// use test_support::syscall_trace::strings::argv_array;
///
/// let args = r#"["/bin/sh", "-c", "echo hi"], 0x7ffd /* 40 vars */"#;
/// assert_eq!(argv_array(args), Some(vec![
///     "/bin/sh".to_owned(),
///     "-c".to_owned(),
///     "echo hi".to_owned(),
/// ]));
/// ```
#[must_use]
pub fn argv_array(text: &str) -> Option<Vec<String>> {
    let (_, inside) = text.split_once('[')?;
    let mut in_quotes = false;
    let mut escaped = false;
    let mut end = inside.len();
    for (index, ch) in inside.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ']' {
            end = index;
            break;
        }
    }
    let array = inside.get(..end)?;
    Some(quoted(array))
}

/// Return the byte index of the `=` that begins a syscall's result.
///
/// `strace` right-aligns results by padding the spaces before `=`, so the
/// separator is `)` followed by one or more spaces then `=`, not the fixed
/// `) = `. The split is taken at the last `=` whose preceding non-space
/// character is `)`, because `-y` descriptor annotations can put `=path`
/// inside the argument list. A call with no result returns `None`.
///
/// # Examples
///
/// ```
/// use test_support::syscall_trace::strings::result_separator;
///
/// let tail = ")           = 0";
/// assert_eq!(result_separator(tail), Some(12));
/// ```
#[must_use]
pub fn result_separator(tail: &str) -> Option<usize> {
    let mut found = None;
    for (index, ch) in tail.char_indices() {
        if ch == '='
            && tail
                .get(..index)
                .is_some_and(|prefix| prefix.trim_end().ends_with(')'))
        {
            found = Some(index);
        }
    }
    found
}

#[cfg(test)]
mod tests;
