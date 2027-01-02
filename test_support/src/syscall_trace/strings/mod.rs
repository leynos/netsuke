//! Decode the string literals `strace` writes in a syscall's argument list.
//!
//! `strace` quotes every path and every element of an `argv` array as a
//! double-quoted C string, so a reader that split on commas or quotes would
//! misread a path that contains either. These helpers walk the quoted runs the
//! way `strace` wrote them: a backslash escapes the next character, and an
//! octal escape (`\123`) stands for one byte. Decoded bytes are collected
//! before UTF-8 decoding, so an octal-escaped multi-byte character such as
//! `\303\251` becomes `é` rather than two separate characters.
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
    let mut bytes = Vec::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(String::from_utf8_lossy(&bytes).into_owned()),
            '\\' => bytes.extend(read_escape(chars)?),
            other => push_char(&mut bytes, other),
        }
    }
    None
}

/// Push `ch` into `bytes` as its UTF-8 encoding.
fn push_char(bytes: &mut Vec<u8>, ch: char) {
    let mut buffer = [0_u8; 4];
    bytes.extend_from_slice(ch.encode_utf8(&mut buffer).as_bytes());
}

/// Read the bytes an escape sequence stands for.
///
/// `strace` writes the usual C escapes plus octal byte escapes. An escape it
/// cannot express is kept literally so the reader never drops a character
/// silently.
fn read_escape(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<Vec<u8>> {
    let escaped = chars.next()?;
    match escaped {
        'n' => Some(vec![b'\n']),
        't' => Some(vec![b'\t']),
        'r' => Some(vec![b'\r']),
        'v' => Some(vec![0x0b]),
        'f' => Some(vec![0x0c]),
        'a' => Some(vec![0x07]),
        'b' => Some(vec![0x08]),
        '\\' => Some(vec![b'\\']),
        '"' => Some(vec![b'"']),
        '\'' => Some(vec![b'\'']),
        '0'..='7' => Some(vec![read_octal(escaped, chars)]),
        other => {
            let mut bytes = Vec::with_capacity(other.len_utf8());
            push_char(&mut bytes, other);
            Some(bytes)
        }
    }
}

/// Read the rest of an octal byte escape whose first digit is `first`.
///
/// A value above one byte cannot be represented by an escape from a trace, and
/// becomes `0` rather than aborting the read. Bytes that do not form valid
/// UTF-8 once the whole string is collected are replaced when decoded.
fn read_octal(first: char, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> u8 {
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
    u8::try_from(value).unwrap_or(0)
}

/// Decode backslash escapes in unquoted trace text, such as a `-y` descriptor
/// annotation.
///
/// Descriptor annotations are not surrounded by quotes, so [`quoted`] cannot
/// reach them, but `strace` still escapes non-printing characters inside them.
/// Ordinary annotation text passes through unchanged.
///
/// # Examples
///
/// ```
/// use test_support::syscall_trace::strings::decode_escaped;
///
/// assert_eq!(decode_escaped(r"/tmp/a\nb"), "/tmp/a\nb");
/// assert_eq!(decode_escaped(r"/tmp/\303\251"), "/tmp/é");
/// ```
#[must_use]
pub fn decode_escaped(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(escaped) = read_escape(&mut chars) {
                bytes.extend(escaped);
            } else {
                bytes.push(b'\\');
                break;
            }
        } else {
            push_char(&mut bytes, c);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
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

/// Find the first `target` character outside quoted strings.
fn find_unquoted(chars: &mut std::str::CharIndices<'_>, target: char) -> Option<usize> {
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in chars {
        match (in_quotes, escaped, ch) {
            (_, true, _) => escaped = false,
            (true, _, '\\') => escaped = true,
            (true, _, '"') => in_quotes = false,
            (false, _, '"') => in_quotes = true,
            (false, _, c) if c == target => return Some(index),
            _ => {}
        }
    }
    None
}

/// Return the element of an `argv` array as `strace` writes it.
///
/// The array is the first bracketed group outside quoted strings in `text`;
/// its elements are quoted strings. Returning `None` when no array is present
/// keeps a scalar-argument call from reading as an empty program, and skipping
/// quoted runs keeps a program path containing `[` from opening the scan.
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
    let mut chars = text.char_indices();
    let start = find_unquoted(&mut chars, '[')? + 1;
    let inside = text.get(start..)?;
    let mut inside_chars = inside.char_indices();
    let end = find_unquoted(&mut inside_chars, ']')?;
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
