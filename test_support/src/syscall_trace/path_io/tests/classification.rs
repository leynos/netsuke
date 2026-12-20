//! Cases for syscall classification and descriptor-relative resolution.
//!
//! These pin the metadata-mutation and `*at` inventories: a call missing from
//! the classification would disappear before path resolution and slip past a
//! write-closure assertion.

use super::first;
use crate::syscall_trace::path_io::{Intent, attempts_from};
use rstest::rstest;
use std::path::Path;

#[rstest]
#[case::statx_decoded(
    "1 statx(4</outside>, \"x\", 0, 0, 0x0) = 0",
    Some("/outside/x"),
    Intent::Read
)]
#[case::statx_undecoded("1 statx(4, \"x\", 0, 0, 0x0) = 0", None, Intent::Read)]
#[case::readlinkat(
    "1 readlinkat(4</etc>, \"hosts\", 0x0, 0) = 5",
    Some("/etc/hosts"),
    Intent::Read
)]
#[case::utimes(
    "1 utimes(\"/home/cache\", NULL) = 0",
    Some("/home/cache"),
    Intent::Write
)]
#[case::utime("1 utime(\"/tmp/a\", NULL) = 0", Some("/tmp/a"), Intent::Write)]
#[case::futimesat("1 futimesat(3</old>, \"a\", NULL) = 0", Some("/old/a"), Intent::Write)]
#[case::setxattr(
    "1 setxattr(\"/tmp/a\", \"user.x\", 0x0, 0, 0) = 0",
    Some("/tmp/a"),
    Intent::Write
)]
#[case::lsetxattr(
    "1 lsetxattr(\"/tmp/a\", \"user.x\", 0x0, 0, 0) = 0",
    Some("/tmp/a"),
    Intent::Write
)]
#[case::removexattr(
    "1 removexattr(\"/tmp/a\", \"user.x\") = 0",
    Some("/tmp/a"),
    Intent::Write
)]
#[case::lremovexattr(
    "1 lremovexattr(\"/tmp/a\", \"user.x\") = 0",
    Some("/tmp/a"),
    Intent::Write
)]
fn metadata_and_at_calls_are_classified(
    #[case] log: &str,
    #[case] expected: Option<&str>,
    #[case] intent: Intent,
) {
    let found = attempts_from(log, Some(Path::new("/work")));

    assert_eq!(
        first(&found).resolved.as_deref(),
        expected.map(Path::new),
        "the call {log:?} should resolve to {expected:?}"
    );
    assert_eq!(
        first(&found).intent,
        intent,
        "the call {log:?} should have intent {intent:?}"
    );
}
