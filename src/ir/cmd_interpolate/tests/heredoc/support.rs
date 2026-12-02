//! Shared helpers for the POSIX heredoc lowering tests.
//!
//! Every heredoc rule is stated once and checked through both recipe
//! traversals, so the helpers that build bindings and compare lowerings live
//! here rather than in one of the test modules that use them.

use super::super::*;

/// Lower one template through both recipe traversals with a fresh budget.
///
/// Both traversals run against the same prepared bindings, so sharing one
/// budget models the single lowering pass that would execute the recipe.
pub(super) fn lower_both(
    template: &str,
    bindings: &CommandBindings,
) -> [Result<String, IrGenError>; 2] {
    let mut budget = RecipeExpansionBudget::default();
    let command = substitute(
        template,
        BindingCharge {
            bindings,
            budget: &mut budget,
        },
    );
    let script = substitute_script(
        template,
        BindingCharge {
            bindings,
            budget: &mut budget,
        },
    );
    [command, script]
}

/// Wrap recipe text so the shared helpers take named domain values.
///
/// Keeping the template distinct from its expected lowering stops the two from
/// being passed in the wrong order, which no assertion message could catch.
#[derive(Clone, Copy)]
pub(super) struct Recipe<'a>(pub(super) &'a str);

/// Path whose unquoted encoding differs from its double-quoted encoding.
///
/// The semicolon is safe only when the unquoted encoder has closed the word
/// with single quotes. The double-quoted encoding escapes quotes, dollars,
/// backticks, and backslashes but leaves a semicolon bare, so inserting that
/// form outside quotes would run the embedded commands.
pub(super) const HOSTILE_PATH: &str = "x\"; touch injected; echo \"y";

/// The encoding an unquoted insertion site requires for [`HOSTILE_PATH`].
pub(super) const HOSTILE_UNQUOTED: &str = "x'\"; touch injected; echo \"y'";

/// The exact text both traversals must produce, and the rule it demonstrates.
pub(super) struct Lowering<'a> {
    /// The text every traversal must lower the recipe to.
    pub(super) text: &'a str,
    /// The rule named in a failure message.
    pub(super) rule: &'a str,
}

/// Assert that both POSIX traversals lower `recipe` to exactly `lowering.text`.
///
/// The `command:` and `script:` routes share these heredoc rules, so every case
/// is stated once and checked through both. One set of bindings serves them
/// all: a template that carries no marker never reads the bound paths.
pub(super) fn assert_both_traversals_lower(recipe: Recipe<'_>, lowering: &Lowering<'_>) {
    let bindings = CommandBindings::new(
        &[Utf8PathBuf::from("input")],
        &[Utf8PathBuf::from("output")],
        RecipeShell::Posix,
    );
    assert_both_traversals_lower_with(recipe, &bindings, lowering);
}

/// Assert a declared heredoc keeps its body token and lowers the later marker.
///
/// The expectation is derived from the template rather than retyped beside it,
/// so the recipe is stated once and the two can never drift apart. Keeping the
/// input token in the body is the whole point of the case: a tracker that lost
/// the declaration would substitute the bound path there instead.
pub(super) fn assert_declaration_keeps_its_body(template: &str, rule: &str) {
    let expected = template.replace(OUTS_TOKEN, "output");
    assert_both_traversals_lower(
        Recipe(template),
        &Lowering {
            text: &expected,
            rule,
        },
    );
}

/// Assert both traversals lower `recipe` to `lowering.text` with `bindings`.
///
/// Cases whose result depends on the bound paths supply their own bindings;
/// the shared default above covers the rest.
pub(super) fn assert_both_traversals_lower_with(
    recipe: Recipe<'_>,
    bindings: &CommandBindings,
    lowering: &Lowering<'_>,
) {
    let mut budget = RecipeExpansionBudget::default();
    let command = substitute(
        recipe.0,
        BindingCharge {
            bindings,
            budget: &mut budget,
        },
    );
    let script = substitute_script(
        recipe.0,
        BindingCharge {
            bindings,
            budget: &mut budget,
        },
    );
    for result in [command, script] {
        let lowered = result.expect(lowering.rule);
        assert_eq!(lowered, lowering.text, "{}", lowering.rule);
    }
}

/// Build bindings whose paths expose a wrong quote-context encoding.
///
/// Both positions carry the hostile path so a marker placed after a heredoc
/// body reveals whether the traversal still believes the shell is inside the
/// multiline argument's quotes.
pub(super) fn hostile_bindings() -> CommandBindings {
    CommandBindings::new(
        &[Utf8PathBuf::from(HOSTILE_PATH)],
        &[Utf8PathBuf::from(HOSTILE_PATH)],
        RecipeShell::Posix,
    )
}

/// Assert both traversals reject a recipe with the expected English reason.
///
/// Share the traversal and locale setup within the heredoc test group. Each
/// case supplies its shell, bounded reason fragment, and failed expectation;
/// neither traversal may accept the recipe or report an unrelated rejection.
pub(super) fn assert_both_traversals_reject(
    recipe: Recipe<'_>,
    shell: RecipeShell,
    reason: &str,
    rule: &str,
) {
    let _en_localizer = test_support::en_localizer();
    let bindings = CommandBindings::new(&[], &[], shell);
    let mut budget = RecipeExpansionBudget::default();
    let command = substitute(
        recipe.0,
        BindingCharge {
            bindings: &bindings,
            budget: &mut budget,
        },
    );
    let script = substitute_script(
        recipe.0,
        BindingCharge {
            bindings: &bindings,
            budget: &mut budget,
        },
    );
    for result in [command, script] {
        let error = result.expect_err(rule);
        assert!(
            matches!(error, IrGenError::InvalidCommand { .. }),
            "{rule}: expected an invalid-command error, got {error:?}"
        );
        assert!(
            error.to_string().contains(reason),
            "{rule}: the diagnostic must contain {reason:?}: {error}"
        );
    }
}
