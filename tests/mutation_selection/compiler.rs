//! Ask the ordinary compiler which poisoned items it reaches.
//!
//! This is the decisive observation of the wider exclusion guarantee. The
//! scratch tree has every suppressed item's body replaced by a call to a name
//! that does not exist. If the ordinary build succeeds, the compiler never
//! reached any of them. If it fails, the diagnostics say which file and line
//! it reached, and that is a policy finding rather than an infrastructure
//! error.
//!
//! The diagnostics are read from the compiler's ordinary human output, whose
//! `-->` location lines are stable and carry the primary span. Cargo's JSON
//! message stream is deliberately not used: this repository's
//! compile-placement contract forbids a test from resolving Cargo artefacts
//! that way, and this observation needs a source location, not an artefact.
//! An unsuccessful build whose locations match no poisoned item is *not*
//! evidence. A missing toolchain, an unrelated compile error, or unparsable
//! output is reported as an observation failure so it cannot be mistaken for
//! an over-broad exclusion.

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use anyhow::{Context, Result};

use test_support::bounded_process::limited::output_within_limited;

use super::catalogue::STREAM_LIMIT;

/// A diagnostic's primary location.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hit {
    /// Repository-relative file the compiler named.
    pub file: String,
    /// One-based line the compiler named.
    pub line: usize,
}

/// The compiler's verdict and the locations its error diagnostics named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// Whether the ordinary build succeeded.
    pub success: bool,
    /// Error locations the compiler named, whether or not they are relevant.
    pub hits: Vec<Hit>,
    /// A bounded tail of the diagnostics, for an observation failure.
    pub diagnostics: String,
}

/// The target set a probe compiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Targets {
    /// The library, binary, example, and test targets `cargo test
    /// --all-features` builds.
    Ordinary,
    /// The library target alone, for a seeded library module.
    Library,
}

impl Targets {
    /// The Cargo flags that select this target set.
    #[must_use]
    pub fn flags(self) -> &'static [&'static str] {
        match self {
            Self::Ordinary => &["--lib", "--bins", "--examples", "--tests"],
            Self::Library => &["--lib"],
        }
    }
}

/// Run `cargo check --all-features` over the poisoned tree for `targets`.
///
/// [`Targets::Ordinary`] is the target set `cargo test --all-features`
/// builds, which is the build the ordinary mutation lane judges mutants with,
/// including examples: Cargo builds them even when no test target is named.
/// [`Targets::Library`] is the narrower set used by the seeded control, whose
/// subject is a library module.
///
/// `target` is the caller's absolute Cargo target directory, so dependency
/// artefacts are shared rather than rebuilt in a private cache. `CARGO_HOME`
/// and the compiler wrapper are inherited unchanged, as is the feature set the
/// mutation lane uses.
///
/// Whether a failure reached a poisoned item is the caller's decision: a
/// location in a dependency or an unrelated file is an observation problem,
/// not evidence about exclusions.
///
/// # Errors
///
/// Returns an error when the compiler cannot be started, exceeds `deadline`, or
/// writes more than [`STREAM_LIMIT`] to either stream.
pub fn check(root: &Path, target: &Path, deadline: Duration, targets: Targets) -> Result<Build> {
    let mut command = Command::new("cargo");
    command
        .args(["check", "--locked", "--all-features"])
        .args(targets.flags())
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_TERM_COLOR", "never")
        .current_dir(root);
    let output = output_within_limited(&mut command, deadline, STREAM_LIMIT)
        .with_context(|| format!("run the {targets:?} compiler probe over {}", root.display()))?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    Ok(Build {
        success: output.status.success(),
        hits: parse(&stderr, root),
        diagnostics: tail(&stderr),
    })
}

/// Collect the primary source locations from rustc's error diagnostics.
///
/// A location line begins with `-->` and is written as `path:line:column`.
/// Only locations belonging to an `error` diagnostic are collected: a warning
/// cannot occur inside a replaced body, but an unrelated warning elsewhere must
/// not be mistaken for evidence.
fn parse(stderr: &str, root: &Path) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut is_error = false;
    for line in stderr.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("error") {
            is_error = true;
        } else if is_non_error_header(trimmed) {
            is_error = false;
        }
        if !is_error {
            continue;
        }
        let Some(location) = trimmed.strip_prefix("-->") else {
            continue;
        };
        if let Some(hit) = parse_location(location.trim(), root) {
            hits.push(hit);
        }
    }
    hits.sort();
    hits.dedup();
    hits
}

/// True when `line` starts a diagnostic level that is not an error.
fn is_non_error_header(line: &str) -> bool {
    if line.starts_with("warning") || line.starts_with("note") {
        return true;
    }
    line.starts_with("help")
}

/// Parse one `path:line:column` location.
fn parse_location(location: &str, root: &Path) -> Option<Hit> {
    let (path_and_line, _column) = location.rsplit_once(':')?;
    let (path, line) = path_and_line.rsplit_once(':')?;
    let parsed = line.parse::<usize>().ok()?;
    if path.is_empty() || parsed == 0 {
        return None;
    }
    Some(Hit {
        file: normalize(root, path),
        line: parsed,
    })
}

/// Convert a diagnostic path to the repository-relative, slash-separated form.
fn normalize(root: &Path, file_name: &str) -> String {
    let path = PathBuf::from(file_name);
    let relative = if path.is_absolute() {
        path.strip_prefix(root).map_or_else(
            |_| file_name.to_owned(),
            |relative| relative.to_string_lossy().into_owned(),
        )
    } else {
        file_name.to_owned()
    };
    relative.replace('\\', "/")
}

/// The last few lines of `text`, so a failure message stays bounded.
fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().rev().take(20).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    //! Diagnostics become hits; an unrelated failure is not one.

    use super::{Hit, Targets, is_non_error_header, normalize, parse, parse_location};

    /// One rustc diagnostic in the ordinary human format.
    const DIAGNOSTIC: &str = concat!(
        "error[E0425]: cannot find function `zzq_scope_0` in this scope\n",
        " --> src/example.rs:7:9\n",
        "  |\n",
        "7 |     zzq_scope_0();\n",
        "  |     ^^^^^^^^^^^ not found in this scope\n",
    );

    #[test]
    fn target_sets_select_the_expected_cargo_flags() {
        assert_eq!(
            Targets::Ordinary.flags(),
            ["--lib", "--bins", "--examples", "--tests"].as_slice(),
            "the ordinary probe must use the cargo test target set"
        );
        assert_eq!(
            Targets::Library.flags(),
            ["--lib"].as_slice(),
            "the seeded probe must use the library target set"
        );
    }

    #[test]
    fn non_error_headers_are_recognised() {
        for header in ["warning: unused", "note: defined here", "help: try this"] {
            assert!(
                is_non_error_header(header),
                "{header:?} must not be treated as an error header"
            );
        }
        assert!(
            !is_non_error_header("error[E0425]: missing"),
            "an error header must stay an error"
        );
    }

    #[test]
    fn an_error_location_becomes_a_hit() {
        let hits = parse(DIAGNOSTIC, std::path::Path::new("/scratch"));
        assert_eq!(
            hits,
            vec![Hit {
                file: "src/example.rs".to_owned(),
                line: 7
            }],
            "the primary location must be reported"
        );
    }

    #[test]
    fn several_diagnostics_are_collected_and_deduplicated() {
        let stream = format!("{DIAGNOSTIC}{DIAGNOSTIC}");
        let hits = parse(&stream, std::path::Path::new("/scratch"));
        assert_eq!(hits.len(), 1, "an identical location must appear once");
    }

    #[test]
    fn a_warning_location_is_not_evidence() {
        let stream = concat!(
            "warning: unused variable: `value`\n",
            " --> src/example.rs:7:9\n",
        );
        let hits = parse(stream, std::path::Path::new("/scratch"));
        assert!(
            hits.is_empty(),
            "only an error diagnostic is evidence of a compiled poison"
        );
    }

    #[test]
    fn an_unparsable_location_is_ignored() {
        let stream = "error: could not compile `netsuke` due to 2 previous errors\n";
        let hits = parse(stream, std::path::Path::new("/scratch"));
        assert!(
            hits.is_empty(),
            "a build failure without a location is not evidence"
        );
    }

    #[test]
    fn a_location_without_line_or_column_is_ignored() {
        assert!(
            parse_location("src/example.rs", std::path::Path::new("/scratch")).is_none(),
            "a path without a position must not become a hit"
        );
        assert!(
            parse_location("src/example.rs:zero:9", std::path::Path::new("/scratch")).is_none(),
            "a non-numeric line must not become a hit"
        );
    }

    #[test]
    fn relative_paths_are_unchanged() {
        assert_eq!(
            normalize(std::path::Path::new("/scratch"), "src/example.rs"),
            "src/example.rs",
            "a relative path must be unchanged"
        );
    }

    // `/scratch` has no root on Windows, so the absolute case needs the
    // platform's own path syntax; the normalization to slashes is the same.
    #[cfg(unix)]
    #[test]
    fn an_absolute_posix_path_is_made_repository_relative() {
        assert_eq!(
            normalize(std::path::Path::new("/scratch"), "/scratch/src/example.rs"),
            "src/example.rs",
            "a path under the scratch root must lose its prefix"
        );
    }

    #[cfg(windows)]
    #[test]
    fn an_absolute_windows_path_is_made_repository_relative() {
        assert_eq!(
            normalize(
                std::path::Path::new(r"C:\scratch"),
                r"C:\scratch\src\example.rs"
            ),
            "src/example.rs",
            "a path under the scratch root must lose its prefix and use slashes"
        );
    }
}
