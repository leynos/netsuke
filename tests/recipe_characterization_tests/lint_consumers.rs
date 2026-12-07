//! Linter consumers of rule selection and declaration precedence.
//!
//! Three linter rules follow a rule reference themselves rather than reading
//! the lowered graph, and they disagree about which duplicate declaration they
//! follow. `POL-RULE-PRECEDENCE` says the last declaration is the rule, so the
//! disagreement is recorded here rather than left implicit: these tests pin
//! which declaration each rule currently sees, so that 26.2.2 can make the
//! path unreachable deliberately rather than discovering it.
//!
//! The manifests are inline, not corpus entries, because they exist to show a
//! *consumer's* disagreement rather than to characterize lowering. They also
//! use `{{ outs }}` placeholders, which the corpus itself excludes (`C-3`).

#![cfg(feature = "lint")]

use anyhow::{Context, Result, ensure};
use netsuke::{
    ir::BuildGraph,
    lint::{self, Policy, Request},
    manifest,
};

/// Lint one inline manifest and return the names of the rules that fired.
fn fired_rules(source: &str) -> Result<Vec<&'static str>> {
    let loaded = manifest::from_str_with_env(source, &crate::observation::empty_env())
        .context("load the lint fixture")?;
    let graph = BuildGraph::from_manifest(&loaded).context("lower the lint fixture")?;
    let outcome = lint::analyse(
        Request {
            source: source.to_owned(),
            manifest: &loaded,
            graph: &graph,
        },
        &Policy::defaults(),
    )
    .map_err(|failure| anyhow::anyhow!("lint parse failure: {failure:?}"))?;
    Ok(outcome
        .findings
        .iter()
        .map(|finding| finding.meta.name)
        .collect())
}

/// `directory-dep-not-order-only` follows the *last* declaration of a
/// duplicated rule name.
///
/// The two bodies differ only in whether they create the directory, so the
/// rule fires exactly when the last body is the directory one.
///
/// # Errors
///
/// Returns an error when the rule's presence does not follow the last body.
#[test]
fn duplicate_rule_last_body_decides_the_directory_rule() -> Result<()> {
    let with_directory_last = fired_rules(&duplicate_directory_rule(true))?;
    let with_plain_last = fired_rules(&duplicate_directory_rule(false))?;
    ensure!(
        with_directory_last.contains(&"directory-dep-not-order-only"),
        "the directory body last should fire the rule: {with_directory_last:?}"
    );
    ensure!(
        !with_plain_last.contains(&"directory-dep-not-order-only"),
        "the plain body last should silence the rule: {with_plain_last:?}"
    );
    Ok(())
}

/// A manifest whose rule `make_dir` is declared twice.
///
/// `directory_last` decides which declaration creates the directory; the
/// target `build/report.txt` depends on `build` through `deps`, which is what
/// the rule reports.
fn duplicate_directory_rule(directory_last: bool) -> String {
    let plain = "  - name: make_dir\n    command: \"report > {{ outs }}\"\n";
    let directory = "  - name: make_dir\n    command: \"mkdir -p {{ outs }}\"\n";
    let (first, last) = if directory_last {
        (plain, directory)
    } else {
        (directory, plain)
    };
    [
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        first,
        last,
        "targets:\n",
        "  - name: build\n",
        "    rule: make_dir\n",
        "  - name: build/report.txt\n",
        "    deps: build\n",
        "    command: \"report > {{ outs }}\"\n",
    ]
    .concat()
}

/// `undeclared-target-input` follows the *first* declaration of a duplicated
/// rule name, which contradicts `POL-RULE-PRECEDENCE`.
///
/// The rule reaches its finding only through a delegation, because that is the
/// one case where lowering leaves the reference for the linter to resolve. So
/// the duplicate is the *delegate*: the first `link-objects` reads another
/// target's output without declaring it, and the second does not. Lowering
/// would use the second; the linter uses the first and fires.
///
/// # Errors
///
/// Returns an error when the rule does not report the first body's problem, or
/// when the plain-first variant fires too.
#[test]
fn undeclared_target_input_follows_the_first_declaration() -> Result<()> {
    let with_read_first = fired_rules(&duplicate_delegate(true))?;
    let with_plain_first = fired_rules(&duplicate_delegate(false))?;
    ensure!(
        with_read_first.contains(&"undeclared-target-input"),
        "the first declaration reads an undeclared input and should fire: {with_read_first:?}"
    );
    ensure!(
        !with_plain_first.contains(&"undeclared-target-input"),
        "the plain first declaration should silence the rule: {with_plain_first:?}"
    );
    Ok(())
}

/// A manifest whose delegated rule `link-objects` is declared twice.
///
/// `read_first` decides which declaration reads another target's output
/// without declaring it.
fn duplicate_delegate(read_first: bool) -> String {
    let plain = "  - name: link-objects\n    command: \"echo plain\"\n";
    let read = "  - name: link-objects\n    command: \"cc build/main.o -o app\"\n";
    let (first, last) = if read_first {
        (read, plain)
    } else {
        (plain, read)
    };
    [
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        first,
        last,
        "  - name: r\n",
        "    rule: link-objects\n",
        "targets:\n",
        "  - name: build/main.o\n",
        "    command: \"cc -c src/main.c -o {{ outs }}\"\n",
        "  - name: app\n",
        "    rule: r\n",
    ]
    .concat()
}
