//! Serialization-growth and estimator-failure cases for expansion bytes.
//!
//! A plain `MiniJinja` object estimates as one node but serializes as its
//! rendered text, so expansion must charge the growth after serialization.
//! A value the estimator cannot enumerate must also keep its own diagnostic
//! instead of being reported as budget exhaustion.

use super::{exhaustion_kind, expand_fixture, target_map};
use crate::manifest::{budget::retained_size, expand::retained_value};
use anyhow::{Context, Result, ensure};
use minijinja::{
    Environment,
    value::{Enumerator, Object, ObjectRepr, Value},
};
use std::{fmt, sync::Arc};

/// Hold the text a plain object renders on serialization.
#[derive(Debug)]
struct LargePlain {
    /// Holds the rendered text serialized into `vars.item`.
    text: String,
}

impl Object for LargePlain {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn render(self: &Arc<Self>, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    where
        Self: Sized + 'static,
    {
        formatter.write_str(&self.text)
    }
}

/// Install `plain_items()` yielding one plain object rendering `text`.
fn add_plain_items(env: &mut Environment<'static>, text: String) {
    let item = Value::from_object(LargePlain { text });
    env.add_function("plain_items", move || -> Value {
        let shared = item.clone();
        Value::make_object_iterable((), move |()| Box::new(std::iter::once(shared.clone())))
    });
}

/// Model a value that claims iteration but yields no iterator.
#[derive(Debug)]
struct OpaqueIterable;

impl Object for OpaqueIterable {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Iterable
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::NonEnumerable
    }
}

/// Install `opaque_items()` yielding one value the estimator cannot enumerate.
fn add_opaque_items(env: &mut Environment<'static>) {
    env.add_function("opaque_items", || -> Value {
        Value::make_object_iterable((), |()| {
            Box::new(std::iter::once(Value::from_object(OpaqueIterable)))
        })
    });
}

#[test]
fn serialization_growth_is_charged_beyond_the_pre_serialization_estimate() -> Result<()> {
    let text = "g".repeat(512);
    let mut env = Environment::new();
    add_plain_items(&mut env, text.clone());
    let yaml = concat!(
        "targets:\n",
        "  - name: '{{ item }}'\n",
        "    foreach: 'plain_items()'\n",
        "    command: echo ok\n",
    );

    // Model the three charges independently of the expansion so the test
    // states why each boundary admits or refuses the fixture.
    let source_bytes = retained_size::source_map_bytes(&target_map(yaml)?, usize::MAX)
        .context("the plain-object source must fit an unbounded ceiling")?;
    let item = Value::from_object(LargePlain { text });
    let item_bytes = retained_value::item_value_bytes(&item, usize::MAX)
        .context("a plain object must estimate as one node")?;
    let serialized = serde_json::to_value(&item).context("a plain object must serialize")?;
    let serialized_bytes = retained_size::json_value_bytes(&serialized, usize::MAX)
        .context("the serialized item must fit an unbounded ceiling")?;
    ensure!(
        serialized_bytes > item_bytes,
        "the fixture must serialize larger than its one-node estimate: serialized={serialized_bytes}, estimate={item_bytes}"
    );

    let retained = source_bytes
        .checked_add(item_bytes)
        .and_then(|total| total.checked_add(retained_size::iteration_overhead()))
        .context("the retained-entry charge must not overflow")?;
    let admitted = retained
        .checked_add(serialized_bytes - item_bytes)
        .context("the serialized boundary must not overflow")?;

    // The pre-serialization charges alone fit this allowance, so only the
    // growth charge can refuse the entry. Removing that charge would admit
    // the fixture here.
    let error = expand_fixture(yaml, &env, retained)
        .expect_err("serialization growth must be charged after the clone");
    ensure!(
        exhaustion_kind(&error) == Some(crate::manifest::budget::ManifestBudgetKind::ExpandedBytes),
        "growth beyond the estimate must fail on retained bytes: {error:#}"
    );
    expand_fixture(yaml, &env, admitted)
        .context("the exact serialized boundary must be admitted")?;
    Ok(())
}

#[test]
fn non_enumerable_foreach_item_keeps_its_own_diagnostic() -> Result<()> {
    let mut env = Environment::new();
    add_opaque_items(&mut env);
    let yaml = concat!(
        "targets:\n",
        "  - name: '{{ item }}'\n",
        "    foreach: 'opaque_items()'\n",
        "    command: echo ok\n",
    );

    let error = expand_fixture(yaml, &env, 1 << 20)
        .expect_err("an item the estimator cannot enumerate must fail");
    ensure!(
        exhaustion_kind(&error).is_none(),
        "an enumeration failure must not be reported as budget exhaustion: {error:#}"
    );
    let rendered = format!("{error:#}");
    ensure!(
        rendered.contains("Failed to serialise foreach item"),
        "the localized item diagnostic must be retained: {rendered}"
    );
    ensure!(
        rendered.contains("not iterable"),
        "the engine source must be retained: {rendered}"
    );
    Ok(())
}
