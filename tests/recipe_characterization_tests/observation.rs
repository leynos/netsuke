//! Observation: what lowering and emission actually do with one manifest.
//!
//! Everything here reads the public library boundary — `manifest`, `ir`, and
//! `ninja_gen` — and reduces a result to the ledger's [`Observed`] type. The
//! reduction is deliberately narrow: [`recipe_fact`] is the only function in
//! the crate that reads `Action.recipe`, so task 26.2.1 can retype the recipe
//! representation by editing that one function and no ledger row (`C-12`).
//!
//! Every manifest is loaded with an empty injected environment (`C-8`) and
//! rendered through [`RecipeShell::Posix`], so the same expectations hold on
//! Linux and Windows (`C-10`).

use std::sync::Arc;

use anyhow::{Context, Error, Result, bail, ensure};
use camino::Utf8PathBuf;
use netsuke::{
    ast::{CommandIsolation, Recipe, StringOrList},
    ir::{Action, BuildEdge, BuildGraph, DependencyOrder, IrGenError},
    manifest::{self, EnvReadError, EnvReader},
    ninja_gen::{InterpreterExecutable, RecipeShell, generate_bundle_with_interpreter},
};

use crate::ledger::{LoadRejection, LowerRejection, Lowered, Observed, Row};

/// The environment reader every corpus manifest loads against.
///
/// It answers nothing, which is what a corpus manifest must not need: no
/// corpus manifest may consult the environment (`C-3`, `C-8`). A manifest that
/// does consult it fails to load, and the failure is reported as a fixture
/// defect rather than a corpus observation.
#[must_use]
pub fn empty_env() -> EnvReader {
    Arc::new(|_name: &str| Err(EnvReadError::NotPresent))
}

/// What one edge runs, read from the graph by [`recipe_fact`] alone.
///
/// The names are the action's *text*, not its resolved paths: the corpus keeps
/// placeholder and shell text out entirely (`C-3`), so a command here is the
/// literal string the manifest wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecipeFact {
    /// A scalar command.
    Command(String),
    /// An ordered command list, and whether its entries are isolated.
    CommandList {
        /// The command entries, in order.
        entries: Vec<String>,
        /// Whether the entries run in isolated subshells.
        isolated: bool,
    },
    /// An embedded multi-line script.
    Script(String),
    /// Lowering's dependency-only marker: no executable command.
    DependencyOnly,
    /// An unresolved rule reference. This is the state emission rejects.
    Unresolved(Vec<String>),
}

/// One edge, in insertion order; equal `action_group` values share an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeFact {
    /// The edge's explicit outputs, in declaration order.
    pub outputs: Vec<String>,
    /// What the edge runs.
    pub recipe: RecipeFact,
    /// The action's description, if the selected rule supplied one.
    pub description: Option<String>,
    /// The edge's explicit inputs.
    pub inputs: Vec<String>,
    /// The edge's implicit dependencies.
    pub implicit_deps: Vec<String>,
    /// The edge's order-only dependencies.
    pub order_only_deps: Vec<String>,
    /// The edge's flags.
    pub flags: EdgeFlags,
    /// Which shared action group the edge belongs to.
    ///
    /// Two edges with the same group share one action; the value itself is
    /// opaque and only equality matters.
    pub action_group: u8,
}

/// The boolean flags one edge carries into emission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeFlags {
    /// Ninja treats the outputs as phony.
    pub phony: bool,
    /// The edge runs on every invocation.
    pub always: bool,
    /// The edge's `deps` are ordered serially through dyndep.
    pub serial: bool,
}

/// Read an action's recipe as a ledger fact.
///
/// This is the crate's only reader of `Action.recipe` (`C-12`). It is a `match`
/// with no wildcard over the recipe's variants, so retyping the recipe makes
/// this function fail to compile rather than silently misreport.
#[must_use]
pub fn recipe_fact(recipe: &Recipe) -> RecipeFact {
    match recipe {
        Recipe::Command { command, isolation } => command_fact(command, *isolation),
        Recipe::Script { script } => RecipeFact::Script(script.clone()),
        Recipe::Rule { rule } => RecipeFact::Unresolved(string_list(rule)),
    }
}

/// Reduce a command recipe to its fact, distinguishing the dependency-only
/// marker from a real empty command.
///
/// Lowering encodes "no recipe, dependency-only" as an empty command list, so
/// this is the one place that decision is read back. It is an implementation
/// detail `POL-DEPENDENCY-ONLY` says 26.2.1 replaces.
fn command_fact(command: &StringOrList, isolation: CommandIsolation) -> RecipeFact {
    let isolated = matches!(isolation, CommandIsolation::Isolated);
    match command {
        StringOrList::String(text) => RecipeFact::Command(text.clone()),
        StringOrList::List(entries) => RecipeFact::CommandList {
            entries: entries.clone(),
            isolated,
        },
        StringOrList::Empty => RecipeFact::DependencyOnly,
    }
}

/// The entries of a string-or-list as an owned vector.
fn string_list(items: &StringOrList) -> Vec<String> {
    items.map_each(ToOwned::to_owned)
}

/// Read the whole graph into ledger facts.
fn lowered_facts(graph: &BuildGraph) -> Lowered {
    let mut groups: Vec<(String, u8)> = Vec::new();
    let mut edges = Vec::new();
    for edge in graph.edges() {
        let group = action_group(&mut groups, &edge.action_id);
        let action = graph
            .actions
            .get(&edge.action_id)
            .expect("every lowered edge names an inserted action");
        edges.push(edge_fact(edge, action, group));
    }
    Lowered {
        edges,
        defaults: paths_of(&graph.default_targets),
    }
}

/// Read one edge from the graph into a ledger fact.
///
/// `action_group` is the caller's, because action sharing is a property of the
/// whole graph rather than of one edge.
#[must_use]
pub fn edge_fact(edge: &BuildEdge, action: &Action, action_group: u8) -> EdgeFact {
    EdgeFact {
        outputs: paths_of(&edge.explicit_outputs),
        recipe: recipe_fact(&action.recipe),
        description: action.description.clone(),
        inputs: paths_of(&edge.inputs),
        implicit_deps: paths_of(&edge.implicit_deps),
        order_only_deps: paths_of(&edge.order_only_deps),
        flags: EdgeFlags {
            phony: edge.phony,
            always: edge.always,
            serial: matches!(edge.dependency_order, DependencyOrder::Serial),
        },
        action_group,
    }
}

/// Assign a stable group number to an action identifier.
fn action_group(groups: &mut Vec<(String, u8)>, action_id: &str) -> u8 {
    if let Some((_, group)) = groups.iter().find(|(id, _)| id == action_id) {
        return *group;
    }
    let group = u8::try_from(groups.len()).expect("a corpus graph has fewer than 256 actions");
    groups.push((action_id.to_owned(), group));
    group
}

/// The string form of a path list.
fn paths_of(paths: &[Utf8PathBuf]) -> Vec<String> {
    paths.iter().map(ToString::to_string).collect()
}

/// Observe one corpus manifest end to end.
///
/// Loads, lowers, and then emits a bundle so the delegation rejection and a
/// successful emission are distinguished.
///
/// # Errors
///
/// Returns an error only when the observation cannot proceed — a manifest that
/// will not load *as a fixture*, or a panic from a place other than the
/// delegation rejection. A manifest that fails to load or lower for a corpus
/// reason is a normal observation.
pub fn observe(row: &Row) -> Result<Observed> {
    let path = row.manifest_path();
    let source =
        std::fs::read_to_string(&path).with_context(|| format!("read corpus manifest {path}"))?;
    let manifest = match manifest::from_str_with_env(&source, &empty_env()) {
        Ok(manifest) => manifest,
        Err(error) => return Ok(Observed::LoadRejected(classify_load(&path, &error)?)),
    };
    let graph = match BuildGraph::from_manifest(&manifest) {
        Ok(graph) => graph,
        Err(error) => return Ok(Observed::LowerRejected(classify_lower(&path, &error)?)),
    };
    let lowered = lowered_facts(&graph);
    match emit(&graph) {
        Ok(()) => Ok(Observed::Emitted(lowered)),
        Err(EmitFailure::Delegation) => Ok(Observed::BackendRejectsDelegation(lowered)),
        Err(EmitFailure::Panic(message)) => {
            bail!("manifest {path}: emission panicked unexpectedly: {message}")
        }
        Err(EmitFailure::Error(error)) => {
            Err(error).with_context(|| format!("manifest {path}: emission failed unexpectedly"))
        }
    }
}

/// Compare a row's recorded observation with a fresh one.
///
/// # Errors
///
/// Returns an error naming the manifest, the row's intent, and the two classes
/// when the observed outcome is not the recorded one.
pub fn check_case(row: &Row) -> Result<()> {
    let observed = observe(row)?;
    ensure!(
        observed == row.observed,
        "manifest {} ({}) observed as {} but the ledger records {}",
        row.manifest_path(),
        row.intent.class(),
        observed.class(),
        row.observed.class(),
    );
    Ok(())
}

/// Why emission failed.
enum EmitFailure {
    /// The backend's delegation rejection: a panic in debug builds,
    /// `UnsafeNinjaValue` in release.
    Delegation,
    /// A panic from anywhere else, which the suite must not mistake for the
    /// delegation rejection.
    Panic(String),
    /// A typed generation error.
    Error(Error),
}

/// Emit one bundle, distinguishing the delegation rejection from other panics.
fn emit(graph: &BuildGraph) -> std::result::Result<(), EmitFailure> {
    let interpreter = InterpreterExecutable::from_absolute_path(host_binding())
        .expect("the fixture binding is host-absolute");
    // `catch_unwind` wraps only emission, and `AssertUnwindSafe` is sound here
    // because the graph is read-only during generation and dropped afterwards.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        generate_bundle_with_interpreter(graph, RecipeShell::Posix, &interpreter).map(|_| ())
    }));
    match outcome {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(EmitFailure::Error(Error::new(error))),
        Err(payload) => match panic_message(&payload) {
            Some(message) if message == "rules do not reference other rules" => {
                Err(EmitFailure::Delegation)
            }
            other => Err(EmitFailure::Panic(
                other.unwrap_or_else(|| "<non-string panic payload>".to_owned()),
            )),
        },
    }
}

/// The host-absolute interpreter binding a `Posix` bundle ignores.
///
/// The constructor requires a host-absolute path even though `RecipeShell::Posix`
/// never uses it, so the choice must merely be valid on the running host.
fn host_binding() -> Utf8PathBuf {
    if cfg!(windows) {
        Utf8PathBuf::from("C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe")
    } else {
        Utf8PathBuf::from("/bin/sh")
    }
}

/// Extract the helper text from a panic payload, if it is a string.
fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> Option<String> {
    if let Some(text) = payload.downcast_ref::<&str>() {
        Some((*text).to_owned())
    } else {
        payload.downcast_ref::<String>().cloned()
    }
}

/// Classify a load failure against the closed set of schema rules.
///
/// # Errors
///
/// Returns an error when the failure matches none of the corpus's expected
/// load rejections, which means a fixture is asserting a cause the ledger
/// cannot record.
fn classify_load(path: &str, error: &Error) -> Result<LoadRejection> {
    let text = error_chain(error);
    let has = |needle: &str| text.contains(needle);
    if has("missing one of command, script, or rule") {
        Ok(LoadRejection::MissingRecipe)
    } else if has("are mutually exclusive") {
        Ok(LoadRejection::MutuallyExclusive)
    } else if has("requires a command-list recipe")
        || has("isolated commands require command lists")
    {
        Ok(LoadRejection::IsolationNeedsCommandList)
    } else {
        bail!("manifest {path}: unrecognised load failure: {text}")
    }
}

/// Classify a lowering failure against the closed set of typed errors.
///
/// # Errors
///
/// Returns an error for the variants no corpus manifest should produce, so a
/// fixture that drifts into an unrelated failure is reported rather than
/// recorded.
fn classify_lower(path: &str, error: &IrGenError) -> Result<LowerRejection> {
    match error {
        IrGenError::RuleNotFound {
            target_name,
            rule_name,
            ..
        } => Ok(LowerRejection::RuleNotFound {
            target: target_name.clone(),
            rule: rule_name.clone(),
        }),
        IrGenError::EmptyRule { target_name, .. } => Ok(LowerRejection::EmptyRule {
            target: target_name.clone(),
        }),
        IrGenError::MultipleRules {
            target_name, rules, ..
        } => Ok(LowerRejection::MultipleRules {
            target: target_name.clone(),
            rules: rules.clone(),
        }),
        IrGenError::DuplicateOutput { outputs, .. } => {
            Ok(LowerRejection::DuplicateOutput(outputs.clone()))
        }
        IrGenError::CircularDependency { cycle, .. } => {
            Ok(LowerRejection::CircularDependency(paths_of(cycle)))
        }
        IrGenError::InvalidManifest { .. }
        | IrGenError::InvalidCommand { .. }
        | IrGenError::ActionSerialisation { .. }
        | IrGenError::AmbiguousSubstitutionBoundary { .. } => {
            bail!("manifest {path}: lowering failed for a reason outside the corpus: {error}")
        }
    }
}

/// Join an error and its sources into one searchable string.
///
/// Fluent wraps every placeable in direction-isolate marks, so a message that
/// quotes `command_isolation` does not contain that literal byte sequence.
/// Strip the Unicode formatting characters before matching, so classification
/// reads the prose rather than the renderer's bookkeeping.
fn error_chain(error: &Error) -> String {
    let mut text = error.to_string();
    for cause in error.chain().skip(1) {
        text.push_str(": ");
        text.push_str(&cause.to_string());
    }
    text.chars()
        .filter(|character| !is_isolate_or_format(*character))
        .collect()
}

/// Whether a character is a Fluent direction isolate or similar invisible
/// formatting mark.
///
/// The set is the Unicode bidi-control and format block plus the word joiner,
/// which together cover what a Fluent placeable introduces.
fn is_isolate_or_format(character: char) -> bool {
    matches!(
        character,
        '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{200B}'..='\u{200D}' | '\u{FEFF}'
    )
}
