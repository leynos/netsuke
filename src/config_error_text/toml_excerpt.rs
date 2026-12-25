//! Keep the line layout of a TOML parse error while escaping its contents.
//!
//! `toml` does not expose the source document held by its error, so the
//! excerpt is recovered from the `Display` form by position. The typed
//! message is removed from the end, and what remains is four lines: title,
//! empty gutter, source and caret marker. The source line is one line of the
//! document and so cannot itself hold a line break. Any other shape is escaped
//! whole.

use ortho_config::toml;

use crate::terminal_text::terminal_safe;

/// Render a TOML error, keeping the parser's lines and caret alignment.
pub(super) fn render(error: &toml::de::Error) -> String {
    let display = error.to_string();
    render_excerpt(&display, error.message()).unwrap_or_else(|| {
        let flat = terminal_safe(display.trim_end_matches('\n'));
        format!("{flat}\n")
    })
}

/// Escape each part of a source excerpt, or return `None` for another shape.
fn render_excerpt(display: &str, message: &str) -> Option<String> {
    let excerpt = display.strip_suffix(&format!("{message}\n"))?;
    let lines: Vec<&str> = excerpt.split('\n').collect();
    let [title, gutter, source_line, marker, ""] = lines.as_slice() else {
        return None;
    };
    // A CRLF document leaves its carriage return on the line; it is part of the
    // line ending, not of the text to show.
    let source = source_line.strip_suffix('\r').unwrap_or(source_line);
    let aligned = realign(source, marker)?;
    Some(format!(
        "{}\n{}\n{}\n{aligned}\n{}\n",
        terminal_safe(title),
        terminal_safe(gutter),
        terminal_safe(source),
        terminal_safe(message),
    ))
}

/// Move the carets to follow the characters that escaping widens.
///
/// The marker's caret column counts characters of the unescaped source line,
/// including its line-number gutter.
fn realign(source: &str, marker: &str) -> Option<String> {
    let (gutter, after_gutter) = marker.split_once('|')?;
    let marked_from = after_gutter.find('^')?;
    let start = gutter.len() + 1 + marked_from;
    let length = after_gutter.len() - marked_from;
    // The parser may point one character past the end of the line.
    let mut widths = source
        .chars()
        .map(escaped_width)
        .chain(std::iter::repeat(1));
    let before: usize = widths.by_ref().take(start).sum();
    let under: usize = widths.take(length).sum();
    let padding = before.saturating_sub(gutter.len() + 1);
    Some(format!(
        "{gutter}|{}{}",
        " ".repeat(padding),
        "^".repeat(under)
    ))
}

/// Count the characters one source character occupies once escaped.
fn escaped_width(character: char) -> usize {
    let mut buffer = [0; 4];
    terminal_safe(character.encode_utf8(&mut buffer))
        .chars()
        .count()
}
