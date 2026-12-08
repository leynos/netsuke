//! Bound and escape configuration text before it appears in a diagnostic.
//!
//! A trusted definition is operator policy, so a rejected value is usually a
//! typo rather than an attack. It may still be arbitrarily long or contain
//! terminal control sequences, and a diagnostic that echoed it verbatim could
//! corrupt the operator's terminal or bury the actionable part of the message.
//! Every rejection in this module renders its input through [`bounded`] or
//! [`preview`].
//!
//! The discovery layer uses the same helpers for the messages `serde` builds,
//! because a wrong-typed field echoes its value. That is why these helpers are
//! crate-visible rather than private to this module.
//!
//! # Size contract
//!
//! [`preview`] and [`bounded`] promise a per-value ceiling of
//! [`PREVIEW_MAX_BYTES`] emitted UTF-8 bytes. The count includes the escaped
//! content, every framing quote, and the `…` truncation marker. Escaping walks
//! `char::escape_debug` one scalar at a time and appends a spelling only when
//! the whole of it fits, so the ceiling never splits UTF-8 or an escape
//! sequence. The limit applies to one value, not to the localized diagnostic
//! or serialized JSON document that embeds it. Escaping neutralizes terminal
//! controls; it is not secret redaction.

/// Maximum emitted UTF-8 bytes in one configuration preview.
const PREVIEW_MAX_BYTES: usize = 64;

/// Visible marker stating that a preview omits part of its input.
const TRUNCATION_MARKER: &str = "…";

/// Longest `escape_debug` spelling of one scalar, used to size the unit buffer.
///
/// The longest form, `\u{10ffff}`, is ten bytes: `\u{`, six hexadecimal digits,
/// and `}`. Every shorter spelling is accounted for by the same capacity.
const MAX_ESCAPE_UNIT_BYTES: usize = 10;

/// The fixed text a preview emits around escaped content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Framing {
    /// Surround the content with double quotes.
    Quoted,
    /// Emit the content without a frame.
    Bare,
}

impl Framing {
    /// Return the text written before the escaped content.
    const fn open(self) -> &'static str {
        match self {
            Self::Quoted => "\"",
            Self::Bare => "",
        }
    }

    /// Return the text written after the escaped content or marker.
    const fn close(self) -> &'static str {
        match self {
            Self::Quoted => "\"",
            Self::Bare => "",
        }
    }

    /// Return the bytes both frame halves occupy together.
    const fn bytes(self) -> usize {
        self.open().len() + self.close().len()
    }
}

/// Render `text` with control characters escaped and its length bounded.
///
/// Escaping keeps a diagnostic on one line: a newline or an escape sequence in
/// the rejected text appears as its `escape_debug` spelling rather than being
/// interpreted by the terminal. A trailing ellipsis states that the preview is
/// incomplete, so a reader does not mistake a prefix for the whole value.
pub(crate) fn bounded(text: &str) -> String {
    escape_preview(text, PREVIEW_MAX_BYTES, Framing::Bare)
}

/// Render `text` as a bounded, double-quoted preview.
///
/// Quoting distinguishes a preview from the surrounding message while the
/// shared escaper keeps it to one escaped line. A bare preview that already
/// leaves room for both quotes is also the content the quoted escaper would
/// choose: the value either fits whole, or [`bounded`] has already rolled back
/// to the longest marker boundary that fits inside the quoted ceiling. Only a
/// bare preview that leaves no room for the quotes re-enters the escaper with
/// quoted framing.
pub(crate) fn preview(text: &str) -> String {
    let inner = bounded(text);
    if inner.len() + 2 <= PREVIEW_MAX_BYTES {
        format!("\"{inner}\"")
    } else {
        escape_preview(text, PREVIEW_MAX_BYTES, Framing::Quoted)
    }
}

/// Render `text` inside `framing`, emitting at most `max_bytes` UTF-8 bytes.
///
/// One input scalar is escaped at a time and its complete `escape_debug`
/// spelling is measured before it is appended, so neither a multi-byte scalar
/// nor an escape sequence is ever split. When the whole framed value does not
/// fit, the escaper keeps the longest whole-scalar prefix that still leaves
/// room for [`TRUNCATION_MARKER`] inside the frame; an exact fit therefore
/// gains no marker. A cap too small for a framed prefix degrades, in this
/// order, to a bare marker when three bytes fit, then to an empty string.
/// Empty quoted input renders as `""` when at least two bytes fit.
///
/// The output buffer is allocated with exactly `max_bytes` of capacity, and
/// the full escaped value is never constructed first.
///
/// # Examples
///
/// ```text
/// escape_preview("ab", 4, Framing::Quoted) -> "\"ab\""
/// escape_preview("abcdef", 5, Framing::Quoted) -> "\"…\""
/// ```
pub(super) fn escape_preview(text: &str, max_bytes: usize, framing: Framing) -> String {
    let frame_bytes = framing.bytes();
    if text.is_empty() {
        return if max_bytes >= frame_bytes {
            let mut rendered = String::with_capacity(max_bytes);
            rendered.push_str(framing.open());
            rendered.push_str(framing.close());
            rendered
        } else {
            String::new()
        };
    }

    let content_budget = max_bytes.saturating_sub(frame_bytes);
    let marker_capacity = max_bytes.checked_sub(TRUNCATION_MARKER.len() + framing.close().len());
    let mut rendered = String::with_capacity(max_bytes);
    rendered.push_str(framing.open());

    match append_fitting_units(text, content_budget, marker_capacity, &mut rendered) {
        // The whole escaped value fits, so even a cap below the marker
        // minimum emits it rather than degrading to a marker.
        UnitFit::Complete => rendered.push_str(framing.close()),
        UnitFit::Truncated { marker_fit_len } => {
            if content_budget < TRUNCATION_MARKER.len() {
                return degraded_marker(max_bytes);
            }
            rendered.truncate(marker_fit_len);
            rendered.push_str(TRUNCATION_MARKER);
            rendered.push_str(framing.close());
        }
    }
    rendered
}

/// Whether every whole escape unit fitted inside the content budget.
enum UnitFit {
    /// Every input unit fitted, so the escaped value is complete.
    Complete,
    /// At least one unit was omitted.
    Truncated {
        /// Last whole-unit boundary, counted from the start of the rendered
        /// text, that still leaves room for the marker inside the frame.
        marker_fit_len: usize,
    },
}

/// Append the whole escaped units of `text` that fit inside the content budget.
///
/// `rendered` must already hold the opening frame, which the returned marker
/// boundary includes. `marker_capacity` is the largest rendered length that
/// still leaves room for the marker and closing frame, or `None` when the cap
/// cannot hold them at all. The caller appends the marker and the closing
/// frame, so every emitted byte is counted against one ceiling.
fn append_fitting_units(
    text: &str,
    content_budget: usize,
    marker_capacity: Option<usize>,
    rendered: &mut String,
) -> UnitFit {
    let open_len = rendered.len();
    let mut marker_fit_len = open_len;
    let mut unit = String::with_capacity(MAX_ESCAPE_UNIT_BYTES);

    for character in text.chars() {
        unit.clear();
        unit.extend(character.escape_debug());
        let content_len = rendered.len() - open_len;
        if content_len + unit.len() > content_budget {
            return UnitFit::Truncated { marker_fit_len };
        }
        rendered.push_str(&unit);
        if marker_capacity.is_some_and(|capacity| rendered.len() <= capacity) {
            marker_fit_len = rendered.len();
        }
    }

    UnitFit::Complete
}

/// Render the fallback for a cap that cannot hold a framed prefix and marker.
///
/// A bare marker is still preferable to silence when at least the three bytes
/// of the marker fit, because it states that a value exists but was omitted.
fn degraded_marker(max_bytes: usize) -> String {
    if max_bytes >= TRUNCATION_MARKER.len() {
        TRUNCATION_MARKER.to_owned()
    } else {
        String::new()
    }
}
