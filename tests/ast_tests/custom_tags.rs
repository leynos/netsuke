//! Custom YAML tags on recipe and string-or-list fields are ignored.
//!
//! That includes `command_isolation: !isolated`, which names no mode: the
//! loader has always read it as unset.
//!
//! The manifest loader reads YAML into a JSON value first, which drops a
//! custom tag. Parsing the AST types directly with `serde_saphyr` used to
//! reject such a tag on these fields and now ignores it too, so the two entry
//! points agree.

use anyhow::{Context, Result, ensure};
use netsuke::{ast::NetsukeManifest, manifest};
use rstest::rstest;

/// Spell a manifest whose only target holds `fields`.
fn document(fields: &str) -> String {
    format!("netsuke_version: '1.0.0'\ntargets:\n  - {{{fields}}}\n")
}

/// Read a tagged field as its untagged spelling through both entry points.
#[rstest]
#[case::command("name: a, command: !custom x", "name: a, command: x")]
#[case::mode_named_tag("name: a, command: !shared x", "name: a, command: x")]
#[case::script("name: a, script: !shared x", "name: a, script: x")]
#[case::rule("name: a, rule: !custom x", "name: a, rule: x")]
#[case::name("name: !custom a, command: x", "name: a, command: x")]
#[case::sources(
    "name: a, command: x, sources: !custom [b]",
    "name: a, command: x, sources: [b]"
)]
#[case::deps("name: a, command: x, deps: !custom b", "name: a, command: x, deps: b")]
#[case::order_only_deps(
    "name: a, command: x, order_only_deps: !shared [b]",
    "name: a, command: x, order_only_deps: [b]"
)]
#[case::mode_tag_without_a_value(
    "name: a, command: [x], command_isolation: !isolated ",
    "name: a, command: [x]"
)]
#[case::valueless_command("name: a, command: !shared , deps: [b]", "name: a, deps: [b]")]
fn custom_tags_are_ignored_by_both_entry_points(
    #[case] tagged: &str,
    #[case] plain: &str,
) -> Result<()> {
    let expected = serde_json::to_value(manifest::from_str(&document(plain))?)?;
    let loaded = manifest::from_str(&document(tagged)).context("the loader should accept")?;
    let direct: NetsukeManifest =
        serde_saphyr::from_str(&document(tagged)).context("direct parsing should accept")?;
    for (entry_point, parsed) in [("loader", loaded), ("direct", direct)] {
        let actual = serde_json::to_value(parsed)?;
        ensure!(
            actual == expected,
            "{entry_point} read {tagged:?} as {actual}, expected {expected}"
        );
    }
    Ok(())
}

/// Keep the loader's recipe requirement for a tag that carries no command.
#[test]
fn valueless_tagged_command_still_needs_deps() -> Result<()> {
    let yaml = document("name: a, command: !shared ");
    let Err(error) = manifest::from_str(&yaml) else {
        anyhow::bail!("a recipe-less target without deps must be rejected");
    };
    let chain = format!("{error:#}");
    ensure!(
        chain.contains("missing one of command, script, or rule"),
        "unexpected rejection: {chain}"
    );
    Ok(())
}
