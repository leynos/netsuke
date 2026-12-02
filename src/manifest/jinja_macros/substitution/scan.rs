//! Conservative source scanning for reserved and self-recursive names.
//!
//! `MiniJinja` does not expose the names a macro encloses, so the installer
//! cannot ask the engine which free names a stand-in captured. Instead it scans
//! the stand-in's own signature and body for identifier tokens that Jinja would
//! evaluate: identifiers inside `{{ ... }}` and `{% ... %}`, with string
//! literals and `{# ... #}` comments skipped. Literal template text is not a
//! name lookup, so a word or an apostrophe in prose cannot hide or invent one.
//! The scan stays conservative about `{% raw %}` blocks: it treats their
//! contents as code, so a false rejection is preferred to a missed recursion.

use super::{DOUBLE_PREFIX, MacroDoubleError, OBSERVER_GLOBAL, ReservedNameKind};
use crate::manifest::jinja_macros::parse_macro_name;

/// Reject a stand-in that mentions a generated name or its own public name.
///
/// A stand-in named like the public name keeps its self-reference in-state, so
/// that one case is allowed.
///
/// # Errors
///
/// Returns [`MacroDoubleError::ReservedName`] when the stand-in names a
/// generated name, and [`MacroDoubleError::StandInRecurses`] when it calls the
/// public name from a differently named macro.
pub(crate) fn check_stand_in_source(
    public_name: &str,
    signature: &str,
    body: &str,
) -> Result<(), MacroDoubleError> {
    for name in expression_identifiers(signature)
        .into_iter()
        .chain(template_identifiers(body))
    {
        if name.starts_with(DOUBLE_PREFIX) || name == OBSERVER_GLOBAL {
            return Err(MacroDoubleError::ReservedName {
                name,
                kind: ReservedNameKind::Generated,
            });
        }
    }
    let stand_in_name = parse_macro_name(signature).ok();
    if stand_in_name.as_deref() != Some(public_name)
        && template_identifiers(body)
            .iter()
            .any(|name| name == public_name)
    {
        return Err(MacroDoubleError::StandInRecurses {
            name: public_name.to_owned(),
        });
    }
    Ok(())
}

/// Return the identifiers `source` mentions as a Jinja expression.
fn expression_identifiers(source: &str) -> Vec<String> {
    scan(source, ScanMode::Expression)
}

/// Return the identifiers `source` mentions inside Jinja template tags.
fn template_identifiers(source: &str) -> Vec<String> {
    scan(source, ScanMode::Template)
}

/// How much of `source` is Jinja code rather than literal text.
#[derive(Clone, Copy, Eq, PartialEq)]
enum ScanMode {
    /// The whole source is one expression, such as a macro signature.
    Expression,
    /// Only `{{ ... }}` and `{% ... %}` regions are code.
    Template,
}

/// Return the code identifiers in `source` under `mode`.
fn scan(source: &str, mode: ScanMode) -> Vec<String> {
    let characters: Vec<char> = source.chars().collect();
    let mut scanner = TagScanner {
        characters: &characters,
        mode,
        tokens: Vec::new(),
        in_tag: mode == ScanMode::Expression,
        depth: 0,
    };
    scanner.run()
}

/// Mutable state for one scan over a character buffer.
struct TagScanner<'a> {
    /// Characters being scanned.
    characters: &'a [char],
    /// Whether the whole source is an expression or only tags are code.
    mode: ScanMode,
    /// Identifiers collected so far.
    tokens: Vec<String>,
    /// Whether the scanner is inside a Jinja tag.
    in_tag: bool,
    /// Bracket nesting inside the current tag; a `}}` or `%}` closes the tag
    /// only at depth zero.
    depth: usize,
}

impl TagScanner<'_> {
    /// Run the scan and return the collected identifiers.
    fn run(&mut self) -> Vec<String> {
        let mut index = 0;
        while let Some(character) = self.characters.get(index).copied() {
            index = if self.in_tag {
                self.scan_tag(index, character)
            } else {
                self.next_template_token(index)
            };
        }
        std::mem::take(&mut self.tokens)
    }

    /// Consume one character inside a Jinja tag.
    fn scan_tag(&mut self, index: usize, character: char) -> usize {
        match character {
            '\'' | '"' => skip_quoted(self.characters, index),
            '(' | '[' | '{' => {
                self.depth += 1;
                index + 1
            }
            ')' | ']' | '}' if self.depth > 0 => {
                self.depth = self.depth.saturating_sub(1);
                index + 1
            }
            '}' | '%' if self.closes_template(index) => {
                self.in_tag = false;
                index + 2
            }
            _ if is_identifier_start(character) => {
                let (token, next) = take_identifier(self.characters, index);
                self.tokens.push(token);
                next
            }
            _ => index + 1,
        }
    }

    /// Return whether the tag opened at `index` closes here.
    fn closes_template(&self, index: usize) -> bool {
        self.mode == ScanMode::Template && self.characters.get(index + 1) == Some(&'}')
    }

    /// Advance over literal text until a Jinja tag or comment opens.
    fn next_template_token(&mut self, index: usize) -> usize {
        if self.characters.get(index) != Some(&'{') {
            return index + 1;
        }
        self.open_delimiter(index)
    }

    /// Consume an opening `{{`, `{%`, `{#`, or a literal brace.
    fn open_delimiter(&mut self, index: usize) -> usize {
        match self.characters.get(index + 1).copied() {
            Some('{') => {
                self.in_tag = true;
                index + 2
            }
            Some('%') => {
                if let Some(end) = raw_block_end(self.characters, index) {
                    end
                } else {
                    self.in_tag = true;
                    index + 2
                }
            }
            Some('#') => skip_comment(self.characters, index),
            _ => index + 1,
        }
    }
}

/// Return the index just past a raw block opened at `index`, if there is one.
///
/// `MiniJinja` ignores interior syntax until `{% endraw %}`, so the scanner must
/// skip the whole block rather than treat its contents as code.
fn raw_block_end(characters: &[char], index: usize) -> Option<usize> {
    if characters.get(index) != Some(&'{') || characters.get(index + 1) != Some(&'%') {
        return None;
    }
    let open_end = statement_end(characters, index)?;
    if tag_content(characters, index, open_end)? != "raw" {
        return None;
    }
    let mut search = open_end;
    while let Some(candidate) = next_statement(characters, search) {
        let end = statement_end(characters, candidate)?;
        if tag_content(characters, candidate, end)? == "endraw" {
            return Some(end);
        }
        search = end;
    }
    None
}

/// Return the first index at or after `from` that satisfies `predicate`.
fn find_index(
    characters: &[char],
    from: usize,
    predicate: impl Fn(usize, char) -> bool,
) -> Option<usize> {
    let mut index = from;
    while let Some(character) = characters.get(index).copied() {
        if predicate(index, character) {
            return Some(index);
        }
        index += 1;
    }
    None
}

/// Return the index just past the `%}` that closes the statement at `open`.
fn statement_end(characters: &[char], open: usize) -> Option<usize> {
    find_index(characters, open + 2, |index, character| {
        character == '%' && characters.get(index + 1) == Some(&'}')
    })
    .map(|index| index + 2)
}

/// Return the next `{%` at or after `from`.
fn next_statement(characters: &[char], from: usize) -> Option<usize> {
    find_index(characters, from, |index, character| {
        character == '{' && characters.get(index + 1) == Some(&'%')
    })
}

/// Return the trimmed tag text between `open` and `end`, without controls.
fn tag_content(characters: &[char], open: usize, end: usize) -> Option<String> {
    let slice = characters.get(open + 2..end.checked_sub(2)?)?;
    Some(
        slice
            .iter()
            .collect::<String>()
            .trim_matches(|character: char| {
                character == '-' || character == '+' || character.is_whitespace()
            })
            .to_owned(),
    )
}

/// Skip a quoted string starting at `open`, honouring backslash escapes.
fn skip_quoted(characters: &[char], open: usize) -> usize {
    let quote = characters.get(open).copied().unwrap_or('\'');
    let mut index = open + 1;
    while let Some(character) = characters.get(index).copied() {
        if character == '\\' {
            index += 2;
        } else if character == quote {
            return index + 1;
        } else {
            index += 1;
        }
    }
    index
}

/// Skip a `{# ... #}` comment starting at `open`.
fn skip_comment(characters: &[char], open: usize) -> usize {
    find_index(characters, open + 2, |index, character| {
        character == '#' && characters.get(index + 1) == Some(&'}')
    })
    .map_or(characters.len(), |index| index + 2)
}

/// Return whether `character` can start a Jinja identifier.
const fn is_identifier_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

/// Return whether `character` can continue a Jinja identifier.
const fn is_identifier_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Take one identifier starting at `start`, returning it and the next index.
fn take_identifier(characters: &[char], start: usize) -> (String, usize) {
    let mut end = start;
    while let Some(character) = characters.get(end).copied() {
        if !is_identifier_continue(character) {
            break;
        }
        end += 1;
    }
    let slice = characters.get(start..end).unwrap_or(&[]);
    (slice.iter().collect(), end)
}

#[cfg(test)]
mod tests {
    //! Pin the scanner's treatment of prose, strings, and comments.

    use super::{check_stand_in_source, template_identifiers};
    use crate::manifest::jinja_macros::MacroDoubleError;

    #[test]
    fn literal_prose_is_not_scanned_as_code() {
        assert!(
            template_identifiers("greet is a word in prose").is_empty(),
            "literal text must not produce identifiers"
        );
        assert!(
            template_identifiers("don't panic").is_empty(),
            "an apostrophe in prose must not open a string"
        );
    }

    #[test]
    fn an_apostrophe_cannot_hide_a_recursive_call() {
        let error = check_stand_in_source("m", "stub()", "don't {{ m() }}")
            .expect_err("the apostrophe must not hide the recursive call");
        assert!(
            matches!(error, MacroDoubleError::StandInRecurses { .. }),
            "the recursive call should be rejected, got {error}"
        );
    }

    #[test]
    fn a_reserved_name_in_a_string_is_allowed() {
        check_stand_in_source(
            "m",
            "stub()",
            "{% do probe('__netsuke_double_observe') %}ok",
        )
        .expect("a reserved name inside a string is not a lookup");
    }

    #[test]
    fn a_reserved_name_as_an_identifier_is_rejected() {
        let error = check_stand_in_source("m", "stub()", "{{ __netsuke_double_observe() }}")
            .expect_err("an identifier using the reserved name must be rejected");
        assert!(
            matches!(error, MacroDoubleError::ReservedName { .. }),
            "the reserved identifier should be rejected, got {error}"
        );
    }

    #[test]
    fn a_raw_block_cannot_hide_a_recursive_call() {
        let error = check_stand_in_source("m", "stub()", "{% raw %}{{ '{% endraw %}{{ m() }}")
            .expect_err("the raw block must not hide the recursive call");
        assert!(
            matches!(error, MacroDoubleError::StandInRecurses { .. }),
            "the recursive call after the raw block should be rejected, got {error}"
        );
    }

    #[test]
    fn a_raw_block_body_is_literal_text() {
        check_stand_in_source("m", "stub()", "{% raw %}{{ m() }}{% endraw %}ok")
            .expect("a public name inside a raw block is not a call");
    }

    #[test]
    fn nested_map_braces_do_not_close_the_tag() {
        let error = check_stand_in_source("m", "stub()", "{{ {'x': {}} and m() }}")
            .expect_err("nested map braces must not hide the recursive call");
        assert!(
            matches!(error, MacroDoubleError::StandInRecurses { .. }),
            "the recursive call should be rejected, got {error}"
        );
    }

    #[test]
    fn a_comment_is_not_scanned_as_code() {
        check_stand_in_source("m", "stub()", "{# m() is only a comment #}ok")
            .expect("a comment mentioning the public name is not a call");
    }
}
