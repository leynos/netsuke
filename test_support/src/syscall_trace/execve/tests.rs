//! Cases for the `execve` reader and process-tree builder.
//!
//! The lines are copied from a real `strace -f -y` log so the split-call
//! shapes, the interleaving, and the `-y` descriptor annotations are the ones
//! the reader has to survive. A reader that kept only the unfinished half would
//! report a start that never completed; one that read only whole lines would
//! lose every child a vfork cloned.

use super::{attempts, process_tree, programs};
use rstest::rstest;

/// A whole call that started a program.
const WHOLE: &str = r#"1 execve("/bin/sh", ["/bin/sh", "-c", "true"], 0x7fff /* 1 vars */) = 0"#;

/// A call that failed to start anything.
const FAILED: &str = r#"2 execve("/usr/bin/absent", ["absent"], 0x7fff /* 1 vars */) = -1 ENOENT (No such file or directory)"#;

/// The half of a split `execve` that carries the arguments.
const UNFINISHED: &str =
    r#"3 execve("/bin/true", ["/bin/true"], 0x7ffc /* 111 vars */ <unfinished ...>"#;

/// The half of a split `execve` that carries the result.
const RESUMED: &str = "3 <... execve resumed>)           = 0";

#[test]
fn a_whole_call_is_reported_as_a_started_program() {
    let started = programs(WHOLE);

    assert_eq!(
        started,
        vec![super::StartedProgram {
            pid: 1,
            program: "/bin/sh".to_owned(),
            argv: vec!["/bin/sh".to_owned(), "-c".to_owned(), "true".to_owned()],
        }],
        "a whole execve line should report one started program with its argv"
    );
}

#[test]
fn a_failed_exec_is_reported_as_an_attempt_but_not_a_program() {
    let recorded = attempts(FAILED);
    assert_eq!(
        recorded
            .iter()
            .map(|attempt| (attempt.program.as_str(), attempt.succeeded))
            .collect::<Vec<_>>(),
        vec![("/usr/bin/absent", false)],
        "a failed execve should be recorded as an unsuccessful attempt"
    );
    assert!(
        programs(FAILED).is_empty(),
        "a failed execve should not report a started program"
    );
}

#[test]
fn a_split_call_is_paired_and_counted_once() {
    let log = format!("{UNFINISHED}\n{RESUMED}\n");

    assert_eq!(
        programs(&log),
        vec![super::StartedProgram {
            pid: 3,
            program: "/bin/true".to_owned(),
            argv: vec!["/bin/true".to_owned()],
        }],
        "a split execve should be reported once, from its paired halves"
    );
}

#[test]
fn an_unpaired_unfinished_call_is_not_a_start() {
    assert!(
        programs(UNFINISHED).is_empty(),
        "an unfinished execve with no resumed line has an unknown result and must not count"
    );
}

#[rstest]
#[case::vfork("4 vfork() = 5")]
#[case::clone(
    "4 clone(child_stack=NULL, flags=CLONE_CHILD_CLEARTID|SIGCHLD, child_tidptr=0x7f8) = 5"
)]
#[case::clone3("4 clone3({flags=CLONE_VM}, 88) = 5")]
#[case::fork("4 fork() = 5")]
fn a_spawn_call_names_the_child(#[case] line: &str) {
    let tree = process_tree(line);

    assert_eq!(
        tree.parent_of(5),
        Some(4),
        "a spawn call should record the returned child's parent, from {line:?}"
    );
    assert_eq!(
        tree.children_of(4),
        vec![5],
        "the parent should list the child it spawned"
    );
}

#[test]
fn a_split_spawn_call_still_names_the_child() {
    let log = concat!(
        "4 vfork( <unfinished ...>\n",
        "5 execve(\"/bin/true\", [\"/bin/true\"], 0x0 /* 1 vars */ <unfinished ...>\n",
        "4 <... vfork resumed>)            = 5\n",
        "5 <... execve resumed>)           = 0\n",
    );
    let tree = process_tree(log);

    assert_eq!(
        tree.parent_of(5),
        Some(4),
        "the split vfork's resumed line should still name the child"
    );
    assert_eq!(
        programs(log).len(),
        1,
        "the interleaved split execve should be reported exactly once"
    );
}

#[test]
fn a_descriptor_annotation_does_not_hide_the_result() {
    let line = r#"9 openat(AT_FDCWD</tmp>, "/etc/hosts", O_RDONLY) = 3</etc/hosts>"#;

    assert!(
        attempts(line).is_empty(),
        "a file call that is not execve should report no exec attempt"
    );
    assert!(
        process_tree(line).children_of(9).is_empty(),
        "a file call should create no child"
    );
}

#[test]
fn children_are_reported_in_process_id_order() {
    let log = concat!(
        "4 clone(child_stack=NULL) = 9\n",
        "4 clone(child_stack=NULL) = 7\n"
    );
    let tree = process_tree(log);

    assert_eq!(
        tree.children_of(4),
        vec![7, 9],
        "children should be sorted by process id rather than trace order"
    );
}
