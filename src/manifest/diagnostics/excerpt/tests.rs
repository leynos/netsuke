//! Unit and property tests for limit classification and the excerpt window.

use super::{RADIUS, YamlSource, is_parser_limit, window};
use crate::manifest::ManifestValue;
use crate::manifest::yaml_policy::SIMPLE_KEY_LOOKAHEAD;
use anyhow::{Result, anyhow, ensure};
use miette::{SourceCode, SourceSpan};
use proptest::prelude::*;
use rstest::rstest;

/// Scanner limits are reported as parser messages, not budget breaches.
#[rstest]
#[case::flow_nesting(format!("a: {}0{}\n", "[".repeat(300), "]".repeat(300)), true)]
#[case::directive_params(format!("%FOO {}\n--- 0\n", "p ".repeat(2_000)), true)]
#[case::syntax_error(String::from("a: ]\n"), false)]
fn scanner_limits_are_parser_limits(#[case] yaml: String, #[case] expected: bool) -> Result<()> {
    let Err(err) = serde_saphyr::from_str::<ManifestValue>(&yaml) else {
        return Err(anyhow!("expected the parser to reject the input"));
    };
    ensure!(
        is_parser_limit(&err) == expected,
        "limit classification should be {expected} for {err:?}"
    );
    Ok(())
}

/// The syntax errors an over-long key can cause, by where the key sits.
#[derive(Clone, Copy, Debug)]
enum KeyError {
    /// The scanner needed a key and the text was too long to be one.
    SimpleKey,
    /// The `:` after the text was read as a stray mapping value.
    MappingValue,
    /// The key opened an entry of a flow mapping.
    FlowMapping,
    /// The key opened a single-pair mapping in a flow sequence.
    FlowSequence,
}

impl KeyError {
    /// Return the wording that identifies this error in the parser's message.
    const fn wording(self) -> &'static str {
        match self {
            Self::SimpleKey => "simple key expected",
            Self::MappingValue => "mapping values are not allowed",
            Self::FlowMapping => "while parsing a flow mapping",
            Self::FlowSequence => "while parsing a flow sequence",
        }
    }
}

/// An over-long key is excerpted whichever syntax error it causes.
#[rstest]
#[case::required("a: 1\nKEY: 2\n", KeyError::SimpleKey)]
#[case::first_at_top("KEY: 2\n", KeyError::MappingValue)]
#[case::first_nested("a:\n  KEY: 2\n", KeyError::MappingValue)]
#[case::in_a_list("a:\n  - KEY: 2\n", KeyError::MappingValue)]
#[case::flow_mapping("a: {KEY: 2}\n", KeyError::FlowMapping)]
#[case::flow_pair("a: [KEY: 2]\n", KeyError::FlowSequence)]
fn an_overlong_key_is_excerpted(#[case] template: &str, #[case] cause: KeyError) -> Result<()> {
    let admitted = template.replace("KEY", &"é".repeat(SIMPLE_KEY_LOOKAHEAD));
    ensure!(
        serde_saphyr::from_str::<ManifestValue>(&admitted).is_ok(),
        "a key at the limit should parse"
    );
    let refused = template.replace("KEY", &"é".repeat(SIMPLE_KEY_LOOKAHEAD + 1));
    let (message, source) = source_for(&refused)?;
    ensure!(
        message.contains(cause.wording()),
        "expected {cause:?}, got: {message}"
    );
    ensure!(
        matches!(source, YamlSource::Excerpt(_)),
        "an over-long key should be excerpted for {message}"
    );
    Ok(())
}

/// The same error keeps its whole context on a line too short to be a limit.
#[rstest]
#[case::at_the_limit(SIMPLE_KEY_LOOKAHEAD, false)]
#[case::over_the_limit(SIMPLE_KEY_LOOKAHEAD + 1, true)]
fn a_syntax_error_is_excerpted_only_on_an_overlong_line(
    #[case] length: usize,
    #[case] expected: bool,
) -> Result<()> {
    let (message, source) = source_for(&format!("a: b\n{}\nc: d\n", "é".repeat(length)))?;
    ensure!(
        message.contains(KeyError::SimpleKey.wording()),
        "unexpected error: {message}"
    );
    ensure!(
        matches!(source, YamlSource::Excerpt(_)) == expected,
        "a {length}-character line: excerpt should be {expected}"
    );
    Ok(())
}

/// Parse `yaml`, which must fail, and return the message and chosen source.
fn source_for(yaml: &str) -> Result<(String, YamlSource)> {
    let Err(err) = serde_saphyr::from_str::<ManifestValue>(yaml) else {
        return Err(anyhow!("expected the parser to reject the input"));
    };
    let location = err
        .location()
        .ok_or_else(|| anyhow!("the error has no location"))?;
    let line = usize::try_from(location.line())? - 1;
    let offset = yaml
        .split_inclusive('\n')
        .take(line)
        .map(str::len)
        .sum::<usize>();
    let source = YamlSource::for_error(&err, yaml, Some(&(offset, 1).into()));
    Ok((err.without_snippet().to_string(), source))
}

/// The window keeps to the span's line and cuts on character boundaries.
#[rstest]
#[case::short_line("ab\ncde\nfg", 4, "cde")]
#[case::crlf("ab\r\ncde\r\nfg", 5, "cde")]
#[case::first_line("abc", 0, "abc")]
fn window_stays_on_the_failing_line(
    #[case] text: &str,
    #[case] offset: usize,
    #[case] expected: &str,
) -> Result<()> {
    let (start, end) = window(text, &(offset, 1).into())
        .ok_or_else(|| anyhow!("the span lies inside the text"))?;
    ensure!(
        text.get(start..end) == Some(expected),
        "unexpected window {start}..{end}"
    );
    Ok(())
}

/// A long multibyte line is cut to the radius on both sides of the span.
#[test]
fn window_counts_characters_not_bytes() -> Result<()> {
    let side = "é".repeat(RADIUS * 3);
    let text = format!("{side}[{side}");
    let (start, end) = window(&text, &(side.len(), 1).into())
        .ok_or_else(|| anyhow!("the span lies inside the text"))?;
    let kept = format!("{}[{}", "é".repeat(RADIUS), "é".repeat(RADIUS));
    ensure!(
        text.get(start..end) == Some(kept.as_str()),
        "unexpected window {start}..{end}"
    );
    Ok(())
}

/// A line whose span sits far enough in that the window starts mid-line.
fn long_line() -> (String, SourceSpan) {
    let text = format!("first\n{}\nlast\n", around_span(RADIUS * 3));
    let offset = "first\n".len() + "é".len() * RADIUS * 3;
    (text, (offset, 1).into())
}

/// The multibyte text either side of the span on [`long_line`].
fn around_span(characters: usize) -> String {
    let side = "é".repeat(characters);
    format!("{side}[{side}")
}

/// Each source reports the line, byte column and data of what it returns.
///
/// Without context both place the span itself. With context the whole text
/// keeps miette's answer, every neighbouring line from the start of one, and
/// the excerpt starts mid-line, forty two-byte characters before the span.
#[rstest]
#[case::whole_span(YamlSource::Whole, 0, (1, RADIUS * 6), String::from("["))]
#[case::excerpt_span(YamlSource::Excerpt, 0, (1, RADIUS * 6), String::from("["))]
#[case::whole_context(YamlSource::Whole, 1, (0, 0), long_line().0)]
#[case::excerpt_context(YamlSource::Excerpt, 1, (1, RADIUS * 4), around_span(RADIUS))]
fn read_span_reports_position_and_data(
    #[case] wrap: fn(String) -> YamlSource,
    #[case] context: usize,
    #[case] position: (usize, usize),
    #[case] data: String,
) -> Result<()> {
    let (text, span) = long_line();
    let source = wrap(text);
    let shown = source.read_span(&span, context, context)?;
    ensure!(
        (shown.line(), shown.column()) == position && shown.data() == data.as_bytes(),
        "got line {}, column {}, {} bytes",
        shown.line(),
        shown.column(),
        shown.data().len()
    );
    Ok(())
}

/// A span starting past the text is refused by both sources.
#[rstest]
#[case::whole(YamlSource::Whole)]
#[case::excerpt(YamlSource::Excerpt)]
fn read_span_refuses_a_span_beyond_the_text(#[case] wrap: fn(String) -> YamlSource) -> Result<()> {
    let source = wrap(String::from("a: b\n"));
    for context in [0, 1] {
        ensure!(
            source.read_span(&(9, 1).into(), context, context).is_err(),
            "a span beyond the text was answered with {context} context lines"
        );
    }
    Ok(())
}

/// The end of the text is a position; anything later is not.
#[test]
fn window_ends_at_the_text() -> Result<()> {
    ensure!(
        window("abc", &(3, 1).into()) == Some((0, 3)),
        "an end-of-file span keeps the final line"
    );
    ensure!(
        window("abc", &(4, 0).into()).is_none(),
        "a span starting past the text has no window"
    );
    Ok(())
}

/// A renderer accepts a window that stops short of the span's line break.
#[rstest]
#[case::end_of_line("abc\ndef\n", 3, 1)]
#[case::across_a_break("abc\r\ndef\n", 1, 6)]
fn renders_a_span_touching_a_line_break(
    #[case] text: &str,
    #[case] offset: usize,
    #[case] length: usize,
) -> Result<()> {
    let span: SourceSpan = (offset, length).into();
    ensure!(
        window(text, &span) == Some((0, 3)),
        "the window should stop at the line break"
    );
    let report = miette::Report::new(
        miette::MietteDiagnostic::new("limit").with_label(miette::LabeledSpan::at(span, "here")),
    )
    .with_source_code(YamlSource::Excerpt(text.to_owned()));
    let mut rendered = String::new();
    miette::GraphicalReportHandler::new().render_report(&mut rendered, report.as_ref())?;
    ensure!(
        rendered.contains("abc") && !rendered.contains("def"),
        "unexpected rendering: {rendered}"
    );
    Ok(())
}

/// Lines of multibyte text joined by every kind of line break.
fn manifest_text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => "[a \\[é€𝄞]{1,60}",
        1 => Just(String::from("\n")),
        1 => Just(String::from("\r")),
        1 => Just(String::from("\r\n")),
    ];
    prop::collection::vec(piece, 0..12).prop_map(|pieces| pieces.concat())
}

proptest! {
    /// The window is the widest run of one line within the radius.
    #[test]
    fn window_is_bounded_and_maximal(
        text in manifest_text(),
        first in any::<prop::sample::Index>(),
        second in any::<prop::sample::Index>(),
    ) {
        let boundaries: Vec<usize> = (0..=text.len())
            .filter(|&index| text.is_char_boundary(index))
            .collect();
        let offset = *first.get(&boundaries);
        let following: Vec<usize> = boundaries.iter().copied().filter(|&end| end >= offset).collect();
        let length = second.get(&following) - offset;
        let Some((start, end)) = window(&text, &(offset, length).into()) else {
            return Err(TestCaseError::fail("an in-range span has no window"));
        };
        prop_assert!(start <= offset && offset <= end, "{start}..{end} misses {offset}");
        let (Some(shown), Some(before), Some(after)) =
            (text.get(start..end), text.get(..start), text.get(end..))
        else {
            return Err(TestCaseError::fail("the window splits a character"));
        };
        let is_line_break = |c: char| c == '\n' || c == '\r';
        prop_assert!(!shown.contains(is_line_break), "a line break in {shown:?}");
        let leading = text.get(start..offset).map_or(0, |s| s.chars().count());
        let trailing = text.get(offset..end).map_or(0, |s| s.chars().count());
        prop_assert!(leading <= RADIUS, "{leading} characters before the span");
        prop_assert!(trailing <= length + RADIUS, "{trailing} characters from the span");
        prop_assert!(
            leading == RADIUS || before.chars().next_back().is_none_or(is_line_break),
            "the window could start before {start}"
        );
        prop_assert!(
            trailing == length + RADIUS || after.chars().next().is_none_or(is_line_break),
            "the window could end after {end}"
        );
    }
}
