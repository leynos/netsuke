//! The mutation-selection contract, observed from `cargo-mutants` itself.
//!
//! Issue #1038 was six false survivors reported from four `#[cfg(kani)]`
//! implementations in a mixed production/Kani file. Since then #1198
//! consolidated two of those pairs into shared logic, so two proof-only
//! implementations remain; they carry `#[mutants::skip]`. What needs proving
//! is not that the attributes exist but that the ordinary lane's **selection**
//! changed: the two proof-only implementations are gone, their production
//! counterpart and the shared methods remain, and nothing else was lost.
//!
//! The tool is the oracle. The tool-backed tests run the pinned
//! `cargo-mutants` with `--list --json`, using the lane's own selection
//! arguments, and read the structured records back. Nothing in this crate
//! decides whether a mutant is selected; [`mutation_selection::subject`] only
//! maps a reported site back to the implementation containing it.
//!
//! The tool-backed tests are `#[ignore]`d and run through
//! `make test-mutation-selection`: they require the pinned binary and
//! disposable copies of the tree, and they must not run inside the mutation
//! lane's own `cargo test` invocation, which would make the tool re-invoke
//! itself once per mutant. The invocation-shape test is not ignored; it uses a
//! recorder in place of the tool and runs in the ordinary test build.
//!
//! `--list` enumerates without compiling. It therefore says nothing about
//! whether a mutant is *killed*, and nothing about the Kani proofs; those stay
//! with the mutation lane and the proof lane.
//!
//! The narrow contract above cannot see an over-broad exclusion outside its
//! fourteen subjects. [`mutation_selection::wider`] therefore compares the
//! tool's whole-package inventory with and without every effective exclusion,
//! then asks the ordinary compiler whether each suppressed item is compiled at
//! all. It seeds one production-file exclusion that must be rejected for its
//! own reason.

#[path = "mutation_selection/mod.rs"]
mod mutation_selection;

use std::path::PathBuf;

use anyhow::{Context, Result, ensure};

use mutation_selection::GRAPH_MODULE;
use mutation_selection::checks::{self, Violation};
use mutation_selection::inventory::{self, Inventory};
use mutation_selection::lane::Lane;
use mutation_selection::scratch::Scratch;
use mutation_selection::subject::{Kind, Subject};
use mutation_selection::wider;

/// The repository root, which is the crate root of this integration test.
fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The lane's selection arguments, scoped to the graph module.
fn selection(lane: &Lane) -> Vec<String> {
    lane.selection_args(&[GRAPH_MODULE])
}

/// Observe the current tree's selection.
fn observe_current(lane: &Lane) -> Result<Inventory> {
    inventory::observe(&repo(), &selection(lane))
}

/// The subjects of the current tree's graph module.
fn current_subjects() -> Result<Vec<Subject>> {
    let source = mutation_selection::files::read(&repo(), GRAPH_MODULE)?;
    checks::subjects_of(&source)
}

// The recorder is a shell script, so this shape check is Unix-only. The
// ordinary Cargo lanes build this test on Windows too, where `make test` runs;
// the ignored tool-backed tests below carry the contract itself and are Unix
// because the pinned tool is installed only there.
#[cfg(unix)]
#[test]
fn the_runner_hands_the_lane_selection_arguments_to_the_tool() -> Result<()> {
    // The lane's selection inputs have to reach the tool as arguments, or the
    // observation is of some other configuration. A recording executable stands
    // in for `cargo`, so this needs neither the real tool nor a build, and it
    // fails if the arguments are reordered, dropped, or lexed differently.
    //
    // The directory name carries spaces and shell metacharacters. If the
    // output path were interpolated into the script source — the defect this
    // test once had — the quoting would break or the command substitution
    // would run; passing the path as `$1` keeps it opaque to the shell.
    let hostile = "mutation selection ' \" `$(printf injected)` ; & | ";
    let root = tempfile::Builder::new()
        .prefix(hostile)
        .tempdir()
        .context("create a recording directory whose name holds shell metacharacters")?;
    let root_path = root.path().to_string_lossy();
    ensure!(
        root_path.contains(hostile),
        "the temporary directory did not retain the hostile prefix, so this \
         test would not exercise a path with spaces and shell metacharacters: \
         {root_path:?}"
    );
    let record = root.path().join("argv.txt");
    // The output path arrives as an argument, not interpolated into the
    // script, so no shell source is built from it.
    let body = "#!/bin/sh\nout=\"$1\"\nshift\nprintf '%s\\n' \"$@\" > \"$out\"\nprintf '[]'\n";
    mutation_selection::files::write(root.path(), "recorder.sh", body)?;
    let script = root.path().join("recorder.sh");

    let lane = Lane::read(&repo())?;
    let expected = lane.selection_args(&[GRAPH_MODULE]);
    // The recorder runs through `sh`, so `$@` carries the arguments the
    // runner appends after the script and output path, beginning with the
    // `mutants` subcommand. The program name is `sh`, not `cargo`, because
    // this test covers argument construction, not `PATH` lookup.
    let mut command = std::process::Command::new("sh");
    command.arg(&script).arg(&record);
    inventory::observe_with(command, &repo(), &expected)?;

    let recorded = mutation_selection::files::read(root.path(), "argv.txt")?;
    let actual: Vec<&str> = recorded.lines().collect();
    // The recorded arguments include the `mutants` subcommand, because the
    // runner invokes `cargo mutants`.
    let mut wanted = vec!["mutants", "--list", "--json"];
    wanted.extend(expected.iter().map(String::as_str));
    ensure!(
        actual == wanted,
        "the runner must hand the tool `mutants --list --json` followed by the \
         lane's selection arguments; recorded {actual:?}, expected {wanted:?}"
    );
    Ok(())
}

#[test]
#[ignore = "requires the pinned cargo-mutants; run via `make test-mutation-selection`"]
fn the_ordinary_lane_excludes_only_the_proof_only_implementations() -> Result<()> {
    let lane = Lane::read(&repo())?;
    let subjects = current_subjects()?;
    let excluded = observe_current(&lane)?;
    let violations = checks::single_run(&excluded, &subjects);
    checks::require_clean(&violations)?;

    // Absence alone is weak: an empty or mis-scoped inventory would satisfy it.
    // The counterfactual strips every exclusion from a disposable copy and
    // requires the proof-only mutations to appear, and the rest to be
    // unchanged.
    let scratch = Scratch::copy_of(&repo())?;
    let unexcluded = scratch.with_edit(GRAPH_MODULE, strip_skips, |root| {
        inventory::observe(root, &selection(&lane))
    })?;
    let paired = checks::counterfactual(&excluded, &unexcluded, &subjects);
    checks::require_clean(&paired)?;

    // Positive witnesses, stated at the top level so a regression names itself.
    for subject in subjects.iter().filter(|s| s.kind == Kind::ProofOnly) {
        let hidden = checks::records(&unexcluded, subject.label);
        ensure!(
            !hidden.is_empty(),
            "`{}` contributes no mutation even with its exclusion removed, so \
             the exclusion is not what suppresses it and this contract is \
             measuring nothing",
            subject.label
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires the pinned cargo-mutants and the ordinary compiler; run via `make test-mutation-selection`"]
fn the_wider_exclusion_guarantee_holds() -> Result<()> {
    let outcome = wider::observe(&repo())?;
    wider::require_clean(&outcome.violations)?;
    wider::require_seeded_rejected(&outcome)
}

#[test]
#[ignore = "requires the pinned cargo-mutants; run via `make test-mutation-selection`"]
fn seeded_over_exclusions_are_rejected_for_their_own_reason() -> Result<()> {
    let lane = Lane::read(&repo())?;
    let subjects = current_subjects()?;
    let scratch = Scratch::copy_of(&repo())?;

    // Remove one proof-only skip: that implementation's mutations reappear.
    let removed = scratch.with_edit(
        GRAPH_MODULE,
        |source| remove_one_skip(source, "output_index"),
        |root| inventory::observe(root, &selection(&lane)),
    )?;
    let violations = checks::single_run(&removed, &subjects);
    require(
        checks::selects_proof_only(&violations, "output_index"),
        &violations,
        "removing a proof-only skip must be reported as that implementation \
         being selected",
    )?;

    // Move it to the production twin: the proof-only one reappears *and* the
    // twin loses its mutants.
    let moved = scratch.with_edit(GRAPH_MODULE, move_skip_to_twin, |root| {
        inventory::observe(root, &selection(&lane))
    })?;
    let moved_violations = checks::single_run(&moved, &subjects);
    require(
        checks::selects_proof_only(&moved_violations, "insert_edge (kani)"),
        &moved_violations,
        "moving a skip to the twin must be reported as the proof-only \
         implementation being selected",
    )?;
    require(
        checks::loses_production(&moved_violations, "insert_edge (production)"),
        &moved_violations,
        "moving a skip to the twin must be reported as the twin losing its \
         mutations",
    )?;

    // An enclosing `impl` skip: protected ordinary mutations disappear.
    let enclosing = scratch.with_edit(GRAPH_MODULE, add_impl_skip, |root| {
        inventory::observe(root, &selection(&lane))
    })?;
    let enclosing_violations = checks::single_run(&enclosing, &subjects);
    require(
        checks::loses_protected(&enclosing_violations),
        &enclosing_violations,
        "an `impl`-level skip must be reported as protected mutations \
         disappearing",
    )?;

    // The lane excluding the whole file: every protected mutation disappears.
    let mut file_wide = lane.clone();
    file_wide.exclude_globs.push(GRAPH_MODULE.to_owned());
    let excluded_file = inventory::observe(&repo(), &selection(&file_wide))?;
    let file_violations = checks::single_run(&excluded_file, &subjects);
    require(
        checks::loses_protected(&file_violations),
        &file_violations,
        "excluding the whole file through the lane must be reported as \
         protected mutations disappearing",
    )?;

    // A name-wide exclusion: the paired production mutations disappear too.
    let mut named = lane.clone();
    named
        .extra_args
        .extend(["--exclude-re".to_owned(), "insert_edge".to_owned()]);
    let excluded_name = inventory::observe(&repo(), &selection(&named))?;
    let name_violations = checks::single_run(&excluded_name, &subjects);
    require(
        checks::loses_production(&name_violations, "insert_edge (production)"),
        &name_violations,
        "excluding a paired method by name must be reported as losing its \
         production mutations",
    )?;
    Ok(())
}

/// Fail unless `holds`, naming the observed violations either way.
fn require(holds: bool, violations: &[Violation], expectation: &str) -> Result<()> {
    ensure!(
        holds,
        "{expectation}; observed violations were {}",
        if violations.is_empty() {
            "none, so the defect was not detected".to_owned()
        } else {
            violations
                .iter()
                .map(Violation::describe)
                .collect::<Vec<_>>()
                .join("; ")
        }
    );
    Ok(())
}

/// Remove every `#[mutants::skip]` line, which is the counterfactual tree.
fn strip_skips(source: &str) -> Result<String> {
    let mut stripped = String::with_capacity(source.len());
    for line in source
        .lines()
        .filter(|line| !line.trim_start().starts_with("#[mutants::skip]"))
    {
        stripped.push_str(line);
        stripped.push('\n');
    }
    ensure!(
        stripped != source,
        "the graph module carries no `#[mutants::skip]`, so there is no \
         exclusion to counterfactually remove"
    );
    Ok(stripped)
}

/// Remove the skip from the proof-only `name`, leaving the rest in place.
fn remove_one_skip(source: &str, name: &str) -> Result<String> {
    let mut lines: Vec<&str> = source.lines().collect();
    let index = lines
        .iter()
        .position(|line| line.contains(&format!("fn {name}(")))
        .with_context(|| format!("find `{name}` in the graph module"))?;
    // The attribute sits immediately above the signature; a couple of doc lines
    // may intervene, so walk back to the nearest skip.
    let skip = (index.saturating_sub(4)..index)
        .rev()
        .find(|&i| {
            lines
                .get(i)
                .is_some_and(|line| line.trim_start().starts_with("#[mutants::skip]"))
        })
        .with_context(|| format!("find the skip above `{name}`"))?;
    lines.remove(skip);
    Ok(lines.join("\n") + "\n")
}

/// Move the `insert_edge` skip from the Kani variant to its production twin.
fn move_skip_to_twin(source: &str) -> Result<String> {
    let stripped = strip_skips(source)?;
    let mut lines: Vec<&str> = stripped.lines().collect();
    // The production twin is the *first* `insert_edge`, which is ungated once
    // the skip is gone; place the attribute on the `#[cfg(not(kani))]` above it.
    let index = lines
        .iter()
        .position(|line| line.contains("fn insert_edge("))
        .context("find `insert_edge` in the graph module")?;
    let gate = (index.saturating_sub(6)..index)
        .rev()
        .find(|&i| {
            lines
                .get(i)
                .is_some_and(|line| line.trim() == "#[cfg(not(kani))]")
        })
        .context("find the production gate above `insert_edge`")?;
    lines.insert(gate, "    #[mutants::skip]");
    Ok(lines.join("\n") + "\n")
}

/// Add a skip to the `impl BuildGraph` block, suppressing all its methods.
fn add_impl_skip(source: &str) -> Result<String> {
    let mut lines: Vec<&str> = source.lines().collect();
    let index = lines
        .iter()
        .position(|line| line.trim() == "impl BuildGraph {")
        .context("find `impl BuildGraph`")?;
    lines.insert(index, "#[mutants::skip]");
    Ok(lines.join("\n") + "\n")
}
