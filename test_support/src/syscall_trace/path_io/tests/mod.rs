//! Cases for the structured path-attempt reader.
//!
//! Each case pins one rule: a relative path follows the process's tracked
//! directory, a `-y` decoded descriptor does not become the path, a write is
//! classified from its open flags, and an unresolvable relative path is
//! reported as unresolved rather than guessed.
//!
//! The cases use POSIX absolute paths because the trace format they read is
//! POSIX, so they run on Unix only.

#![cfg(unix)]

mod classification;
mod properties;

use super::{Intent, PathAttempt, attempts, attempts_from};
use std::path::Path;
use std::path::PathBuf;

/// Return the single attempt a case's trace is expected to yield.
fn first(found: &[PathAttempt]) -> &PathAttempt {
    found
        .first()
        .expect("the trace should yield one path attempt")
}

#[test]
fn a_relative_write_resolves_against_the_tracked_directory() {
    let log = concat!(
        "1 chdir(\"/work\") = 0\n",
        "1 openat(AT_FDCWD, \"out.txt\", O_WRONLY|O_CREAT, 0666) = 3\n",
    );
    let found = attempts(log);

    assert_eq!(found.len(), 1, "the trace should yield one path attempt");
    assert_eq!(
        first(&found).resolved,
        Some(PathBuf::from("/work/out.txt")),
        "a relative write should resolve against the process's directory"
    );
    assert_eq!(
        first(&found).intent,
        Intent::Write,
        "an O_WRONLY open should be a write intent"
    );
}

#[test]
fn a_decoded_descriptor_is_not_mistaken_for_the_path() {
    let log = "1 openat(AT_FDCWD</work>, \"/etc/hosts\", O_RDONLY) = 3</etc/hosts>";
    let found = attempts(log);

    assert_eq!(
        first(&found).path,
        PathBuf::from("/etc/hosts"),
        "the path should be the file, not the decoded descriptor"
    );
    assert_eq!(
        first(&found).intent,
        Intent::Read,
        "an O_RDONLY open should be a read intent"
    );
}

#[test]
fn fchdir_takes_its_directory_from_the_decoded_descriptor() {
    let log = concat!(
        "1 fchdir(4</var/tmp>) = 0\n",
        "1 openat(AT_FDCWD, \"x\", O_CREAT) = 3\n",
    );
    let found = attempts(log);

    assert_eq!(
        first(&found).resolved,
        Some(PathBuf::from("/var/tmp/x")),
        "fchdir should set the directory from its decoded descriptor"
    );
}

#[test]
fn an_unresolvable_relative_path_is_reported_as_unresolved() {
    let found = attempts("1 openat(AT_FDCWD, \"rel\", O_CREAT) = 3");

    assert_eq!(
        first(&found).resolved,
        None,
        "a relative path with no recorded directory must stay unresolved"
    );
}

#[test]
fn a_seeded_initial_directory_resolves_a_relative_path() {
    let found = attempts_from(
        "1 open(\"out.txt\", O_WRONLY|O_CREAT, 0666) = 3",
        Some(Path::new("/work")),
    );

    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/work/out.txt")),
        "a relative call should resolve against the seeded root directory"
    );
}

#[test]
fn a_non_standard_dirfd_resolves_against_its_decoded_directory() {
    let found = attempts(
        "1 openat(4</var/tmp>, \"out.txt\", O_WRONLY|O_CREAT, 0666) = 3</var/tmp/out.txt>",
    );

    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/var/tmp/out.txt")),
        "a relative path should resolve against the decoded dirfd, not the cwd"
    );
}

#[test]
fn an_undecoded_non_standard_dirfd_fails_closed() {
    let found = attempts_from(
        "1 openat(4, \"out.txt\", O_WRONLY|O_CREAT, 0666) = 3",
        Some(Path::new("/work")),
    );

    assert_eq!(
        first(&found).resolved,
        None,
        "a relative path under an undecoded dirfd must remain unresolved"
    );
}

#[test]
fn a_parent_traversal_with_trace_evidence_resolves_to_the_kernel_path() {
    let found = attempts_from(
        "1 openat(AT_FDCWD</work/sub>, \"../../outside\", O_WRONLY|O_CREAT, 0666) = 3</outside>",
        Some(Path::new("/work")),
    );

    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/outside")),
        "the kernel-resolved result path should resolve `..` traversal"
    );
}

#[test]
fn a_parent_traversal_without_trace_evidence_fails_closed() {
    let found = attempts_from(
        "1 openat(AT_FDCWD</work/sub>, \"../../outside\", O_WRONLY|O_CREAT, 0666) = -1 ENOENT",
        Some(Path::new("/work")),
    );

    assert_eq!(
        first(&found).resolved,
        None,
        "`..` without resolved trace evidence must remain unresolved"
    );
}

#[test]
fn a_failed_chdir_preserves_the_previous_directory() {
    let found = attempts_from(
        concat!(
            "1 chdir(\"/work\") = 0\n",
            "1 chdir(\"/missing\") = -1 ENOENT\n",
            "1 open(\"x\", O_WRONLY|O_CREAT, 0666) = 3\n",
        ),
        Some(Path::new("/elsewhere")),
    );

    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/work/x")),
        "a failed chdir must not change the tracked working directory"
    );
}

#[test]
fn a_failed_fchdir_preserves_the_previous_directory() {
    let log = concat!(
        "1 openat(AT_FDCWD</work>, \"p\", O_RDONLY) = 3</work/p>\n",
        "1 fchdir(4</outside>) = -1 EBADF\n",
        "1 open(\"x\", O_WRONLY|O_CREAT, 0666) = 3\n",
    );
    let found = attempts(log);
    let write = found
        .iter()
        .find(|attempt| attempt.syscall == "open")
        .expect("the open should be reported");

    assert_eq!(
        write.resolved.as_deref(),
        Some(Path::new("/work/x")),
        "a failed fchdir must not change the tracked working directory"
    );
}

#[test]
fn a_resumed_spawn_does_not_overwrite_the_childs_directory() {
    let log = concat!(
        "1 openat(AT_FDCWD</work>, \"p\", O_RDONLY) = 3</work/p>\n",
        "1 vfork( <unfinished ...>\n",
        "2 chdir(\"/outside\") = 0\n",
        "1 <... vfork resumed>) = 2\n",
        "2 openat(AT_FDCWD, \"x\", O_WRONLY|O_CREAT, 0666) = 4\n",
    );
    let found = attempts(log);
    let child = found
        .iter()
        .find(|attempt| attempt.syscall == "openat" && attempt.pid == 2)
        .expect("the child's open should be reported");

    assert_eq!(
        child.resolved.as_deref(),
        Some(Path::new("/outside/x")),
        "a resumed spawn must not replace the directory the child set"
    );
}

#[test]
fn a_descriptor_annotation_with_escapes_is_decoded() {
    let log = r#"1 openat(4</tmp/a\nb>, "x", O_WRONLY|O_CREAT, 0666) = 3"#;
    let found = attempts(log);

    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/tmp/a\nb/x")),
        "escaped descriptor annotations should decode before path construction"
    );
}

#[test]
fn rename_reports_source_then_destination() {
    let found = attempts("1 rename(\"/home/cache\", \"/work/cache\") = 0");
    let paths: Vec<&Path> = found.iter().map(|attempt| attempt.path.as_path()).collect();

    assert_eq!(
        paths,
        [Path::new("/home/cache"), Path::new("/work/cache")],
        "a rename should report both source and destination in order"
    );
    assert!(
        found.iter().all(|attempt| attempt.intent == Intent::Write),
        "both rename endpoints should be write attempts"
    );
}

#[test]
fn renameat_resolves_each_endpoint_against_its_own_descriptor() {
    let found = attempts("1 renameat(3</old>, \"a\", 4</new>, \"b\") = 0");
    let resolved: Vec<Option<&Path>> = found
        .iter()
        .map(|attempt| attempt.resolved.as_deref())
        .collect();

    assert_eq!(
        resolved,
        [Some(Path::new("/old/a")), Some(Path::new("/new/b"))],
        "each renameat endpoint should use the descriptor before it"
    );
}

#[test]
fn a_symlink_reports_only_its_link_path() {
    let found = attempts("1 symlink(\"/tmp/target\", \"/tmp/link\") = 0");

    assert_eq!(
        found.len(),
        1,
        "a symlink should yield one path attempt, got {found:?}"
    );
    assert_eq!(
        first(&found).path,
        PathBuf::from("/tmp/link"),
        "a symlink should report its link path, not its target"
    );
    assert_eq!(
        first(&found).intent,
        Intent::Write,
        "the symlink link path should be a write intent"
    );
}

#[test]
fn an_absolute_path_ignores_the_directory() {
    let log = concat!(
        "1 chdir(\"/work\") = 0\n",
        "1 unlink(\"/etc/passwd\") = 0\n",
    );
    let found = attempts(log);

    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/etc/passwd")),
        "an absolute path should resolve to itself"
    );
}

#[rstest::rstest]
#[case::read("1 openat(AT_FDCWD, \"f\", O_RDONLY) = 3", Intent::Read)]
#[case::append("1 openat(AT_FDCWD, \"f\", O_WRONLY|O_APPEND) = 3", Intent::Write)]
#[case::create("1 openat(AT_FDCWD, \"f\", O_RDWR|O_CREAT, 0666) = 3", Intent::Write)]
fn open_intent_follows_the_flags(#[case] line: &str, #[case] expected: Intent) {
    let found = attempts(line);
    assert_eq!(
        first(&found).intent,
        expected,
        "the open {line:?} should classify as {expected:?}"
    );
}

#[test]
fn a_path_free_call_yields_nothing() {
    assert!(
        attempts("1 getpid() = 42").is_empty(),
        "a call with no path should yield no path attempt"
    );
}

#[test]
fn a_padded_result_is_still_parsed() {
    let found = attempts("1 openat(AT_FDCWD</work>, \"out.txt\", O_WRONLY) = 3</work/out.txt>");

    assert_eq!(
        found.len(),
        1,
        "a line with a padded result should still yield one attempt"
    );
    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/work/out.txt")),
        "a decoded AT_FDCWD descriptor should resolve a relative path"
    );
}

#[test]
fn a_spawned_child_inherits_its_parents_directory() {
    let log = concat!(
        "1 openat(AT_FDCWD</work>, \"parent\", O_RDONLY) = 3</work/parent>\n",
        "1 vfork( <unfinished ...>\n",
        "1 <... vfork resumed>)            = 2\n",
        "2 openat(AT_FDCWD, \"child\", O_WRONLY) = 4\n",
    );
    let found = attempts(log);

    let child = found
        .iter()
        .find(|attempt| attempt.pid == 2)
        .expect("the child's write should be reported");
    assert_eq!(
        child.resolved.as_deref(),
        Some(Path::new("/work/child")),
        "a cloned child should resolve against its inherited directory"
    );
}

#[test]
fn a_split_write_call_is_paired() {
    let log = concat!(
        "1 openat(AT_FDCWD</work>, \"split.txt\", O_WRONLY|O_CREAT, 0666 <unfinished ...>\n",
        "1 <... openat resumed>) = 5</work/split.txt>\n",
    );
    let found = attempts(log);

    assert_eq!(
        found.len(),
        1,
        "a split openat should still yield one path attempt"
    );
    assert_eq!(
        first(&found).resolved.as_deref(),
        Some(Path::new("/work/split.txt")),
        "the paired call should resolve its relative path"
    );
}
