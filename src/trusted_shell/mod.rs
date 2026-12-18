//! Resolve a trusted shell selection into a complete execution value.
//!
//! Roadmap task 11.2.3 turns a `ShellSelection`, the operator's configured
//! definitions, and the host's own trusted environment into one of two
//! results: a complete execution value carrying the shell's name, one resolved
//! absolute executable, and its fixed arguments; or a typed failure that
//! distinguishes an unknown, unsupported, unavailable, misconfigured, or
//! trusted-environment-misconfigured shell.
//!
//! This module is feature-private. The composition root builds the registry
//! from `CliConfig`, and structured-command validation and lowering consume
//! the value; it is not a general interpreter registry and is not used by the
//! `MiniJinja` `shell()` or `grep()` helpers, legacy `RecipeShell` selection,
//! shebang handling, or general executable discovery. The selection contract,
//! the registry, and the trust boundary are recorded in ADR-0019.
//!
//! A Netsukefile chooses a name from an allow-list and nothing more. No
//! manifest value, command environment, working directory, or workspace search
//! may supply the executable, and no directory is searched unless the
//! operator's own `PATH` lists it as an absolute path.

mod config;
mod diagnostic;
mod environment;
mod error;
mod filesystem;
mod registry;
mod resolved;
mod resolver;
mod search_path;

#[cfg(test)]
mod tests;
