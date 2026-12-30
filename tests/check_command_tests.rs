//! End-to-end contracts for the `netsuke check` command.
//!
//! These run the built binary, because the properties under test are the ones
//! only the process boundary can show: the exit code, which stream each
//! document reaches, and that stdout stays empty when a run fails in JSON
//! mode. The child modules group output, policy, collection-limit,
//! explanation, truncation, and CLI JSON fixture contracts.

#![cfg(feature = "lint")]

#[path = "check_command_tests/support.rs"]
mod support;

#[path = "check_command_tests/output.rs"]
mod output;

#[path = "check_command_tests/policy.rs"]
mod policy;

#[path = "check_command_tests/collection_limit.rs"]
mod collection_limit;

#[path = "check_command_tests/explanation.rs"]
mod explanation;

#[path = "check_command_tests/truncation.rs"]
mod truncation;

#[path = "check_command_tests/cli_json_fixture.rs"]
mod cli_json_fixture;

#[path = "check_command_tests/snippets.rs"]
mod snippets;

#[path = "check_command_tests/indexed_positions.rs"]
mod indexed_positions;
