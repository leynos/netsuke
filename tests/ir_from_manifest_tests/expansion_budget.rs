//! Delayed expansion-budget coverage for script recipes.
//!
//! A script's heredoc delimiter word is rendered through the same binding
//! encoder as command text. These cases drive that path through the hidden
//! limits-aware graph constructor so the delimiter append is charged against
//! the shared ceiling rather than bypassing it.

use super::*;

/// A marker in a heredoc delimiter word is charged before it is rendered.
#[test]
fn script_heredoc_delimiter_binding_draws_from_the_expansion_budget() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    script: |\n",
        "      cat <<{{ outs }}\n",
        "      body\n",
        "      {{ outs }}\n",
    );
    let manifest = manifest::from_str(yaml).expect("the script manifest must parse");
    let limits = manifest::ManifestBudgetLimits {
        rendered_manifest_bytes: 2,
        ..manifest::ManifestBudgetLimits::default()
    };
    let error =
        BuildGraph::from_manifest_for_shell_with_limits(&manifest, RecipeShell::Posix, &limits)
            .expect_err("the heredoc delimiter binding must exceed a two-byte ceiling");
    assert!(
        matches!(
            error,
            IrGenError::RecipeExpansionBudgetExceeded { limit: 2, .. }
        ),
        "unexpected error for the delimiter binding: {error:?}"
    );
}
