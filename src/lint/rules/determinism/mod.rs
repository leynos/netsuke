//! Rules about recipes whose result does not follow from their inputs.
//!
//! Netsuke's premise is one static graph decided before Ninja starts. A recipe
//! that detaches a process or re-enters a build tool moves work outside that
//! graph, where Netsuke can neither order it nor know when it finished.

use crate::lint::document::Document;
use crate::lint::registry::Registered;
use crate::lint::rule::{Category, DocumentRule, FindingSink, RuleMeta, Stage};
use crate::lint::severity::{DefaultSeverity, Severity};

use super::recipes::{RecipePart, report_matches, visit_parts};
use super::shellscan;

/// Register this module's rules.
#[must_use]
pub fn rules() -> Vec<Registered> {
    vec![
        Registered::Document(&BackgroundJob),
        Registered::Document(&RecursiveBuildInvocation),
    ]
}

/// Detects recipes that detach a process.
pub struct BackgroundJob;

/// Metadata for [`BackgroundJob`].
static BACKGROUND_JOB: RuleMeta = RuleMeta {
    name: "background-job",
    category: Category::Determinism,
    stage: Stage::Document,
    default_severity: DefaultSeverity::On(Severity::Warning),
    summary: "recipe detaches a process with a trailing `&`",
    rationale: concat!(
        "A detached process outlives the recipe that started it. Netsuke marks ",
        "the target complete as soon as the shell returns, so a later target ",
        "can consume a half-written output, and the build can finish while work ",
        "is still running."
    ),
    remediation: "Run the command in the foreground, or move the detached work outside the build into a separate command.",
};

impl DocumentRule for BackgroundJob {
    fn meta(&self) -> &'static RuleMeta {
        &BACKGROUND_JOB
    }

    fn check(&self, doc: &Document, sink: &mut FindingSink<'_>) {
        visit_parts(doc, sink, report_detached_jobs);
    }
}

/// Report every detached command in one recipe fragment.
fn report_detached_jobs(part: &RecipePart<'_>, sink: &mut FindingSink<'_>) {
    let ampersands = detached_offsets(part)
        .into_iter()
        .map(|offset| shellscan::Match::new(offset, 1));
    report_matches(part, ampersands, format_args!("detaches a process"), sink);
}

/// Report the offsets of every shell-active `&` that detaches a command.
///
/// A `&` is only backgrounding when it terminates a command, so the scan looks
/// for one that is not part of `&&`, not a redirection such as `2>&1`, and is
/// followed only by whitespace or the end of a line.
fn detached_offsets(part: &RecipePart<'_>) -> Vec<usize> {
    let bytes = part.source.as_bytes();
    let mask = shellscan::Mask::new(part.source);
    bytes
        .iter()
        .enumerate()
        .filter(|(index, byte)| **byte == b'&' && mask.is_active(*index))
        .filter(|(index, _)| detaches(bytes, *index))
        .map(|(index, _)| index)
        .collect()
}

/// Report whether the `&` at `index` terminates a command.
///
/// A `&` that is part of `&&`, or of a redirection such as `2>&1`, joins
/// commands rather than detaching one.
fn detaches(bytes: &[u8], index: usize) -> bool {
    let previous = index.checked_sub(1).and_then(|prior| bytes.get(prior));
    let next = bytes.get(index.saturating_add(1));
    !matches!(previous, Some(b'&' | b'>' | b'<')) && next.is_none_or(u8::is_ascii_whitespace)
}

/// Build tools whose re-entry defeats the single static graph.
static BUILD_TOOLS: [&str; 3] = ["netsuke", "make", "ninja"];

/// Detects recipes that invoke a build tool.
pub struct RecursiveBuildInvocation;

/// Metadata for [`RecursiveBuildInvocation`].
static RECURSIVE_BUILD_INVOCATION: RuleMeta = RuleMeta {
    name: "recursive-build-invocation",
    category: Category::Determinism,
    stage: Stage::Document,
    default_severity: DefaultSeverity::On(Severity::Warning),
    summary: "recipe invokes a build tool",
    rationale: concat!(
        "Netsuke decides the whole graph before Ninja starts. A recipe that ",
        "invokes `netsuke`, `make`, or `ninja` hides a second graph inside one ",
        "edge, so Netsuke cannot order the two, cannot schedule them against one ",
        "job budget, and cannot tell whether the inner build's inputs changed."
    ),
    remediation: "Declare the inner build's work as targets in this manifest so one graph owns all of it.",
};

impl DocumentRule for RecursiveBuildInvocation {
    fn meta(&self) -> &'static RuleMeta {
        &RECURSIVE_BUILD_INVOCATION
    }

    fn check(&self, doc: &Document, sink: &mut FindingSink<'_>) {
        visit_parts(doc, sink, |part, bound| {
            report_invocations(part, invocations(part), bound);
        });
    }
}

/// One leading command word that names a build tool.
struct Invocation {
    /// Where the word sits within the fragment.
    found: shellscan::Match,
    /// The build tool it names.
    tool: &'static str,
}

/// Find every build-tool invocation in one recipe fragment.
fn invocations<'a>(part: &RecipePart<'a>) -> impl Iterator<Item = Invocation> + use<'a> {
    shellscan::segments(part.source)
        .into_iter()
        .filter_map(|(offset, segment)| Some((offset, shellscan::leading_word(segment)?)))
        .filter_map(|(offset, (lead, word))| {
            Some(Invocation {
                found: shellscan::Match::new(offset.saturating_add(lead), word.len()),
                tool: invoked_tool(word)?,
            })
        })
}

/// Report build-tool invocations until the sink is exhausted.
fn report_invocations(
    part: &RecipePart<'_>,
    found_tools: impl IntoIterator<Item = Invocation>,
    sink: &mut FindingSink<'_>,
) {
    for Invocation { found, tool } in found_tools {
        if sink.exhausted() {
            return;
        }
        sink.at(
            part.sub_span(found.start, found.len),
            format!(
                "{} `{}` invokes `{tool}`",
                part.item.label(),
                part.kind.key()
            ),
        );
    }
}

/// Report the build tool a leading word invokes, ignoring any path prefix.
fn invoked_tool(word: &str) -> Option<&'static str> {
    let command = word.rsplit('/').next().unwrap_or(word);
    let stem = command.strip_suffix(".exe").unwrap_or(command);
    BUILD_TOOLS.into_iter().find(|tool| stem == *tool)
}

#[cfg(test)]
mod tests;
