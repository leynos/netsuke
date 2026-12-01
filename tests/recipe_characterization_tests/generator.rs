//! A generated domain of loadable manifests, and the YAML the model renders.
//!
//! The domain is the one the `ExecPlan`'s *Methods per obligation* states, and it
//! is deliberately small: a handful of names and entries, so that a failing
//! case shrinks to something a reader can hold in their head. Every generated
//! manifest is *loadable*, because the property compares lowering with a model
//! of lowering rather than with a model of loading.

use std::fmt::Write as _;

use proptest::prelude::*;

use crate::selection_model::{Body, Choice, ModelEntry, ModelManifest, ModelRule};

/// The rule names the generator draws from.
pub const RULE_NAMES: [&str; 3] = ["a", "b", "c"];

/// The output names the generator draws from.
pub const OUTPUT_NAMES: [&str; 6] = ["out", "p", "q", "r", "s", "t"];

/// A generated manifest, as the model and as YAML.
#[derive(Debug, Clone)]
pub struct Generated {
    /// The manifest reduced to what selection depends on.
    pub model: ModelManifest,
    /// The manifest as YAML, rendered by [`render`].
    pub yaml: String,
}

/// A strategy producing loadable manifests over the stated domain.
pub fn manifest_strategy() -> impl Strategy<Value = Generated> {
    let rule_list = prop::collection::vec(rule_strategy(), 1..=5);
    let entry_list = prop::collection::vec(entry_strategy(), 1..=4);
    (rule_list, entry_list, 0usize..=4).prop_map(|(rules, entries, action_count)| {
        let actions = entries
            .iter()
            .take(action_count)
            .cloned()
            .collect::<Vec<_>>();
        let targets = entries.into_iter().skip(action_count).collect();
        let model = ModelManifest {
            rules,
            actions,
            targets,
        };
        Generated {
            yaml: render(&model),
            model,
        }
    })
}

/// A strategy producing one rule with a unique body.
fn rule_strategy() -> impl Strategy<Value = ModelRule> {
    (
        prop::sample::select(&RULE_NAMES[..]),
        prop_oneof![
            2 => prop::collection::vec(prop::sample::select(&RULE_NAMES[..]), 0..=2)
                .prop_map(|names| Body::Deleg(names.iter().map(|n| (*n).to_owned()).collect())),
            3 => Just(Body::Exec(String::new())),
        ],
        0usize..1000,
        proptest::option::of(0usize..1000),
    )
        .prop_map(|(name, body, serial, described)| ModelRule {
            name: (*name).to_owned(),
            body: unique_body(body, serial),
            description: described.map(|tag| format!("desc-{tag}")),
        })
}

/// Make a rule body textually unique by tagging it with `serial`.
///
/// Two rules with the same name and the same body would make `INV-LAST-WINS`
/// vacuous, so every generated body carries a distinct tag.
fn unique_body(body: Body, serial: usize) -> Body {
    match body {
        Body::Exec(_) => Body::Exec(format!("exec-{serial}")),
        Body::Deleg(names) => {
            Body::Deleg(names.into_iter().map(|n| format!("{n}#{serial}")).collect())
        }
    }
}

/// A strategy producing one entry.
fn entry_strategy() -> impl Strategy<Value = ModelEntry> {
    (
        output_strategy(),
        prop_oneof![
            12 => prop::collection::vec(prop::sample::select(&RULE_NAMES[..]), 1..=1)
                .prop_map(|names| Choice::Names(names.iter().map(|n| (*n).to_owned()).collect())),
            1 => Just(Choice::Names(Vec::new())),
            1 => prop::collection::vec(prop::sample::select(&RULE_NAMES[..]), 2..=2)
                .prop_map(|names| Choice::Names(names.iter().map(|n| (*n).to_owned()).collect())),
            1 => prop::collection::vec(prop::sample::select(&RULE_NAMES[..]), 3..=3)
                .prop_map(|names| Choice::Names(names.iter().map(|n| (*n).to_owned()).collect())),
            3 => Just(Choice::Inline(String::new())),
            2 => Just(Choice::DependencyOnly),
        ],
        prop::collection::vec(prop::sample::select(&OUTPUT_NAMES[..]), 0..=2),
    )
        .prop_map(|(outputs, choice, prereqs)| ModelEntry {
            outputs,
            choice,
            prereqs: prereqs.iter().map(|name| (*name).to_owned()).collect(),
        })
        .prop_map(make_loadable)
}

/// A strategy producing an entry's outputs: one with weight 4, two with 1.
fn output_strategy() -> impl Strategy<Value = Vec<String>> {
    prop_oneof![
        4 => prop::sample::select(&OUTPUT_NAMES[..]).prop_map(|name| vec![(*name).to_owned()]),
        1 => prop::collection::vec(prop::sample::select(&OUTPUT_NAMES[..]), 2..=2)
            .prop_map(|names| names.iter().map(|n| (*n).to_owned()).collect()),
    ]
}

/// Make one entry loadable: a dependency-only entry needs non-blank `deps`.
fn make_loadable(mut entry: ModelEntry) -> ModelEntry {
    if matches!(entry.choice, Choice::DependencyOnly) && entry.prereqs.is_empty() {
        entry.prereqs.push(OUTPUT_NAMES[0].to_owned());
    }
    entry
}

/// Render a model manifest as YAML.
///
/// The rendering is injective on rule names and order-preserving, so a
/// generator that normalised its input would be detected by comparing the
/// loaded manifest with the model field by field.
pub fn render(model: &ModelManifest) -> String {
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\n");
    if !model.rules.is_empty() {
        yaml.push_str("rules:\n");
        for rule in &model.rules {
            writeln!(yaml, "  - name: {}", quote(&rule.name))
                .expect("writing to a String cannot fail");
            match &rule.body {
                Body::Exec(tag) => {
                    writeln!(yaml, "    command: echo {}", quote(tag))
                        .expect("writing to a String cannot fail");
                }
                Body::Deleg(names) => {
                    writeln!(yaml, "    rule: {}", list(names))
                        .expect("writing to a String cannot fail");
                }
            }
            // A rule's description becomes the action's description, so it is
            // part of what `INV-LAST-WINS` must see.
            if let Some(description) = &rule.description {
                writeln!(yaml, "    description: {}", quote(description))
                    .expect("writing to a String cannot fail");
            }
        }
    }
    render_entries(&mut yaml, "actions", &model.actions);
    render_entries(&mut yaml, "targets", &model.targets);
    // `targets` is required, so an action-only manifest still states it.
    if model.targets.is_empty() {
        yaml.push_str("targets: []\n");
    }
    yaml
}

/// Render one `actions` or `targets` section.
fn render_entries(yaml: &mut String, section: &str, entries: &[ModelEntry]) {
    if entries.is_empty() {
        return;
    }
    yaml.push_str(section);
    yaml.push_str(":\n");
    for entry in entries {
        writeln!(yaml, "  - name: {}", list(&entry.outputs))
            .expect("writing to a String cannot fail");
        match &entry.choice {
            Choice::DependencyOnly => {}
            Choice::Inline(tag) => {
                writeln!(yaml, "    command: echo {}", quote(tag))
                    .expect("writing to a String cannot fail");
            }
            Choice::Names(names) => {
                writeln!(yaml, "    rule: {}", list(names))
                    .expect("writing to a String cannot fail");
            }
        }
        if !entry.prereqs.is_empty() {
            writeln!(yaml, "    deps: {}", list(&entry.prereqs))
                .expect("writing to a String cannot fail");
        }
    }
}

/// Render a name list in flow style, or `[]` for none.
fn list(names: &[String]) -> String {
    if names.is_empty() {
        "[]".to_owned()
    } else {
        format!(
            "[{}]",
            names
                .iter()
                .map(|name| quote(name))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// Quote one YAML scalar.
///
/// Names the generator produces are alphanumeric plus `#` and `-`, so a
/// double-quoted scalar is always valid and never needs escaping.
fn quote(text: &str) -> String {
    format!("\"{text}\"")
}
