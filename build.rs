//! Build script for Netsuke.
//!
//! This script performs four main tasks:
//! - Generate the CLI manual page into `target/generated-man/<target>/<profile>` for release
//!   packaging.
//! - Generate Bash, Elvish, Fish, PowerShell, and Zsh completion files into
//!   `target/generated-completions/<target>/<profile>` from the same Clap command tree.
//!
//!   A build with the `lint` feature writes both into a `lint/` subdirectory
//!   instead, because its command tree has a `check` subcommand the release
//!   artefacts must not carry.
//! - Audit localization keys declared across the five key tables —
//!   `src/localization/keys.rs`, `src/localization/check_keys.rs`,
//!   `src/localization/clap_error_keys.rs`,
//!   `src/localization/manifest_keys.rs`, and
//!   `src/localization/shell_keys.rs` — against the Fluent bundles in
//!   `locales/*/messages.ftl`, failing the build if any declared key is missing
//!   from a locale.
//! - Give the Windows binaries the same main-thread stack as Linux.
use cap_std::{ambient_authority, fs::Dir};
use clap::CommandFactory;
use clap_complete::aot::{Shell, generate_to};
use clap_mangen::Man;
use std::{
    env,
    path::{Path, PathBuf},
};
use time::{OffsetDateTime, format_description::well_known::Iso8601};

/// Calendar date used when `SOURCE_DATE_EPOCH` is unset or invalid.
///
/// Keeping a fixed fallback makes builds reproducible when the build system
/// does not supply the reproducible-builds epoch.
const FALLBACK_DATE: &str = "1970-01-01";

// The build script recompiles a slice of the library as its own crate so that
// `cli::Cli::command()` (used for man-page and completion generation) can be
// constructed, and so that the localisation audit can read the declared key
// registry.
//
// The slice is named file by file rather than by pulling in `src/cli/mod.rs`,
// because that would drag the whole `cli` subtree: configuration discovery,
// merging, diagnostics, and localised value parsing, none of which is
// reachable here. Runtime discovery is excluded deliberately: the build script
// does not perform discovery, and compiling it here would pull its ambient
// canonicalisation boundary into this separate compilation unit. Recompiling
// only what is reachable keeps rustc's unused-item analysis meaningful here
// instead of requiring module-wide `#[expect(dead_code)]` suppressions that
// would also mask genuinely dead library code.
//
// The library modules below are laid out to keep this slice small:
// `src/cli/command.rs` holds command-schema and default-command behaviour,
// including `Cli::with_default_command`, with runtime preferences in
// `src/cli/preferences.rs` and the localisation-aware parsing entry point in
// `src/cli/parser/mod.rs`; matching logic is split out of `src/host/pattern.rs`
// into `src/host/matching.rs`. Adding a dependency on anything outside this
// slice will surface here as a compile error, which is the intended signal.
//
// The slice keeps the library's public module tree. A re-export inside a
// private module is unreachable, so rustc reports it as an unused import even
// though the library crate consumes it; declaring these modules `pub` the way
// `src/lib.rs` does keeps that analysis about this compilation unit's real
// reachability rather than about a visibility the source never had.
#[path = "src/cli"]
pub mod cli {
    //! The Clap schema slice of `src/cli`, mirroring `src/cli/mod.rs`.

    pub mod config;
    mod validation;

    mod help;

    mod command;

    pub use command::Cli;
    pub use config::{AccessibilityPolicy, ColourPolicy, EmojiPolicy, ProgressPolicy};
}

#[path = "src/cli/localization/mod.rs"]
mod cli_localization;
// The build-script slice compiles pattern syntax without runtime matching.
#[path = "src/host/pattern.rs"]
mod host_pattern;
#[path = "src/job_range.rs"]
mod job_range;

/// The trusted shell vocabulary the CLI schema names in `shells` definitions.
///
/// `ShellDefinition` stores a validated [`ShellName`] and classifies its
/// executable by [`HostFamily`], so the slice cannot describe the schema
/// without these types. Only the vocabulary is compiled: resolution and
/// execution stay outside the build script.
#[path = "src/shell_selection/mod.rs"]
pub mod shell_selection;

/// The locale registry, shared with the library crate.
///
/// Both `localization` and the audit reach the registry through
/// `crate::locale_catalogues`, so it is declared at this crate's root under
/// that name. It is public because `localization` re-exports it, and a private
/// module cannot be re-exported from a public path. The build script itself
/// reads `SUPPORTED_LOCALES` to emit one `rerun-if-changed` directive per
/// catalogue.
#[path = "src/locale/catalogues.rs"]
pub mod locale_catalogues;

mod build_l10n_audit;

/// Message rendering, shared with the library crate.
///
/// Exposed as `crate::localization`, which `cli`, `cli::l10n`, and
/// `host_pattern` reach for `localization::keys` when building the clap
/// command for man-page generation. Public so its `locales` re-export stays
/// reachable at `crate::localization::locales`.
#[path = "src/localization/mod.rs"]
pub mod localization;

/// Compute the manual page date from `SOURCE_DATE_EPOCH`.
///
/// Returns the epoch parsed as a Unix timestamp formatted as an ISO 8601 date;
/// when the variable is unset or malformed the [`FALLBACK_DATE`] is returned so
/// the generated page stays deterministic.
#[expect(
    clippy::disallowed_methods,
    reason = "SOURCE_DATE_EPOCH is the reproducible-builds contract: the build system supplies it to the build script's process, so there is no seam to inject it through"
)]
fn manual_date() -> String {
    let Ok(raw) = env::var("SOURCE_DATE_EPOCH") else {
        return FALLBACK_DATE.into();
    };

    let Ok(ts) = raw.parse::<i64>() else {
        println!(
            "cargo:warning=Invalid SOURCE_DATE_EPOCH '{raw}'; expected integer seconds since Unix epoch; falling back to {FALLBACK_DATE}"
        );
        return FALLBACK_DATE.into();
    };

    let Ok(dt) = OffsetDateTime::from_unix_timestamp(ts) else {
        println!(
            "cargo:warning=Invalid SOURCE_DATE_EPOCH '{raw}'; not a valid Unix timestamp; falling back to {FALLBACK_DATE}"
        );
        return FALLBACK_DATE.into();
    };

    dt.format(&Iso8601::DATE).unwrap_or_else(|_| {
        println!(
            "cargo:warning=Invalid SOURCE_DATE_EPOCH '{raw}'; formatting failed; falling back to {FALLBACK_DATE}"
        );
        FALLBACK_DATE.into()
    })
}

/// Subdirectory separating artefacts generated with a non-default feature set.
///
/// The `lint` feature adds the `check` subcommand, so the man page and
/// completions differ by feature set. Sharing one directory let whichever
/// build ran the script last decide what a test read: a default-feature build
/// overwrote the files an all-features test, whose cached build script did not
/// rerun, then checked for `check`. The default set keeps the bare path that
/// release staging reads.
const FEATURE_VARIANT: Option<&str> = if cfg!(feature = "lint") {
    Some("lint")
} else {
    None
};

/// Return the generated-artefact directory for this build's target triple and profile.
///
/// Uses the `target/{artefact}/{target}/{profile}` layout so man pages and
/// completions never mix between artefacts, host builds, and cross builds, and
/// appends [`FEATURE_VARIANT`] so they never mix between feature sets either.
#[expect(
    clippy::disallowed_methods,
    reason = "TARGET and PROFILE are set by Cargo for the build script alone; nothing else knows the triple and profile being built, so they cannot be passed in"
)]
fn out_dir_for_target_profile(artefact: &str) -> PathBuf {
    let target = env::var("TARGET").unwrap_or_else(|_| "unknown-target".into());
    let profile = env::var("PROFILE").unwrap_or_else(|_| "unknown-profile".into());
    let directory = PathBuf::from(format!("target/{artefact}/{target}/{profile}"));
    match FEATURE_VARIANT {
        Some(variant) => directory.join(variant),
        None => directory,
    }
}

/// Write one man page into `dir` atomically and return its path.
///
/// The bytes are written to a temporary name inside `dir` and then renamed over
/// the final name, so a failed write never leaves a partial page behind.
///
/// # Errors
///
/// Returns an I/O error when the destination directory cannot be opened or
/// created, the temporary file cannot be written, or the atomic rename fails.
fn write_man_page(data: &[u8], dir: &Path, page_name: &str) -> std::io::Result<PathBuf> {
    let man_dir = if dir.is_relative() {
        let working_dir = Dir::open_ambient_dir(".", ambient_authority())?;
        working_dir.create_dir_all(dir)?;
        working_dir.open_dir(dir)?
    } else {
        // Cargo creates `OUT_DIR` before the build script runs, so this boundary
        // can narrow the build process's ambient authority to that directory.
        Dir::open_ambient_dir(dir, ambient_authority())?
    };
    let temporary_name = format!("{page_name}.tmp");
    man_dir.write(&temporary_name, data)?;
    man_dir.rename(&temporary_name, &man_dir, page_name)?;
    Ok(dir.join(page_name))
}

/// Reserve 8 MiB for the main thread of the Windows binaries.
///
/// Windows reserves 1 MiB by default. An unoptimized build overflows that while
/// parsing a manifest nested to the YAML depth limit, and dies without a
/// diagnostic. Linux already provides 8 MiB.
#[expect(
    clippy::disallowed_methods,
    reason = "CARGO_CFG_TARGET_ENV describes the target being built, not the host; Cargo provides it only through the build script's environment"
)]
fn reserve_windows_main_stack() {
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|target_env| target_env == "msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
}

/// Emit Cargo's `rerun-if-changed` directives for the generated sources.
///
/// Changing any listed file must rerun the build script so the man page and
/// completions stay in sync with the CLI they describe.
fn emit_rerun_directives() {
    // Only the modules this script actually compiles need to trigger a rerun.
    println!("cargo:rerun-if-changed=src/cli/command.rs");
    println!("cargo:rerun-if-changed=src/cli/config/mod.rs");
    println!("cargo:rerun-if-changed=src/cli/config/defaults.rs");
    println!("cargo:rerun-if-changed=src/cli/config/validation.rs");
    println!("cargo:rerun-if-changed=src/cli/config/budget.rs");
    println!("cargo:rerun-if-changed=src/cli/config/no_input.rs");
    println!("cargo:rerun-if-changed=src/cli/config/policy_definitions.rs");
    println!("cargo:rerun-if-changed=src/cli/config/shells/mod.rs");
    println!("cargo:rerun-if-changed=src/cli/config/shells/arguments.rs");
    println!("cargo:rerun-if-changed=src/cli/config/shells/compose.rs");
    println!("cargo:rerun-if-changed=src/cli/config/shells/definition.rs");
    println!("cargo:rerun-if-changed=src/cli/config/shells/executable.rs");
    println!("cargo:rerun-if-changed=src/cli/config/shells/preview.rs");
    println!("cargo:rerun-if-changed=src/cli/config/shells/spelling.rs");
    println!("cargo:rerun-if-changed=src/cli/help.rs");
    println!("cargo:rerun-if-changed=src/cli/validation.rs");
    println!("cargo:rerun-if-changed=src/host/pattern.rs");
    println!("cargo:rerun-if-changed=src/job_range.rs");
    println!("cargo:rerun-if-changed=src/shell_selection/mod.rs");
    println!("cargo:rerun-if-changed=src/shell_selection/built_in/mod.rs");
    println!("cargo:rerun-if-changed=src/shell_selection/host_path/mod.rs");
    println!("cargo:rerun-if-changed=src/shell_selection/name/mod.rs");
    println!("cargo:rerun-if-changed=src/shell_selection/selection/mod.rs");
    // Cargo supplies package metadata, TARGET, and PROFILE itself. Watching
    // their ambient values would invalidate artefacts when tests invoke Cargo
    // with inherited metadata; Cargo.toml and Cargo's build units track them.
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    println!("cargo:rerun-if-changed=src/localization/keys.rs");
    println!("cargo:rerun-if-changed=src/localization/check_keys.rs");
    println!("cargo:rerun-if-changed=src/localization/clap_error_keys.rs");
    println!("cargo:rerun-if-changed=src/localization/manifest_keys.rs");
    println!("cargo:rerun-if-changed=src/localization/shell_keys.rs");
    println!("cargo:rerun-if-changed=src/locale/catalogues.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    // The locale registry owns the catalogue list, so the rerun directives are
    // derived from it rather than repeated by hand.
    for entry in locale_catalogues::SUPPORTED_LOCALES {
        println!(
            "cargo:rerun-if-changed={}",
            build_l10n_audit::catalogue_path(entry.tag()).display()
        );
    }
}

/// Generate and install the CLI manual page under `out_dir`.
///
/// The page is rendered from the same Clap command tree used at runtime, so the
/// installed documentation cannot drift from the actual CLI.
///
/// # Errors
///
/// Returns an error when Cargo's package-version environment is missing, when
/// rendering the command tree fails, or when the generated page cannot be
/// written to its destination.
#[expect(
    clippy::disallowed_methods,
    reason = "CARGO_PKG_VERSION and OUT_DIR are Cargo's own build-script inputs; they describe the crate being compiled and Cargo provides them only through the environment"
)]
fn generate_man_page(out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // Build artefacts preserve the source en-US wording while still using the
    // configured parser metadata, so documentation stays deterministic.
    let cmd = cli::Cli::command();
    let name = cmd
        .get_bin_name()
        .unwrap_or_else(|| cmd.get_name())
        .to_owned();
    let version = env::var("CARGO_PKG_VERSION").map_err(
        |_| "CARGO_PKG_VERSION must be set by Cargo; cannot render manual page without it.",
    )?;
    let man = Man::new(cmd)
        .section("1")
        .source(format!("{name} {version}"))
        .date(manual_date());
    let mut buf = Vec::new();
    man.render(&mut buf)?;
    let page_name = format!("{name}.1");
    let destination = write_man_page(&buf, out_dir, &page_name)?;
    // Publish the destination so the crate's tests can assert the manual page
    // contract (name, location, and `.TH` source) without re-deriving where the
    // build script chose to write it.
    println!(
        "cargo:rustc-env=NETSUKE_GENERATED_MAN_PAGE={}",
        destination.display()
    );
    if let Some(extra_dir) = env::var_os("OUT_DIR") {
        let extra_dir_path = PathBuf::from(extra_dir);
        if let Err(err) = write_man_page(&buf, &extra_dir_path, &page_name) {
            println!(
                "cargo:warning=Failed to stage manual page in OUT_DIR ({}): {err}",
                extra_dir_path.display()
            );
        }
    }
    Ok(())
}

/// Generate shell-completion files under `out_dir` for every supported shell.
///
/// Completions are derived from the same Clap command tree as the man page, so
/// they cannot drift from the shipped CLI surface.
///
/// # Errors
///
/// Returns an error when the output directory cannot be opened or created, or
/// when completion generation fails for a supported shell.
fn generate_completions(out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let working_dir = Dir::open_ambient_dir(".", ambient_authority())?;
    working_dir.create_dir_all(out_dir)?;
    // Keep completion metadata in the same source en-US wording as the manual.
    let cli_command = cli::Cli::command();
    let name = cli_command
        .get_bin_name()
        .unwrap_or_else(|| cli_command.get_name())
        .to_owned();

    for shell in [
        Shell::Bash,
        Shell::Elvish,
        Shell::Fish,
        Shell::PowerShell,
        Shell::Zsh,
    ] {
        let mut completion_command = cli::Cli::command();
        generate_to(shell, &mut completion_command, &name, out_dir)?;
    }

    // Publish the directory so tests can inspect the exact generated artefacts
    // rather than recreating the generator's path and file-name conventions.
    println!(
        "cargo:rustc-env=NETSUKE_GENERATED_COMPLETIONS_DIR={}",
        out_dir.display()
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Keep runtime-only localization out of the build-script source slice.
    println!("cargo:rustc-cfg=netsuke_runtime");
    emit_rerun_directives();
    reserve_windows_main_stack();
    build_l10n_audit::audit_localization_keys()?;
    generate_man_page(&out_dir_for_target_profile("generated-man"))?;
    generate_completions(&out_dir_for_target_profile("generated-completions"))
}
