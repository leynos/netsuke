//! Unit tests for POSIX heredoc delimiter interpolation and comment boundaries.

mod case;
mod delimiter_words;
mod escaped_delimiters;
mod support;

use super::super::{
    BindingCharge, CommandBindings, INS_TOKEN, IrGenError, OUTS_TOKEN, RecipeExpansionBudget,
    RecipeShell, interpolate_command_with_bindings, interpolate_script_with_bindings,
};
use super::{HeredocRenderError, PosixCharacter, PosixLexicalState};

use camino::Utf8PathBuf;
use rstest::rstest;
use support::*;

/// Signature shared by the POSIX command and script interpolators.
type Interpolator =
    fn(&str, &CommandBindings, &mut RecipeExpansionBudget) -> Result<String, IrGenError>;

/// Reject a delimiter marker preceded by an active escape in either traversal.
///
/// A single backslash escapes nothing once the marker is replaced, because the
/// replacement's first character decides what the backslash modifies. Both an
/// unquoted and a double-quoted delimiter word must fail closed.
#[rstest]
#[case::unquoted(format!("cat <<\\{OUTS_TOKEN}\nbody\n\\output"))]
#[case::double_quoted(format!("cat <<\"\\{OUTS_TOKEN}\"\nbody\n\\output"))]
fn delimiter_markers_after_an_active_escape_are_rejected(#[case] template: String) {
    let bindings = bindings();
    for lowering in [
        interpolate_script_with_bindings
            as fn(&str, &CommandBindings, &mut RecipeExpansionBudget) -> Result<String, IrGenError>,
        interpolate_command_with_bindings,
    ] {
        let error = lowering(&template, &bindings, &mut RecipeExpansionBudget::default())
            .expect_err("a delimiter marker after an active escape must fail closed");
        assert!(
            matches!(
                error,
                IrGenError::InvalidCommand { ref command, .. } if command == &template
            ),
            "unexpected error: {error:?}"
        );
    }
}

/// Keep accepting escaped delimiter backslashes that form a pair.
///
/// The pair is copied into the rendered delimiter, the body stays inert, and
/// interpolation resumes once the terminator line ends it.
#[rstest]
#[case::paired_backslashes(
    format!("cat <<\\\\{OUTS_TOKEN}\nbody ' \\ {INS_TOKEN}\n\\output\necho {INS_TOKEN}"),
    format!("cat <<\\\\output\nbody ' \\ {INS_TOKEN}\n\\output\necho input")
)]
#[case::single_quoted(
    format!("cat <<'\\{OUTS_TOKEN}'\nbody ' \\ {INS_TOKEN}\n\\output\necho {INS_TOKEN}"),
    format!("cat <<'\\output'\nbody ' \\ {INS_TOKEN}\n\\output\necho input")
)]
fn escaped_delimiter_backslashes_keep_markers_eligible(
    #[case] template: String,
    #[case] expected: String,
) {
    assert_eq!(
        interpolate_script_with_bindings(
            &template,
            &bindings(),
            &mut RecipeExpansionBudget::default()
        )
        .expect("an escaped delimiter backslash must keep the marker eligible"),
        expected
    );
}

/// Verify escaped quotes do not change the marker context in a heredoc delimiter.
#[test]
fn escaped_heredoc_delimiter_quotes_preserve_marker_context() {
    let bindings = CommandBindings::new(
        &[Utf8PathBuf::from("input")],
        &[Utf8PathBuf::from("x$y")],
        RecipeShell::Posix,
    );
    let template = format!("cat <<\\\"{OUTS_TOKEN}\nbody\n\"x$y");
    assert_eq!(
        interpolate_script_with_bindings(
            &template,
            &bindings,
            &mut RecipeExpansionBudget::default()
        )
        .expect("escaped delimiter quote must not select double-quoted encoding"),
        "cat <<\\\"x'$y'\nbody\n\"x$y"
    );
}

/// Verify heredoc declarations preserve each queued body before later lowering.
#[test]
fn multiple_heredoc_bodies_preserve_marker_literals() {
    let bindings = CommandBindings::new(
        &[Utf8PathBuf::from("input path")],
        &[Utf8PathBuf::from("output path")],
        RecipeShell::Posix,
    );
    let template = format!(
        "cat <<FIRST <<'SECOND'\nfirst ' {INS_TOKEN}\nFIRST\nsecond \" {OUTS_TOKEN}\nSECOND\necho \"{INS_TOKEN}\""
    );
    let expected = format!(
        "cat <<FIRST <<'SECOND'\nfirst ' {INS_TOKEN}\nFIRST\nsecond \" {OUTS_TOKEN}\nSECOND\necho \"input path\""
    );
    assert_eq!(
        interpolate_script_with_bindings(
            &template,
            &bindings,
            &mut RecipeExpansionBudget::default()
        )
        .expect("each heredoc body must remain literal"),
        expected
    );
}

/// Verify a non-separator before `#` cannot hide a later quote transition.
///
/// POSIX shells end a word only at blank, newline, or an operator. A no-break
/// space is word data, so the quote after `#` stays executable and must open a
/// double-quoted region for the marker on the next line. Treating it as
/// whitespace would skip that transition and encode the path as unquoted text,
/// which the real double-quoted region would execute.
#[rstest]
#[case::no_break_space('\u{00a0}')]
#[case::ideographic_space('\u{3000}')]
#[case::em_space('\u{2003}')]
#[case::next_line('\u{0085}')]
#[case::carriage_return('\r')]
#[case::vertical_tab('\u{000b}')]
#[case::form_feed('\u{000c}')]
#[case::non_ascii_word_letter('\u{00e9}')]
fn non_ascii_whitespace_before_hash_preserves_executable_quote_context(#[case] character: char) {
    let (template, expected) = executable_quote_case(&format!("echo x{character}"));
    assert_output(
        &template,
        &expected,
        "a non-separator before '#' must keep the later quote executable",
        Interpolators::Both,
    );
}

/// Verify each POSIX separator lets `#` start an inert comment.
///
/// The comment carries a marker and an unmatched quote; a scanner that ends
/// the comment early would treat either as executable syntax and mis-encode
/// the double-quoted marker on the following line.
#[rstest]
#[case::space("echo x ")]
#[case::tab("echo x\t")]
#[case::newline("echo x\n")]
#[case::beginning_of_input("")]
#[case::semicolon("echo x;")]
#[case::ampersand("echo x&")]
#[case::pipe("echo x|")]
#[case::subshell_open("echo x(")]
#[case::subshell_close("echo x)")]
#[case::input_redirect("echo x<")]
#[case::output_redirect("echo x>")]
fn posix_separators_before_hash_start_inert_comments(#[case] prefix: &str) {
    let (template, expected) = inert_comment_case(prefix, None);
    assert_output(
        &template,
        &expected,
        "a comment after a separator must stay inert",
        Interpolators::ScriptOnly,
    );
}

/// Verify a closing substitution delimiter keeps `#` in the surrounding word.
///
/// After `$()` or `$(( ))`, the closing `)` is still part of the word, so `#`
/// does not begin a comment. A scanner that treated it as a separator would
/// skip the quote on the same line and encode the marker for the wrong
/// context, letting a quote-bearing path escape its double-quoted region.
#[rstest]
#[case::command_substitution("echo $(printf x)")]
#[case::arithmetic_expansion("echo $((1 + 2))")]
fn substitution_close_before_hash_preserves_executable_quote_context(#[case] prefix: &str) {
    let (template, expected) = executable_quote_case(prefix);
    assert_output(
        &template,
        &expected,
        "a closing substitution delimiter must keep '#' in the word",
        Interpolators::Both,
    );
}

/// Verify a subshell closer still delimits the word before `#`.
///
/// A `)` that closes a subshell is an operator rather than part of a word, so
/// `#` after it begins an inert comment. A quote inside that comment must not
/// change the encoding of a marker on the following line.
#[test]
fn subshell_close_before_hash_starts_inert_comment() {
    let (template, expected) = inert_comment_case("(echo x)", None);
    assert_output(
        &template,
        &expected,
        "a subshell closer must still begin a comment",
        Interpolators::ScriptOnly,
    );
}

/// Verify an inner group closer inside `$()` still begins a comment.
///
/// The `)` that closes the subshell rather than the substitution is an
/// operator within the substitution, so `#` after it makes the rest of that
/// line inert. The substitution's own `)` on the next line then closes it.
/// The comment deliberately carries an unmatched `'`, which is what exposes a
/// scanner that ended the comment early. That apostrophe is also why the case
/// runs through the script traversal alone: the command traversal validates
/// its output with `shlex`, and `shlex` reads the apostrophe as an opening
/// quote and rejects the template before the scanner's result can be observed.
#[test]
fn inner_group_close_inside_substitution_starts_inert_comment() {
    let (template, expected) = inert_comment_case("echo $( (echo x)", Some(")"));
    assert_output(
        &template,
        &expected,
        "a group closer inside a substitution must begin a comment",
        Interpolators::ScriptOnly,
    );
}

/// Reject an escaped delimiter declaration before writing any output text.
///
/// The tracker parses and renders one declaration into the caller's output
/// buffer. A marker after an active escape must return before that buffer is
/// extended, so no rendered path text can reach the executable script.
#[test]
fn a_rejected_delimiter_declaration_writes_no_path_text() {
    let bindings = CommandBindings::new(
        &[Utf8PathBuf::from(HOSTILE_PATH)],
        &[Utf8PathBuf::from("output")],
        RecipeShell::Posix,
    );
    let template = format!("cat <<\\{INS_TOKEN}");
    let chars: Vec<char> = template.chars().collect();
    let operator = template.chars().take_while(|ch| *ch != '<').count();
    let mut output = String::new();
    let mut state = PosixLexicalState::new();
    let mut character = PosixCharacter {
        chars: &chars,
        pos: operator,
        ch: '<',
        output: &mut output,
    };

    let mut budget = RecipeExpansionBudget::default();
    let result = state.append_heredoc_declaration(
        &mut character,
        BindingCharge {
            bindings: &bindings,
            budget: &mut budget,
        },
    );

    assert!(
        matches!(result, Err(HeredocRenderError::Escape(_))),
        "the declaration must be rejected before rendering"
    );
    assert!(
        output.is_empty(),
        "a rejected declaration must not extend the output buffer"
    );
    assert!(
        !output.contains(HOSTILE_PATH),
        "no path text may reach the executable script"
    );
}

/// Verify a non-ASCII character keeps a heredoc delimiter word intact.
///
/// The delimiter is `EOF` followed by a no-break space and `X`, so the body
/// line `EOF` does not terminate it and the marker inside the body stays
/// literal. A scanner that ended the delimiter at the no-break space would
/// close the body early and interpolate that marker as executable text.
#[test]
fn non_ascii_delimiter_character_keeps_heredoc_body_inert() {
    let bindings = CommandBindings::new(
        &[Utf8PathBuf::from("$(touch injected)")],
        &[Utf8PathBuf::from("output")],
        RecipeShell::Posix,
    );
    let template = format!("cat <<EOF\u{00a0}X\nEOF\n{INS_TOKEN}\nEOF\u{00a0}X\n");

    assert_eq!(
        interpolate_script_with_bindings(
            &template,
            &bindings,
            &mut RecipeExpansionBudget::default()
        )
        .expect("a heredoc delimiter containing word data must keep its body inert"),
        template
    );
}
