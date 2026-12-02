//! Unit tests for `case` keywords behind a compound-command prefix.
//!
//! Bash keeps a command position open after the `time` options and after a
//! `coproc` name, so a `case` written there is the command word of the
//! substitution even though it is not the first. These cases pin the forms the
//! tracker models and the fail-closed boundary for the forms it cannot read.

use super::super::*;

use rstest::rstest;

// Verify a `case` behind a compound-command prefix keeps the substitution open.
//
// Bash keeps a command position open after the `time` options and after a
// `coproc` name, so the `case` written there is the substitution's command word
// even though it is not the first. A tracker that completes the command at the
// prefix reads the pattern terminator as the substitution closer and lowers the
// arm's marker for the enclosing double-quote context. Each case names one
// prefix spelling: `time` with an option, `coproc` with a name, and a quoted
// `coproc` name or a keyword hidden behind a line continuation, which the word
// tracker cannot read and the fail-closed guard must reject instead.
#[rstest]
#[case::time_option(
    "time -p case x in x) echo {INS_TOKEN} ;; esac)",
    "a marker in a time-prefixed case arm must stay protected"
)]
#[case::coproc_name(
    "coproc jobs case x in x) echo {INS_TOKEN} ;; esac)",
    "a marker in a named coproc's case arm must stay protected"
)]
#[case::quoted_coproc_name(
    "coproc \"jobs\" case x in x) echo {INS_TOKEN} ;; esac)",
    "a case behind a quoted coproc name must fail closed"
)]
#[case::continued_case_keyword(
    "coproc \"jobs\" c\\\nase x in x) echo {INS_TOKEN} ;; esac)",
    "a line-continued case header behind a quoted coproc name must fail closed"
)]
#[case::continued_in_keyword(
    "coproc \"jobs\" case x i\\\nn x) echo {INS_TOKEN} ;; esac)",
    "a line-continued case header behind a quoted coproc name must fail closed"
)]
#[case::escaped_backslash(
    "coproc \"jobs\" case \\\\\nin x) echo {INS_TOKEN} ;; esac)",
    "an escaped backslash must not hide the header from the guard"
)]
fn case_behind_a_compound_command_prefix_keeps_the_substitution_open(
    #[case] substitution: &str,
    #[case] context: &str,
) {
    let template = format!("echo \"$({substitution})\"").replace("{INS_TOKEN}", INS_TOKEN);
    let bindings = hostile_bash_bindings();

    for interpolate in both_interpolators() {
        let error = interpolate(&template, &bindings, &mut RecipeExpansionBudget::default())
            .expect_err(context);
        assert!(
            matches!(error, IrGenError::InvalidCommand { .. }),
            "the marker must not be lowered for the outer quote context: {error:?}"
        );
    }
}

// Verify a `coproc` simple command's `esac` still ends the case.
//
// When no compound command follows `coproc`, the next word is that coprocess's
// command rather than a name, but Bash still reads the following `esac` as the
// case terminator: `case x in x) coproc printf esac` is accepted, and the `)`
// that follows closes the substitution. Keeping command position open after the
// command word is therefore what matches the shell here, and the marker after
// the substitution must lower as ordinary outer text.
#[test]
fn coproc_simple_command_keeps_the_case_terminator_a_keyword() {
    let template = format!("echo \"$(case x in x) coproc printf esac)\" {OUTS_TOKEN}");
    let expected = "echo \"$(case x in x) coproc printf esac)\" output";

    for interpolate in both_interpolators() {
        assert_eq!(
            interpolate(
                &template,
                &bash_bindings(),
                &mut RecipeExpansionBudget::default()
            )
            .expect("Bash accepts this case and closes the substitution after it"),
            expected,
            "the marker after the real closer must lower to its path"
        );
    }
}

// Verify a word `coproc` cannot read keeps command position inside the case.
//
// Two spellings hide the command word from the tracker. Only the first word
// after `coproc` fills the name slot, so the arguments of the command that
// follows are ordinary data: a tracker that re-armed the slot on every argument
// let the argument `esac` close the case early, and the following pattern
// terminator then closed the substitution. Separately, Bash recognizes a
// reserved word only when it is genuinely unquoted and unescaped, and only
// where a pattern would start, so the pattern-text spellings below must not
// close the construct either.
//
// In both groups a misread closer would lower the next arm's marker for the
// enclosing double quotes, so every row must fail closed. A backslash-newline
// pair is spliced before tokenizing, so only a quote or an escape of a real
// character makes the word pattern text; that continued spelling is pinned by
// the closer test below.
#[rstest]
#[case::coproc_argument_spells_esac(
    "case y in x) coproc printf x esac ;; y) printf %s {INS_TOKEN} ;; esac)",
    "the arguments after a coproc's command word are ordinary data"
)]
#[case::coproc_group_after_keyword(
    "case y in x) coproc (echo case) esac ;; y) printf %s {INS_TOKEN} ;; esac)",
    "a group after the coproc keyword leaves the name slot empty"
)]
#[case::quoted_suffix(
    "case x in esac\"\") printf %s {INS_TOKEN} ;; esac)",
    "a quoted suffix makes `esac` pattern text"
)]
#[case::leading_quote(
    "case x in \"\"esac) printf %s {INS_TOKEN} ;; esac)",
    "a leading quote makes `esac` pattern text"
)]
#[case::escaped_letter(
    "case x in e\\sac) printf %s {INS_TOKEN} ;; esac)",
    "an escaped letter makes `esac` pattern text"
)]
#[case::alternative(
    "case x in x|esac) printf %s {INS_TOKEN} ;; esac)",
    "`esac` after an alternative separator is pattern text"
)]
#[case::esac_subject_alternative(
    "case esac in x|esac) printf %s {INS_TOKEN} ;; esac)",
    "a subject spelled `esac` stays data when followed by an alternative"
)]
#[case::extglob_group(
    "case x in @(case)) printf %s {INS_TOKEN} ;; esac)",
    "an extglob group is pattern text"
)]
#[case::quoted_esac_in_arm(
    "case x in x) esac\"\" foo ;; y) printf %s {INS_TOKEN} ;; esac)",
    "a quoted `esac` in an arm is an ordinary command word"
)]
#[case::escaped_coproc(
    "case y in x) \\coproc esac ;; y) printf %s {INS_TOKEN} ;; esac)",
    "an escaped `coproc` is an ordinary command word"
)]
#[case::escaped_time(
    "case y in x) \\time esac ;; y) printf %s {INS_TOKEN} ;; esac)",
    "an escaped `time` is an ordinary command word"
)]
fn unreadable_words_keep_the_substitution_open(#[case] substitution: &str, #[case] context: &str) {
    let template = format!("echo \"$({substitution})\"").replace("{INS_TOKEN}", INS_TOKEN);
    let bindings = hostile_bash_bindings();

    for interpolate in both_interpolators() {
        let error = interpolate(&template, &bindings, &mut RecipeExpansionBudget::default())
            .expect_err("a marker in the arm must stay encoded for the substitution");
        assert!(
            matches!(error, IrGenError::InvalidCommand { .. }),
            "{context}: the marker must not be lowered for the outer quote context: {error:?}"
        );
        assert!(
            interpolate(
                &template,
                &bash_bindings(),
                &mut RecipeExpansionBudget::default()
            )
            .is_err(),
            "{context}: a marker inside the substitution must stay inside it"
        );
    }
}

// Verify line continuations keep their shell meaning around `case`.
//
// Bash deletes a backslash-newline pair before tokenizing, so `es\<newline>ac`
// is the construct's terminator rather than pattern text. Treating every escape
// as non-literal would leave the construct open past the real closer and reject
// a marker that the shell reads as ordinary outer text. Conversely, the guard
// still needs a whole-word `in` after the keyword, so argument data that merely
// spells the keyword with a continuation must keep interpolating.
#[rstest]
#[case::continued_esac(
    format!("echo \"$(case x in x) printf y ;; es\\\nac)\" {OUTS_TOKEN}"),
    "echo \"$(case x in x) printf y ;; es\\\nac)\" output".to_owned(),
    "Bash reads the continued esac as the case terminator"
)]
#[case::continued_case_argument(
    format!("echo \"$(echo c\\\nase)\" {OUTS_TOKEN}"),
    "echo \"$(echo c\\\nase)\" output".to_owned(),
    "continued argument data must not fail closed"
)]
fn continued_case_tokens_keep_their_shell_meaning(
    #[case] template: String,
    #[case] expected: String,
    #[case] expectation: &str,
) {
    let bindings = bash_bindings();

    for interpolate in both_interpolators() {
        assert_eq!(
            interpolate(&template, &bindings, &mut RecipeExpansionBudget::default())
                .expect(expectation),
            expected,
            "the marker after the substitution must lower to its path"
        );
    }
}

// Verify `case` passed as an argument is not mistaken for a construct.
//
// The fail-closed check needs a whole-word `in` after the keyword, because the
// shell requires one before the first pattern terminator. Without that
// requirement, ordinary argument data such as `echo case` would be rejected
// even though no substitution boundary was ever in question.
#[test]
fn case_argument_without_a_construct_is_accepted() {
    let template = "echo \"$(echo case)\"";
    for interpolate in both_interpolators() {
        assert_eq!(
            interpolate(template, &bindings(), &mut RecipeExpansionBudget::default())
                .expect("a 'case' argument with no construct must be accepted"),
            template,
            "argument data must not fail closed: {template}"
        );
    }
}

// Verify a `time`-prefixed case without markers is still interpolated.
//
// Crossing a `time` option or a `coproc` name must only extend command
// position. A substitution with no marker keeps its text, so recognizing the
// prefix cannot reject a supported script.
#[rstest]
#[case::time_option("echo \"$(time -p case x in x) printf y ;; esac)\"")]
#[case::coproc_name("echo \"$(coproc jobs case x in x) printf y ;; esac)\"")]
fn prefixed_case_substitution_without_markers_is_accepted(#[case] template: &str) {
    let bindings = hostile_bash_bindings();
    for interpolate in both_interpolators() {
        assert_eq!(
            interpolate(template, &bindings, &mut RecipeExpansionBudget::default())
                .expect("a time- or coproc-prefixed case is supported Bash syntax"),
            template,
            "the prefixed case substitution must be left unchanged: {template}"
        );
    }
}

// Verify a marker after a prefixed case substitution is lowered normally.
//
// Recognizing the `time` option and the `coproc` name must end at the real
// closer, so the marker that follows is ordinary outer text. Falling back to
// the fail-closed guard here would reject a supported recipe: the guard exists
// for keywords the tracker cannot place, not for the forms it models.
#[rstest]
#[case::time_option("time -p case x in x) printf y ;; esac")]
#[case::coproc_name("coproc jobs case x in x) printf y ;; esac")]
fn marker_after_a_prefixed_case_substitution_is_lowered(#[case] substitution: &str) {
    let template = format!("echo \"$({substitution})\" {OUTS_TOKEN}");
    let expected = format!("echo \"$({substitution})\" output");
    let bindings = bash_bindings();

    for interpolate in both_interpolators() {
        assert_eq!(
            interpolate(&template, &bindings, &mut RecipeExpansionBudget::default())
                .expect("a marker after a prefixed case substitution must be lowered"),
            expected,
            "the marker must lower to its path after the real closer"
        );
    }
}
