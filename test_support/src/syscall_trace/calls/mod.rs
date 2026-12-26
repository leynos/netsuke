//! Reconstruct whole syscall calls from a `strace -f` log.
//!
//! Under `strace -f`, a call from one process can be interrupted while another
//! process runs, so the logger writes its arguments on an `<unfinished ...>`
//! line and its result later on a `<... name resumed>` line. A reader that
//! treated each line independently would lose the result or the arguments of
//! every split call. This module pairs the halves by process id and exposes one
//! whole call at a time in trace order, shared by the `execve`, path and
//! network readers so none of them reimplements the pairing rules.
//!
//! Scope and reuse policy: crate-private trace reading. It never interprets a
//! syscall's meaning; callers decide which names and arguments matter.

use super::strings::result_separator;
use std::collections::HashMap;

/// A syscall call as the trace records it, split or whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Call {
    /// The process id that issued the call.
    pub(crate) pid: u32,
    /// The syscall name.
    pub(crate) name: String,
    /// The argument text between the parentheses, without the closing paren.
    pub(crate) arguments: String,
    /// The result text after `=`, when the call completed.
    pub(crate) result: Option<String>,
    /// Zero-based line where the call started, used to restore issue order.
    line: usize,
}

/// Reconstruct every completed call in the log, in issue order.
///
/// A whole call on one line carries both its arguments and its result. A split
/// call contributes its arguments from the unfinished line and its result from
/// the resumed line; a split call with no resumed line is dropped, because its
/// result is unknown and reporting it as either success or failure would be
/// guessing. Completed calls are ordered by the line where they started, so a
/// split spawn appears before the child calls it enabled even when its resumed
/// line was logged later.
#[must_use]
pub(crate) fn resolve(log: &str) -> Vec<Call> {
    let mut open: HashMap<u32, Call> = HashMap::new();
    let mut resolved = Vec::new();
    for (line_number, line) in log.lines().enumerate() {
        if let Some(call) = parse_line(line, line_number) {
            resolved.push(call);
            continue;
        }
        if let Some((pid, name, arguments)) = parse_unfinished(line) {
            open.insert(
                pid,
                Call {
                    pid,
                    name,
                    arguments,
                    result: None,
                    line: line_number,
                },
            );
            continue;
        }
        if let Some((pid, result)) = parse_resumed(line)
            && let Some(mut call) = open.remove(&pid)
        {
            call.result = Some(result);
            resolved.push(call);
        }
    }
    resolved.sort_by_key(|call| call.line);
    resolved
}

/// Parse a call recorded whole on one line, with its result.
///
/// A `-y` descriptor annotation can put `=<path>` before the closing paren, as
/// in `openat(AT_FDCWD</tmp>, "a", O_RDONLY) = 3</tmp/a>`. The result separator
/// is found by its `)` shape rather than by a fixed space count, because
/// `strace` pads the spacing to align the column.
fn parse_line(line: &str, line_number: usize) -> Option<Call> {
    let (pid, rest) = split_pid(line)?;
    let (name, tail) = rest.split_once('(')?;
    let (arguments, result) = split_result(tail)?;
    Some(Call {
        pid,
        name: name.trim().to_owned(),
        arguments,
        result: Some(result),
        line: line_number,
    })
}

/// Split a call's argument text from its result at the closing paren.
fn split_result(tail: &str) -> Option<(String, String)> {
    let index = result_separator(tail)?;
    let before = tail.get(..index)?.trim_end();
    let arguments = before.strip_suffix(')')?;
    let result = tail.get(index + 1..)?.trim().to_owned();
    Some((arguments.to_owned(), result))
}

/// Parse the first half of a split call, which carries the arguments.
fn parse_unfinished(line: &str) -> Option<(u32, String, String)> {
    let (pid, rest) = split_pid(line)?;
    let (name, tail) = rest.split_once('(')?;
    let arguments = tail.trim_end().strip_suffix("<unfinished ...>")?;
    Some((
        pid,
        name.trim().to_owned(),
        arguments.trim_end().trim_end_matches(',').to_owned(),
    ))
}

/// Parse the second half of a split call, which carries the result.
///
/// The remainder is not always empty: a split `clone` resumes as
/// `<... clone resumed>, child_tidptr=0x…) = 2911402`, so everything after the
/// name and before the final `) = result` is still argument text. The result is
/// what follows the last `) = ` on the line.
fn parse_resumed(line: &str) -> Option<(u32, String)> {
    let (pid, rest) = split_pid(line)?;
    let resumed = rest.trim_start().strip_prefix("<... ")?.trim_start();
    let (_, tail) = resumed.split_once(' ')?;
    let (_, result) = split_result(tail)?;
    Some((pid, result))
}

/// Split a trace line into its leading process id and the remainder.
fn split_pid(line: &str) -> Option<(u32, &str)> {
    let (pid, rest) = line.trim_start().split_once(' ')?;
    Some((pid.parse().ok()?, rest.trim_start()))
}

#[cfg(test)]
mod tests;
