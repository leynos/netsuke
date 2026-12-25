//! The steps of the wider exclusion observation.
//!
//! [`observe`] composes them: two inventories and their difference, a seeded
//! whole-file exclusion, two poisoned scratch trees, and the compiler verdict
//! for each. Everything here is an observation or a policy classification; the
//! public types and the contract assertions live in the parent module.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::Duration,
};

use anyhow::{Context, Result, ensure};

use super::budget::{Budget, caller_target_dir};
use super::{Outcome, Violation};
use crate::mutation_selection::catalogue::{self, Key, Mutant};
use crate::mutation_selection::compiler::{self, Targets};
use crate::mutation_selection::exclusions;
use crate::mutation_selection::files;
use crate::mutation_selection::lane::Lane;
use crate::mutation_selection::scope::{self, LocatedScope};
use crate::mutation_selection::scratch::Scratch;

/// The elapsed budget for the whole wider observation.
///
/// Scratch copies, three inventory enumerations, two compiler probes, and their
/// cleanup all share this one deadline. It is below nextest's terminate-after
/// allowance for the test, so a missed deadline is reported as this contract's
/// own failure.
///
/// The compiler observation dominates the cost: on the two-vCPU CI runner the
/// first cold probe over the package's ordinary build exceeded the former
/// 240-second allowance (run 48131449797), while the inventories and scratch
/// copies took about five seconds. The allowance is sized from that measurement
/// with headroom for the seeded probe, and stays inside the worker's job
/// timeout.
pub const BUDGET: Duration = Duration::from_mins(15);

/// The ordinary library module seeded as an over-broad exclusion.
///
/// It sits outside the fourteen designated implementations and is compiled into
/// the library, so the seeded control can observe it with the library target
/// set. Naming it rather than choosing a file dynamically keeps the probe's
/// target set unambiguous.
const SEEDED_FILE: &str = "src/ast/command_isolation.rs";

/// Observe the wider guarantee over `repo`.
///
/// # Errors
///
/// Returns an error when a probe cannot be run, exceeds the shared deadline,
/// emits malformed output, or a compiler probe fails for a reason unrelated to
/// the exclusions. Those are observation failures, deliberately distinct from
/// the policy findings in [`Outcome::violations`].
pub fn observe(repo: &Path) -> Result<Outcome> {
    let budget = Budget::new(BUDGET);
    refuse_unmodelled_configuration(repo)?;
    let lane = Lane::read(repo)?;
    let inventories = take_inventories(repo, &lane, &budget)?;
    let seeded = take_seeded(repo, &lane, &budget, &inventories)?;

    // The main probe carries only the effective lane's suppressed items, so a
    // seeded finding cannot mask an unrelated failure or an unreached target.
    // One tree serves both probes: the first compiler run leaves check
    // artefacts the second reuses, and restoring the poisoned files between
    // the probes keeps the seed independent.
    let tree = Scratch::copy_of(repo)?;
    let main = probe_compiler(&tree, &budget, &inventories.suppressed, Targets::Ordinary)?;
    let violations = classify(&main.located, &main.hits);

    let added = difference(&seeded.suppressed, &inventories.suppressed)?;
    let seed = probe_compiler(&tree, &budget, &added, Targets::Library)?;
    let seeded_violations = classify(&seed.located, &seed.hits);

    Ok(Outcome {
        violations,
        seeded_file: seeded.file,
        seeded_violations,
    })
}

/// The two inventories and their multiset difference.
struct Inventories {
    /// The analysis with every exclusion neutralized.
    counterfactual: Vec<Mutant>,
    /// The analysis under the lane's own effective configuration.
    effective: Vec<Mutant>,
    /// The mutations the effective configuration suppresses.
    suppressed: Vec<Mutant>,
}

/// Enumerate the counterfactual and effective inventories.
fn take_inventories(repo: &Path, lane: &Lane, budget: &Budget) -> Result<Inventories> {
    let counterfactual_args = lane.counterfactual_args()?;
    let corpus = catalogue::observe_files(repo, &counterfactual_args, budget.remaining()?)?;
    let counterfactual_tree = Scratch::copy_of(repo)?;
    neutralize_corpus(counterfactual_tree.root(), &corpus)?;
    let counterfactual = catalogue::observe(
        counterfactual_tree.root(),
        &counterfactual_args,
        budget.remaining()?,
    )?;
    let effective = catalogue::observe(repo, &lane.corpus_args(), budget.remaining()?)?;
    let suppressed = difference(&counterfactual, &effective)?;
    ensure!(
        !suppressed.is_empty(),
        "the effective lane's exclusions suppressed no mutation at all, so the \
         wider observation would prove nothing"
    );
    Ok(Inventories {
        counterfactual,
        effective,
        suppressed,
    })
}

/// The seeded whole-file exclusion and the records it suppresses.
struct Seeded {
    /// The ordinary production file the seed excludes.
    file: String,
    /// Every record the seeded configuration suppresses.
    suppressed: Vec<Mutant>,
}

/// Enumerate the seeded whole-file exclusion.
fn take_seeded(
    repo: &Path,
    lane: &Lane,
    budget: &Budget,
    inventories: &Inventories,
) -> Result<Seeded> {
    ensure!(
        inventories
            .effective
            .iter()
            .any(|record| record.file == SEEDED_FILE),
        "{SEEDED_FILE} is not selected by the effective lane, so the seeded \
         whole-file exclusion cannot prove anything"
    );
    let seeded_effective =
        catalogue::observe(repo, &seeded_args(lane, SEEDED_FILE), budget.remaining()?)?;
    let suppressed = difference(&inventories.counterfactual, &seeded_effective)?;
    let main: BTreeSet<Key> = inventories.suppressed.iter().map(Mutant::key).collect();
    ensure!(
        suppressed
            .iter()
            .any(|record| record.file == SEEDED_FILE && !main.contains(&record.key())),
        "excluding {SEEDED_FILE} whole did not suppress any mutation the lane \
         still selected, so the seeded control would prove nothing"
    );
    Ok(Seeded {
        file: SEEDED_FILE.to_owned(),
        suppressed,
    })
}

/// The poisoned scopes and the compiler locations that reached them.
struct Probe {
    /// Every scope whose body was poisoned.
    located: Vec<LocatedScope>,
    /// The compiler locations inside those bodies.
    hits: Vec<compiler::Hit>,
}

/// Poison every suppressed scope and ask the ordinary compiler which it reaches.
///
/// The tree is reused between probes, so the files this probe edits are
/// restored before it returns; the next probe starts from the working tree's
/// text and inherits only Cargo's check artefacts.
fn probe_compiler(
    tree: &Scratch,
    budget: &Budget,
    suppressed: &[Mutant],
    targets: Targets,
) -> Result<Probe> {
    let located = locate_suppressed(tree.root(), suppressed)?;
    let files: Vec<String> = located
        .iter()
        .map(|item| item.scope.file.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let target = caller_target_dir()?;
    let build = tree.with_files_restored(&files, |root| {
        let markers = scope::poison(root, &located)?;
        ensure!(
            markers.len() == located.len()
                && markers
                    .iter()
                    .all(|marker| located.iter().any(|item| marker_matches(item, marker))),
            "every located scope must be poisoned exactly once, at the reported lines"
        );
        compiler::check(root, &target, budget.remaining()?, targets)
    })?;
    if build.success {
        return Ok(Probe {
            located,
            hits: Vec::new(),
        });
    }
    let hits: Vec<compiler::Hit> = build
        .hits
        .into_iter()
        .filter(|hit| located.iter().any(|item| reaches(item, hit)))
        .collect();
    ensure!(
        !hits.is_empty(),
        "the ordinary compiler failed in {} without reaching a poisoned item, \
         so this is not evidence about exclusions. Its diagnostics were:\n{}",
        tree.root().display(),
        build.diagnostics
    );
    Ok(Probe { located, hits })
}

/// True when `marker` describes `item`'s poisoned body.
fn marker_matches(item: &LocatedScope, marker: &scope::Marker) -> bool {
    if item.scope.file != marker.file {
        return false;
    }
    item.scope.body_start_line == marker.body_start_line
        && item.scope.body_end_line == marker.body_end_line
}

/// True when `hit` names a line inside `item`'s poisoned body.
fn reaches(item: &LocatedScope, hit: &compiler::Hit) -> bool {
    hit.file == item.scope.file
        && (item.scope.body_start_line..=item.scope.body_end_line).contains(&hit.line)
}

/// Turn the compiler's locations into findings for one probe.
fn classify(located: &[LocatedScope], hits: &[compiler::Hit]) -> Vec<Violation> {
    let mut violations = Vec::new();
    for item in located {
        if !hits.iter().any(|hit| reaches(item, hit)) {
            continue;
        }
        if let Some(first) = item.records.first() {
            violations.push(violation(item, first, item.records.len()));
        }
    }
    violations
}

/// Build one finding from the located scope and its first suppressed record.
fn violation(item: &LocatedScope, first: &Mutant, mutations: usize) -> Violation {
    Violation {
        file: item.scope.file.clone(),
        label: item.scope.label.clone(),
        line: first.span.start.line,
        column: first.span.start.column,
        mutations,
    }
}

/// Refuse a configuration whose exclusions this observation does not model.
///
/// cargo-mutants also reads `.cargo/mutants.toml`. The repository has none,
/// and the counterfactual cannot neutralize a source it does not parse. If one
/// appears, the check must say so rather than measure a configuration it cannot
/// describe.
fn refuse_unmodelled_configuration(repo: &Path) -> Result<()> {
    ensure!(
        !files::is_file(repo, ".cargo/mutants.toml")?,
        ".cargo/mutants.toml configures cargo-mutants, and the wider exclusion \
         check does not neutralize a configuration file; extend the check \
         before adding one"
    );
    Ok(())
}

/// Neutralize every `mutants::skip` in the tool's corpus.
fn neutralize_corpus(root: &Path, corpus: &[String]) -> Result<()> {
    for file in corpus {
        let original = files::read(root, file)?;
        if let Some(neutralized) = exclusions::neutralize(&original)? {
            files::write(root, file, &neutralized.source)?;
        }
    }
    Ok(())
}

/// The lane's arguments with one extra whole-file exclusion.
fn seeded_args(lane: &Lane, file: &str) -> Vec<String> {
    let mut args = lane.corpus_args();
    args.push("--exclude".to_owned());
    args.push(file.to_owned());
    args
}

/// Locate every suppressed record's item in the disposable copy.
fn locate_suppressed(root: &Path, suppressed: &[Mutant]) -> Result<Vec<LocatedScope>> {
    let mut by_file: BTreeMap<&str, Vec<Mutant>> = BTreeMap::new();
    for record in suppressed {
        by_file
            .entry(record.file.as_str())
            .or_default()
            .push(record.clone());
    }
    let mut located = Vec::new();
    for (file, records) in by_file {
        let text = files::read(root, file)?;
        located.extend(scope::locate(file, &text, &records)?);
    }
    Ok(located)
}

/// The records `counterfactual` has that `effective` does not, as a multiset.
///
/// A record in `effective` that the counterfactual never enumerated is an
/// observation error: an exclusion can remove a mutation, never add one.
///
/// # Errors
///
/// Returns an error when `effective` contains a record, or more copies of a
/// record, that `counterfactual` did not enumerate.
pub(super) fn difference(counterfactual: &[Mutant], effective: &[Mutant]) -> Result<Vec<Mutant>> {
    let mut available: BTreeMap<Key, Vec<&Mutant>> = BTreeMap::new();
    for record in counterfactual {
        available.entry(record.key()).or_default().push(record);
    }
    for record in effective {
        let entry = available.get_mut(&record.key()).with_context(|| {
            format!(
                concat!(
                    "the effective lane selected {} but the counterfactual did not ",
                    "enumerate it; the tool's selection changed for a reason other ",
                    "than an exclusion",
                ),
                record.coordinate()
            )
        })?;
        entry.pop().with_context(|| {
            format!(
                concat!(
                    "the effective lane selected {} more times than the ",
                    "counterfactual enumerated it",
                ),
                record.coordinate()
            )
        })?;
    }
    Ok(available.into_values().flatten().cloned().collect())
}
