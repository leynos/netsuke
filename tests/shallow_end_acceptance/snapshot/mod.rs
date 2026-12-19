//! Snapshot the normalized shallow-end observation (OBL-2, OBL-3).
//!
//! A semantic assertion says the run did each thing right; a snapshot says the
//! whole observation has not changed shape. The plan asks for both, so this
//! module renders one observation into a stable text form — the Ninja
//! invocation, the planned commands, the traced process tree, the default
//! diagnostics, and the workspace delta — and snapshots it under
//! `tests/shallow_end_acceptance/snapshots/`.
//!
//! Normalization replaces only what a different host would legitimately change:
//! the temporary root, the temporary workspace path, the temporary build-file
//! name, and Ninja's own `[N/M]` status line, whose wording varies with the Ninja
//! release. Netsuke's own lines, including Fluent isolation marks, stay exact.
//!
//! Scope and reuse policy: local to the shallow-end acceptance crate.

use camino::Utf8Path;
use std::collections::BTreeMap;
use test_support::shallow_end::{ShallowEndObservation, TraceFindings};
use test_support::syscall_trace::execve::StartedProgram;

/// Render an observation as the normalized text a snapshot records.
///
/// `workspace` is replaced with `[WS]` in every path, and `root` with `[ROOT]`
/// afterwards so `TMPDIR` paths normalize too.
#[must_use]
pub fn render(
    observation: &ShallowEndObservation,
    workspace: &Utf8Path,
    root: &Utf8Path,
) -> String {
    let mut out = String::new();
    out.push_str("status: ");
    out.push_str(if observation.status.success() {
        "success"
    } else {
        "failure"
    });
    out.push('\n');

    render_ninja(&mut out, observation, workspace, root);
    if let Some(trace) = &observation.trace {
        render_trace(&mut out, trace, workspace, root);
    }

    out.push_str("stdout:\n");
    for line in normalize_stream(&observation.stdout, workspace, root) {
        out.push_str("  ");
        out.push_str(&line);
        out.push('\n');
    }

    out.push_str("stderr:\n");
    for line in normalize_stream(&observation.stderr, workspace, root) {
        out.push_str("  ");
        out.push_str(&line);
        out.push('\n');
    }

    out.push_str("workspace delta:\n");
    for path in observation.delta.added_paths() {
        out.push_str("  + ");
        out.push_str(path.as_str());
        out.push('\n');
    }
    for path in observation.delta.modified_paths() {
        out.push_str("  ~ ");
        out.push_str(path.as_str());
        out.push('\n');
    }
    for path in observation.delta.removed_paths() {
        out.push_str("  - ");
        out.push_str(path.as_str());
        out.push('\n');
    }

    out.push_str("proxy requests: ");
    out.push_str(&observation.proxy_requests.to_string());
    out.push('\n');
    out
}

/// Render the portable tier's Ninja invocation.
fn render_ninja(
    out: &mut String,
    observation: &ShallowEndObservation,
    workspace: &Utf8Path,
    root: &Utf8Path,
) {
    out.push_str("ninja invocations: ");
    out.push_str(&observation.ninja.len().to_string());
    out.push('\n');
    if let Some(invocation) = observation.ninja.first() {
        let argv: Vec<String> = invocation
            .argv
            .iter()
            .map(|argument| normalize_argument(argument, workspace, root))
            .collect();
        out.push_str("ninja argv: ");
        out.push_str(&argv.join(" "));
        out.push('\n');
        out.push_str("ninja working directory: ");
        out.push_str(&normalize_text(
            &invocation.working_directory,
            workspace,
            root,
        ));
        out.push('\n');
        out.push_str("ninja witness: ");
        out.push_str(invocation.witness.as_deref().unwrap_or("<absent>"));
        out.push('\n');
        out.push_str("planned commands:\n");
        for command in &invocation.planned_commands {
            out.push_str("  - ");
            out.push_str(command);
            out.push('\n');
        }
    }
}

/// Render the traced tier's process tree and network evidence.
fn render_trace(out: &mut String, trace: &TraceFindings, workspace: &Utf8Path, root: &Utf8Path) {
    let first_by_pid: BTreeMap<u32, &StartedProgram> =
        trace
            .programs
            .iter()
            .fold(BTreeMap::new(), |mut map, program| {
                map.entry(program.pid).or_insert(program);
                map
            });
    out.push_str("process tree:\n");
    for program in &trace.programs {
        let parent = trace
            .tree
            .parent_of(program.pid)
            .and_then(|parent_pid| first_by_pid.get(&parent_pid))
            .map_or_else(
                || "<harness>".to_owned(),
                |parent| display_program(&parent.program),
            );
        let argv: Vec<String> = program
            .argv
            .iter()
            .enumerate()
            .map(|(index, argument)| {
                if index == 0 {
                    display_program(argument)
                } else {
                    normalize_argument(argument, workspace, root)
                }
            })
            .collect();
        out.push_str("  - ");
        out.push_str(&parent);
        out.push_str(" -> ");
        out.push_str(&argv.join(" "));
        out.push('\n');
    }
    out.push_str("trace network attempts: ");
    out.push_str(&trace.network.len().to_string());
    out.push('\n');
}

/// Normalize one captured stream's lines for a snapshot.
fn normalize_stream(stream: &str, workspace: &Utf8Path, root: &Utf8Path) -> Vec<String> {
    stream
        .lines()
        .map(|line| normalize_line(line, workspace, root))
        .filter(|line| !line.is_empty())
        .collect()
}

/// Normalize one line: replace host paths and Ninja's own status line.
fn normalize_line(line: &str, workspace: &Utf8Path, root: &Utf8Path) -> String {
    let normalized = normalize_text(line, workspace, root);
    if is_ninja_status(&normalized) {
        "[NINJA STATUS LINE]".to_owned()
    } else {
        normalized
    }
}

/// Normalize one argument, replacing the temporary build-file path with a
/// stable marker.
fn normalize_argument(argument: &str, workspace: &Utf8Path, root: &Utf8Path) -> String {
    let normalized = normalize_text(argument, workspace, root);
    if normalized.starts_with("[ROOT]/tmp/netsuke.")
        && Utf8Path::new(&normalized)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ninja"))
    {
        "[BUILD_FILE]".to_owned()
    } else {
        normalized
    }
}

/// Replace the workspace and root paths in `text` with stable markers.
fn normalize_text(text: &str, workspace: &Utf8Path, root: &Utf8Path) -> String {
    text.replace(workspace.as_str(), "[WS]")
        .replace(root.as_str(), "[ROOT]")
}

/// Return a stable display name for an executed program path.
fn display_program(path: &str) -> String {
    if path == "/bin/sh" {
        return "/bin/sh".to_owned();
    }
    Utf8Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), str::to_owned)
}

/// Report whether `line` is Ninja's own `[N/M] <description>` status line.
fn is_ninja_status(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(rest) = trimmed.strip_prefix('[') else {
        return false;
    };
    let Some((counts, _)) = rest.split_once(']') else {
        return false;
    };
    counts.split_once('/').is_some_and(|(current, total)| {
        current.parse::<u32>().is_ok() && total.parse::<u32>().is_ok()
    })
}

#[cfg(test)]
mod tests;
