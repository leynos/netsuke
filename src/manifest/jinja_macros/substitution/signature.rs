//! Parsing of stand-in macro signatures for the recursion guard.
//!
//! The guard must distinguish a declared parameter from a reference: a
//! parameter may share the public macro's name without calling it, and
//! `MiniJinja` marks parameters assigned before it walks default expressions.
//! This module splits the simple `name(a, b=default)` signatures the engine
//! accepts for macro definitions into declared names and default expressions.
//! It is deliberately conservative: a shape it cannot split returns `None`,
//! and the caller then scans the whole signature.

use super::scan::expression_identifiers;

/// One declared parameter of a stand-in signature.
pub(super) struct Parameter<'a> {
    /// Declared parameter name.
    pub(super) name: &'a str,
    /// Default expression, when the parameter declares one.
    pub(super) default: Option<&'a str>,
}

/// A delimiter the signature splitter looks for outside brackets and strings.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Delimiter {
    /// Separates parameters.
    Comma,
    /// Separates a parameter name from its default.
    Equals,
}

impl Delimiter {
    /// Return whether `character` is this delimiter.
    const fn matches(self, character: char) -> bool {
        match self {
            Self::Comma => character == ',',
            Self::Equals => character == '=',
        }
    }
}

/// Bracket, quote, and escape state for one signature split.
struct Splitter {
    /// Open bracket depth.
    depth: u32,
    /// Active quote delimiter, if any.
    quote: Option<char>,
    /// Whether the previous quoted character was an escape.
    escaped: bool,
}

impl Splitter {
    /// Create a splitter at depth zero outside any string.
    const fn new() -> Self {
        Self {
            depth: 0,
            quote: None,
            escaped: false,
        }
    }

    /// Advance over `character`, reporting a top-level delimiter.
    fn step(&mut self, character: char, delimiter: Delimiter) -> Option<bool> {
        if self.quote.is_some() {
            self.step_quoted(character);
            return Some(false);
        }
        match character {
            '\'' | '"' => self.quote = Some(character),
            '(' | '[' | '{' => self.depth += 1,
            ')' | ']' | '}' => self.depth = self.depth.checked_sub(1)?,
            _ => return Some(delimiter.matches(character) && self.depth == 0),
        }
        Some(false)
    }

    /// Advance over one character inside a quoted string.
    fn step_quoted(&mut self, character: char) {
        if self.escaped {
            self.escaped = false;
        } else if character == '\\' {
            self.escaped = true;
        } else if Some(character) == self.quote {
            self.quote = None;
        }
    }

    /// Return whether the text ended outside any bracket or string.
    fn is_balanced(&self) -> bool {
        self.quote.is_none() && self.depth == 0
    }
}

/// One slice of signature text under analysis.
#[derive(Clone, Copy)]
struct Text<'a>(&'a str);

impl<'a> Text<'a> {
    /// Return the byte offsets of `delimiter` outside brackets and strings.
    fn top_level(self, delimiter: Delimiter) -> Option<Vec<usize>> {
        let mut splitter = Splitter::new();
        let mut offsets = Vec::new();
        for (index, character) in self.0.char_indices() {
            if splitter.step(character, delimiter)? {
                offsets.push(index);
            }
        }
        splitter.is_balanced().then_some(offsets)
    }

    /// Split the text between the signature's parentheses into parameters.
    fn parameters(self) -> Option<Vec<Parameter<'a>>> {
        let open = self.0.find('(')?;
        let close = self.0.rfind(')')?;
        let inside = self.0.get(open + 1..close)?;
        if inside.trim().is_empty() {
            return Some(Vec::new());
        }
        let mut start = 0;
        let mut parts = Vec::new();
        for offset in Text(inside).top_level(Delimiter::Comma)? {
            parts.push(Text(inside.get(start..offset)?));
            start = offset + 1;
        }
        parts.push(Text(inside.get(start..)?));
        // MiniJinja accepts a trailing comma (`stub(m,)`), so a final empty
        // slice is not an empty parameter; interior blanks still are.
        if parts.last().is_some_and(|part| part.0.trim().is_empty()) {
            parts.pop();
        }
        parts.into_iter().map(Text::parameter).collect()
    }

    /// Split one parameter into its declared name and optional default.
    fn parameter(self) -> Option<Parameter<'a>> {
        let (declared, default) = match self.default_split() {
            Some((name, default)) => (name, Some(default)),
            None => (self, None),
        };
        let name = declared.0.trim();
        if !Text(name).is_identifier() {
            return None;
        }
        Some(Parameter {
            name,
            default: default.map(|value| value.0.trim()),
        })
    }

    /// Split at the first top-level `=`.
    fn default_split(self) -> Option<(Self, Self)> {
        let offset = *self.top_level(Delimiter::Equals)?.first()?;
        Some((Text(self.0.get(..offset)?), Text(self.0.get(offset + 1..)?)))
    }

    /// Return whether the text is one Jinja identifier.
    fn is_identifier(self) -> bool {
        let mut characters = self.0.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
    }
}

/// Split `signature` into its declared parameters.
///
/// Returns `None` when the signature does not have the simple shape this guard
/// understands, so the caller can fall back to scanning the whole signature.
pub(super) fn parameters(signature: &str) -> Option<Vec<Parameter<'_>>> {
    Text(signature).parameters()
}

/// Return just the declared parameter names, for the A9 property suite.
///
/// The suite compares names against a generated model, so it needs no default
/// expressions; returning `&str` also keeps the private [`Parameter`] type out
/// of a crate-visible signature.
#[cfg(test)]
pub(crate) fn parameter_names(signature: &str) -> Option<Vec<&str>> {
    parameters(signature).map(|parsed| parsed.into_iter().map(|parameter| parameter.name).collect())
}

/// Return whether the signature defaults or body reference `public_name`.
///
/// Parameters are assigned from last to first, and a default is evaluated
/// before its own parameter is assigned, so a default may safely reference only
/// a parameter declared later. Body references are safe for any declared
/// parameter because every parameter is assigned before the body runs. When the
/// signature cannot be split, the whole signature is scanned, which is the
/// conservative direction.
pub(super) fn references_public_name(
    signature: &str,
    body_names: &[String],
    public_name: &str,
) -> bool {
    parameters(signature).map_or_else(
        || {
            expression_identifiers(signature)
                .iter()
                .chain(body_names)
                .any(|name| name.as_str() == public_name)
        },
        |parameters| {
            let declared: Vec<&str> = parameters.iter().map(|parameter| parameter.name).collect();
            defaults_reference(&parameters, public_name)
                || body_reference(body_names, &declared, public_name)
        },
    )
}

/// Return whether a default references `public_name` before it is assigned.
fn defaults_reference(parameters: &[Parameter<'_>], public_name: &str) -> bool {
    parameters.iter().enumerate().any(|(index, parameter)| {
        parameter.default.is_some_and(|default| {
            expression_identifiers(default).iter().any(|name| {
                name.as_str() == public_name && !assigned_before(parameters, index, public_name)
            })
        })
    })
}

/// Return whether `public_name` is declared after `index` and thus assigned.
fn assigned_before(parameters: &[Parameter<'_>], index: usize, public_name: &str) -> bool {
    parameters
        .iter()
        .skip(index + 1)
        .any(|parameter| parameter.name == public_name)
}

/// Return whether the body references `public_name` outside a parameter.
fn body_reference(body_names: &[String], declared: &[&str], public_name: &str) -> bool {
    body_names
        .iter()
        .any(|name| name.as_str() == public_name && !declared.contains(&name.as_str()))
}
