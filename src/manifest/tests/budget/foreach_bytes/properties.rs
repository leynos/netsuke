//! Property cases for the aggregate expansion-byte allowance.
//!
//! The admission boundary is exact: an expansion is admitted at the charge of
//! its retained items and refused one byte below it. Generating source sizes,
//! item shapes, iterator lengths, and `when` outcomes shows the filtered items
//! never contribute bytes and the shared allowance never drifts.

use super::{exhaustion_kind, expand_fixture, minimal_admitted_bytes, target_map};
use crate::manifest::{
    budget::{ManifestBudgetKind, retained_size},
    expand::retained_value,
};
use anyhow::{Context, Result};
use minijinja::{Environment, value::Value};
use proptest::prelude::*;

/// One generated `foreach` fixture and the charge its expansion should make.
#[derive(Clone, Debug)]
struct Fixture {
    /// Holds the length of every generated item string.
    item_len: usize,
    /// Holds how many values the iterator yields.
    item_count: usize,
    /// Holds how many leading items satisfy the generated `when` expression.
    kept: usize,
    /// Holds the filler length that varies the source mapping's size.
    command_len: usize,
}

impl Fixture {
    /// Render the generated target entry.
    fn yaml(&self) -> String {
        let item = self.item_text();
        let items = std::iter::repeat_n(format!("'{item}'"), self.item_count)
            .collect::<Vec<_>>()
            .join(", ");
        let filler = "y".repeat(self.command_len);
        format!(
            concat!(
                "targets:\n",
                "  - name: '{{{{ item }}}}'\n",
                "    foreach: [{items}]\n",
                "    when: 'index < {kept}'\n",
                "    command: 'echo {filler}'\n",
            ),
            items = items,
            kept = self.kept,
            filler = filler,
        )
    }

    /// Return the generated text shared by every iterator item.
    fn item_text(&self) -> String {
        "x".repeat(self.item_len)
    }

    /// Return the smallest allowance the expansion should accept.
    ///
    /// Every item is estimated before its `when` outcome is known, so a
    /// filtered item after the last retained one still needs its estimate to
    /// fit the remaining allowance. That estimate, not an extra charge, is why
    /// a partially filtered expansion needs more than its retained charges.
    fn minimum(&self) -> Result<usize> {
        let source = retained_size::source_map_bytes(&target_map(&self.yaml())?, usize::MAX)
            .context("the generated source must fit an unbounded ceiling")?;
        let item_text = self.item_text();
        let item = retained_value::item_value_bytes(&Value::from(item_text.as_str()), usize::MAX)
            .context("the generated item must fit an unbounded ceiling")?;
        if self.kept == 0 {
            return Ok(source.max(item));
        }
        let retained = source
            .checked_add(item)
            .and_then(|total| total.checked_add(retained_size::iteration_overhead()))
            .and_then(|per_item| per_item.checked_mul(self.kept))
            .context("the retained-item charge must not overflow")?;
        if self.kept == self.item_count {
            return Ok(retained);
        }
        retained
            .checked_add(item)
            .context("the trailing filtered-item estimate must not overflow")
    }
}

/// Generate a fixture with a `when` outcome bounded by its item count.
fn fixture_strategy() -> impl Strategy<Value = Fixture> {
    (0usize..=48, 1usize..=5, 0usize..=64).prop_flat_map(|(item_len, item_count, command_len)| {
        (0usize..=item_count).prop_map(move |kept| Fixture {
            item_len,
            item_count,
            kept,
            command_len,
        })
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_allowances_admit_exactly_the_retained_charges(fixture in fixture_strategy()) {
        let env = Environment::new();
        let yaml = fixture.yaml();
        let minimum = minimal_admitted_bytes(&yaml, &env)
            .expect("a generated fixture must fit the search ceiling");
        let expected = fixture.minimum().expect("generated sizes must not overflow");
        prop_assert_eq!(
            minimum,
            expected,
            "fixture at minimum {} must charge exactly {}: {}",
            minimum,
            expected,
            yaml
        );

        let admitted = expand_fixture(&yaml, &env, minimum);
        prop_assert!(
            admitted.is_ok(),
            "the exact minimum {} must be admitted: {:?}",
            minimum,
            admitted
        );

        let refused = expand_fixture(&yaml, &env, minimum - 1);
        prop_assert!(
            refused.is_err(),
            "one byte below {} must be refused: {:?}",
            minimum,
            refused
        );
        let error = refused.expect_err("the refusal was asserted above");
        prop_assert_eq!(
            exhaustion_kind(&error),
            Some(ManifestBudgetKind::ExpandedBytes),
            "a refusal below the boundary must name the expanded-byte budget: {:#}",
            error
        );
    }
}
