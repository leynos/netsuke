//! Cases for reconstructing whole syscall calls from split trace lines.
//!
//! Each case is a real `strace -f -y` shape: a whole call with a padded
//! result, a split call whose halves are interleaved with another process's
//! line, and a resumed `clone` that carries extra argument text before its
//! result.

use super::resolve;
use proptest::prelude::*;
use std::collections::HashMap;
use std::fmt::Write as _;

#[test]
fn a_whole_call_is_resolved_with_its_result() {
    let calls = resolve(r#"7 openat(AT_FDCWD</tmp>, "a", O_RDONLY) = 3</tmp/a>"#);

    assert_eq!(
        calls.len(),
        1,
        "a whole line should resolve to one call, got {calls:?}"
    );
    let call = calls.first().expect("one call should resolve");
    assert_eq!(call.pid, 7, "the call should carry its process id");
    assert_eq!(call.name, "openat", "the call should carry its name");
    assert_eq!(
        call.result.as_deref(),
        Some("3</tmp/a>"),
        "the call should carry its decoded result"
    );
}

#[test]
fn a_split_call_is_paired_across_interleaved_lines() {
    let log = concat!(
        "10 vfork( <unfinished ...>\n",
        "11 execve(\"/bin/true\", [\"/bin/true\"], 0x0 <unfinished ...>\n",
        "10 <... vfork resumed>)            = 11\n",
        "11 <... execve resumed>)           = 0\n",
    );
    let calls = resolve(log);

    assert_eq!(
        calls.len(),
        2,
        "both split calls should resolve, got {calls:?}"
    );
    let first = calls.first().expect("the parent's call should resolve");
    assert_eq!(
        first.name, "vfork",
        "the parent's spawn call should resolve first"
    );
    let second = calls.get(1).expect("the child's call should resolve");
    assert_eq!(
        second.result.as_deref(),
        Some("0"),
        "the child's execve should carry the resumed result"
    );
}

#[test]
fn a_resumed_clone_keeps_the_result_after_extra_arguments() {
    let log = concat!(
        "4 clone( <unfinished ...>\n",
        "4 <... clone resumed>, child_tidptr=0x7ff199844a10) = 2911402\n",
    );
    let calls = resolve(log);

    assert_eq!(
        calls
            .first()
            .expect("one call should resolve")
            .result
            .as_deref(),
        Some("2911402"),
        "the result should follow the resumed argument text"
    );
}

#[test]
fn an_unpaired_unfinished_call_is_dropped() {
    assert!(
        resolve("4 vfork( <unfinished ...>").is_empty(),
        "a call with no result line should not resolve"
    );
}

#[test]
fn a_resumed_spawn_keeps_its_issue_order_before_child_calls() {
    let log = concat!(
        "1 vfork( <unfinished ...>\n",
        "2 chdir(\"/outside\") = 0\n",
        "1 <... vfork resumed>) = 2\n",
    );
    let calls = resolve(log);
    let names: Vec<&str> = calls.iter().map(|call| call.name.as_str()).collect();

    assert_eq!(
        names,
        ["vfork", "chdir"],
        "the parent's spawn should stay before the child's chdir despite resuming later"
    );
}

/// One event in a generated split-call log.
#[derive(Debug, Clone, Copy)]
enum SplitEvent {
    /// Start a split call for a process.
    Start(u32),
    /// Resume a split call for a process.
    Finish(u32),
}

/// Generate one split-call event for process ids one to three.
fn split_event() -> impl Strategy<Value = SplitEvent> {
    prop_oneof![
        (1_u32..=3).prop_map(SplitEvent::Start),
        (1_u32..=3).prop_map(SplitEvent::Finish),
    ]
}

proptest! {
    /// Check split call halves pair by pid across arbitrary interleavings.
    #[test]
    fn split_calls_pair_by_pid_across_interleavings(
        events in prop::collection::vec(split_event(), 1..=12),
    ) {
        let mut log = String::new();
        let mut open: HashMap<u32, usize> = HashMap::new();
        let mut completed: Vec<(usize, u32, String)> = Vec::new();
        for (line_number, event) in events.iter().enumerate() {
            match *event {
                SplitEvent::Start(pid) => {
                    writeln!(log, "{pid} openat(AT_FDCWD, \"x\" <unfinished ...>")
                        .expect("writing to a String cannot fail");
                    let _previous = open.insert(pid, line_number);
                }
                SplitEvent::Finish(pid) => {
                    let result = line_number.to_string();
                    writeln!(log, "{pid} <... openat resumed>) = {result}")
                        .expect("writing to a String cannot fail");
                    if let Some(start_line) = open.remove(&pid) {
                        completed.push((start_line, pid, result));
                    }
                }
            }
        }
        completed.sort_by_key(|(start_line, _, _)| *start_line);
        let calls = resolve(&log);
        prop_assert_eq!(
            calls.len(),
            completed.len(),
            "each paired split call should resolve once"
        );
        for (call, (_, pid, result)) in calls.iter().zip(completed) {
            prop_assert_eq!(call.pid, pid, "a split call should keep its process id");
            prop_assert_eq!(call.name.as_str(), "openat", "a split call should keep its name");
            prop_assert_eq!(
                call.result.as_deref(),
                Some(result.as_str()),
                "a split call should keep its resumed result"
            );
        }
    }
}
