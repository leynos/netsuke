//! Unit tests for Netsuke manifest AST deserialization.
//!
//! The cases are split by manifest domain across `tests/ast_tests/` so no file
//! exceeds the repository's 400-line limit.

#[path = "ast_tests/actions.rs"]
mod actions;

#[path = "ast_tests/console.rs"]
mod console;

#[path = "ast_tests/custom_tags.rs"]
mod custom_tags;

#[path = "ast_tests/dependency_order.rs"]
mod dependency_order;

#[path = "ast_tests/dependency_only.rs"]
mod dependency_only;

#[path = "ast_tests/descriptions.rs"]
mod descriptions;
#[path = "ast_tests/equivalence.rs"]
mod equivalence;
#[path = "ast_tests/legacy_shapes.rs"]
mod legacy_shapes;
#[path = "ast_tests/macros.rs"]
mod macros;
#[path = "ast_tests/manifest_files.rs"]
mod manifest_files;
#[path = "ast_tests/parsing.rs"]
mod parsing;
#[path = "ast_tests/recipe.rs"]
mod recipe;
#[path = "ast_tests/string_or_list.rs"]
mod string_or_list;
#[path = "ast_tests/support.rs"]
mod support;
#[path = "ast_tests/typed_paths.rs"]
mod typed_paths;
