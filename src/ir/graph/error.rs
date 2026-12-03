//! Error types for intermediate-representation construction.
//!
//! Keeps recoverable validation failures separate from the graph containers so
//! callers can inspect stable IR diagnostics without coupling to storage.

use crate::localization::LocalizedMessage;
use camino::Utf8PathBuf;
use thiserror::Error;

/// Errors produced during IR generation.
///
/// Each variant documents a distinct validation failure encountered while
/// constructing the intermediate representation from a manifest.
///
/// # Examples
///
/// ```
/// use netsuke::ir::IrGenError;
/// use netsuke::localization::{self, keys};
/// use serde::ser::Error as _;
///
/// fn describe(err: IrGenError) -> String {
///     match err {
///         IrGenError::EmptyRule { target_name, .. } => {
///             format!("{target_name} missing rule")
///         },
///         other => other.to_string(),
///     }
/// }
///
/// assert_eq!(
///     describe(IrGenError::EmptyRule {
///         target_name: "app".into(),
///         message: localization::message(keys::IR_EMPTY_RULE),
///     }),
///     "app missing rule"
/// );
/// ```
#[derive(Debug, Error)]
pub enum IrGenError {
    /// Raised when a directly deserialized manifest violates recipe rules.
    #[error("{message}")]
    InvalidManifest {
        /// Stable schema diagnostic identifying the violated recipe rule.
        message: &'static str,
    },

    /// Raised when a target references a rule that is not defined in the
    /// manifest.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    /// use serde::ser::Error as _;
    ///
    /// let err = IrGenError::RuleNotFound {
    ///     target_name: "app".into(),
    ///     rule_name: "compile".into(),
    ///     message: localization::message(keys::IR_RULE_NOT_FOUND),
    /// };
    /// assert!(matches!(
    ///     err,
    ///     IrGenError::RuleNotFound { rule_name, .. }
    ///         if rule_name == "compile"
    /// ));
    /// ```
    #[error("{message}")]
    RuleNotFound {
        /// Name of the target referencing the missing rule.
        target_name: String,
        /// Rule identifier that was not declared.
        rule_name: String,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Triggered when multiple rule names are supplied for a single target.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    /// use serde::ser::Error as _;
    ///
    /// let err = IrGenError::MultipleRules {
    ///     target_name: "lib".into(),
    ///     rules: vec!["c".into(), "cpp".into()],
    ///     message: localization::message(keys::IR_MULTIPLE_RULES),
    /// };
    /// if let IrGenError::MultipleRules { rules, .. } = err {
    ///     assert_eq!(
    ///         rules,
    ///         vec!["c".to_owned(), "cpp".to_owned()]
    ///     );
    /// }
    /// ```
    #[error("{message}")]
    MultipleRules {
        /// Name of the target that specified conflicting rules.
        target_name: String,
        /// Lexically smallest supplied rule identifiers, in ascending order.
        ///
        /// Duplicates are retained, so a selector naming the same rule twice
        /// reports it twice. The list is capped at eight names: a selector
        /// supplying more reports its eight smallest here and states the
        /// omitted count in `message`.
        rules: Vec<String>,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Returned when a target declares no rule at all.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    /// use serde::ser::Error as _;
    ///
    /// let err = IrGenError::EmptyRule {
    ///     target_name: "docs".into(),
    ///     message: localization::message(keys::IR_EMPTY_RULE).with_arg("target", "docs"),
    /// };
    /// if let IrGenError::EmptyRule { target_name, .. } = err {
    ///     assert_eq!(target_name, "docs");
    /// }
    /// ```
    #[error("{message}")]
    EmptyRule {
        /// Target lacking an associated rule.
        target_name: String,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Indicates that more than one build edge produces the same output file.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    /// use serde::ser::Error as _;
    ///
    /// let err = IrGenError::DuplicateOutput {
    ///     outputs: vec!["obj.o".into()],
    ///     message: localization::message(keys::IR_DUPLICATE_OUTPUTS),
    /// };
    /// if let IrGenError::DuplicateOutput { outputs, .. } = err {
    ///     assert_eq!(
    ///         outputs,
    ///         vec!["obj.o".to_owned()]
    ///     );
    /// }
    /// ```
    #[error("{message}")]
    DuplicateOutput {
        /// Outputs produced by more than one build edge.
        outputs: Vec<String>,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Emitted when a cycle exists in the target graph.
    ///
    /// ```
    /// use camino::Utf8PathBuf;
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    /// use serde::ser::Error as _;
    ///
    /// let err = IrGenError::CircularDependency {
    ///     cycle: vec![Utf8PathBuf::from("a"), Utf8PathBuf::from("a")],
    ///     missing_dependencies: Vec::new(),
    ///     message: localization::message(keys::IR_CIRCULAR_DEPENDENCY),
    /// };
    /// if let IrGenError::CircularDependency { cycle, .. } = err {
    ///     assert_eq!(
    ///         cycle,
    ///         vec![Utf8PathBuf::from("a"), Utf8PathBuf::from("a")]
    ///     );
    /// }
    /// ```
    #[error("{message}")]
    CircularDependency {
        /// Sequence of outputs that forms the dependency cycle.
        cycle: Vec<Utf8PathBuf>,
        /// Dependencies that could not be resolved during analysis.
        missing_dependencies: Vec<(Utf8PathBuf, Utf8PathBuf)>,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Wraps failures encountered while serialising an action to JSON.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    /// use serde::ser::Error as _;
    ///
    /// let source = serde_json::Error::custom("invalid action");
    /// let err = IrGenError::ActionSerialisation {
    ///     source,
    ///     message: localization::message(keys::IR_ACTION_SERIALISATION),
    /// };
    /// assert!(err.to_string().contains("invalid action"));
    /// ```
    #[error("{message}: {source}")]
    ActionSerialisation {
        /// Underlying serialisation error.
        #[source]
        source: serde_json::Error,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Raised when command interpolation yields an invalid shell snippet.
    ///
    /// `command` may already contain values resolved from the environment,
    /// because `env()` runs while the manifest is rendered. It is retained for
    /// callers that inspect the rejected input, but it is never rendered:
    /// `Display` uses `message` alone, and `reason` is fixed diagnostic text.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    ///
    /// let err = IrGenError::InvalidCommand {
    ///     command: "echo $in `".into(),
    ///     reason: "unmatched backtick",
    ///     message: localization::message(keys::IR_INVALID_COMMAND)
    ///         .with_arg("reason", "unmatched backtick"),
    /// };
    /// assert!(err.to_string().contains("unmatched backtick"));
    /// assert!(!err.to_string().contains("echo $in"));
    /// ```
    #[error("{message}")]
    InvalidCommand {
        /// Rendered command that failed validation; never rendered in output.
        command: String,
        /// Bounded description of the rejected syntax.
        reason: &'static str,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Raised when a `)#` boundary is ambiguous without the `case` grammar.
    ///
    /// A `)` that closes `$()` stays part of the surrounding word, so a `#`
    /// after it is word data. A `)` that terminates a `case` pattern is an
    /// operator, so the same `#` starts a comment instead. Raw source cannot
    /// distinguish the two, so the scanner fails closed and reports where the
    /// boundary sits rather than quoting the recipe, which may itself carry
    /// executable syntax.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    ///
    /// let err = IrGenError::AmbiguousSubstitutionBoundary {
    ///     position: 42,
    ///     message: localization::message(keys::IR_AMBIGUOUS_SUBSTITUTION_BOUNDARY)
    ///         .with_arg("position", 42),
    /// };
    /// assert!(matches!(
    ///     err,
    ///     IrGenError::AmbiguousSubstitutionBoundary { position, .. } if position == 42
    /// ));
    /// ```
    #[error("{message}")]
    AmbiguousSubstitutionBoundary {
        /// One-based character offset of the ambiguous `)`.
        position: usize,
        /// Localized error message.
        message: LocalizedMessage,
    },

    /// Raised when delayed path-placeholder expansion exhausts its byte budget.
    ///
    /// Manifest rendering bounds the template text, but each accepted
    /// `{{ ins }}` or `{{ outs }}` marker is later replaced by a complete path
    /// list. The variant retains only the configured ceiling: command text and
    /// path data are manifest-controlled and never appear in the diagnostic.
    ///
    /// ```
    /// use netsuke::ir::IrGenError;
    /// use netsuke::localization::{self, keys};
    ///
    /// let err = IrGenError::RecipeExpansionBudgetExceeded {
    ///     limit: 64,
    ///     message: localization::message(keys::IR_RECIPE_EXPANSION_BUDGET_EXCEEDED)
    ///         .with_arg("limit", 64),
    /// };
    /// assert!(matches!(
    ///     err,
    ///     IrGenError::RecipeExpansionBudgetExceeded { limit, .. } if limit == 64
    /// ));
    /// ```
    #[error("{message}")]
    RecipeExpansionBudgetExceeded {
        /// Configured rendered-manifest byte ceiling.
        limit: u64,
        /// Localized error message.
        message: LocalizedMessage,
    },
}
