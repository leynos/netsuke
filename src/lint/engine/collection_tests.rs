//! Check the command's collection allowance through every collection pass.

use rstest::rstest;

use super::{Analysis, collect};
use crate::ir::BuildGraph;
use crate::lint::collection::{Budget, Refusal};
use crate::lint::document::Document;
use crate::lint::policy::Policy;
use crate::lint::rule::Category;
use crate::manifest;
use crate::recipe_shell::RecipeShell;

/// One finding from each collection pass: a suppressed stage finding, then a
/// directive finding that ignores usage counts and one that reads them.
const EVERY_PASS: &str = concat!(
    "netsuke_version: \"1.0.0\"\n",
    "targets:\n",
    "  # netsuke-lint: allow bashism\n",
    "  - name: used\n",
    "    script: |\n",
    "      [[ -f in ]]\n",
    "  # netsuke-lint: allow background-job -- nothing detaches here\n",
    "  - name: unused\n",
    "    script: |\n",
    "      echo ok\n",
);

/// The raw messages of `EVERY_PASS`, in the order collection admits them.
const RAW_MESSAGES: [&str; 3] = [
    "target `used` `script` uses `[[`, which `/bin/sh` does not promise; use `[` with POSIX operators",
    "lint directive states no reason",
    "lint directive for `background-job` suppressed no finding",
];

/// The allowance is inclusive, counts suppressed findings and both directive
/// passes, and a refusal leaves nothing to publish.
#[rstest]
#[case::exact_fit(3, 0, None)]
#[case::second_directive_pass_refused(2, 0, Some(Refusal::Count))]
#[case::first_directive_pass_refused(1, 0, Some(Refusal::Count))]
#[case::one_text_byte_short(3, 1, Some(Refusal::Text))]
fn collection_charges_every_pass(
    #[case] findings: usize,
    #[case] shortfall: usize,
    #[case] refusal: Option<Refusal>,
) {
    let text: usize = RAW_MESSAGES.iter().map(|message| message.len()).sum();
    let document = Document::parse(EVERY_PASS.to_owned()).expect("fixture should index");
    let parsed = manifest::from_str(EVERY_PASS).expect("fixture should parse");
    let graph = BuildGraph::from_manifest_for_shell(&parsed, RecipeShell::Posix)
        .expect("fixture should lower");
    // Only the categories the fixture was written for may contribute.
    let others: Vec<String> = Category::ALL
        .into_iter()
        .filter(|category| {
            !matches!(
                category,
                Category::Portability | Category::Determinism | Category::Suppression
            )
        })
        .map(|category| format!("{}=off", category.as_str()))
        .collect();
    let policy = Policy::resolve(&others).expect("selectors should resolve");
    let mut budget = Budget::with_limits(findings, (text - shortfall) as u64);

    let outcome = collect(
        &Analysis {
            document: &document,
            manifest: &parsed,
            graph: &graph,
        },
        &policy,
        Some(&mut budget),
    );

    assert_eq!(budget.refusal(), refusal, "first refusal");
    let published: Vec<&str> = outcome
        .findings
        .iter()
        .map(|found| found.message.as_str())
        .collect();
    let [_, without_reason, unused] = RAW_MESSAGES;
    let expected = if refusal.is_none() {
        vec![without_reason, unused]
    } else {
        Vec::new()
    };
    assert_eq!(published, expected, "complete report or none");
    assert_eq!(
        outcome.suppressed,
        usize::from(refusal.is_none()),
        "suppressed findings"
    );
}
