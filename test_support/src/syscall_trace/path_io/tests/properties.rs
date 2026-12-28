//! Generated sequences for directory tracking and split-spawn inheritance.
//!
//! The table cases pin single transitions; these properties cover arbitrary
//! interleavings of successful, failed, and verifying steps so a tracker that
//! updates on failure or lets a resumed parent overwrite a child is caught.

use super::super::attempts_from;
use proptest::prelude::*;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// One step in a generated single-process directory trace.
#[derive(Debug, Clone, Copy)]
enum DirectoryStep {
    /// Attempt a `chdir` to a fixed directory.
    Chdir {
        /// Absolute directory target.
        directory: &'static str,
        /// Whether the call returns success.
        succeeds: bool,
    },
    /// Attempt an `fchdir` to a fixed descriptor path.
    Fchdir {
        /// Absolute descriptor directory.
        directory: &'static str,
        /// Whether the call returns success.
        succeeds: bool,
    },
    /// Open a relative file to observe the tracked directory.
    Verify,
}

/// Generate one directory-tracking step.
fn directory_step() -> impl Strategy<Value = DirectoryStep> {
    prop_oneof![
        (
            prop::sample::select(&["/alpha", "/beta", "/gamma"]),
            any::<bool>()
        )
            .prop_map(|(directory, succeeds)| DirectoryStep::Chdir {
                directory,
                succeeds,
            }),
        (prop::sample::select(&["/left", "/right"]), any::<bool>()).prop_map(
            |(directory, succeeds)| DirectoryStep::Fchdir {
                directory,
                succeeds,
            }
        ),
        Just(DirectoryStep::Verify),
    ]
}

/// Build the trace and expected resolved paths for `steps`.
fn directory_trace(steps: &[DirectoryStep]) -> (String, Vec<PathBuf>) {
    let mut log = String::new();
    let mut current = PathBuf::from("/root");
    let mut expected = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        match *step {
            DirectoryStep::Chdir {
                directory,
                succeeds,
            } => {
                let result = if succeeds { "0" } else { "-1 ENOENT" };
                writeln!(log, "1 chdir(\"{directory}\") = {result}")
                    .expect("writing to a String cannot fail");
                if succeeds {
                    current = PathBuf::from(directory);
                }
            }
            DirectoryStep::Fchdir {
                directory,
                succeeds,
            } => {
                let result = if succeeds { "0" } else { "-1 EBADF" };
                writeln!(log, "1 fchdir(4<{directory}>) = {result}")
                    .expect("writing to a String cannot fail");
                if succeeds {
                    current = PathBuf::from(directory);
                }
            }
            DirectoryStep::Verify => {
                let name = format!("probe-{index}");
                writeln!(log, "1 open(\"{name}\", O_WRONLY|O_CREAT, 0666) = 3")
                    .expect("writing to a String cannot fail");
                expected.push(current.join(&name));
            }
        }
    }
    let final_name = format!("probe-{}", steps.len());
    writeln!(log, "1 open(\"{final_name}\", O_WRONLY|O_CREAT, 0666) = 3")
        .expect("writing to a String cannot fail");
    expected.push(current.join(final_name));
    (log, expected)
}

/// One generated parent/child spawn scenario.
struct SpawnCase<'name> {
    /// Spawn syscall name.
    spawn_name: &'name str,
    /// Parent's after-spawn working directory.
    parent_directory: &'name str,
    /// Child's replacement working directory.
    child_directory: &'name str,
    /// Whether the parent's `chdir` succeeds.
    parent_succeeds: bool,
    /// Whether the child's `chdir` succeeds.
    child_succeeds: bool,
}

impl SpawnCase<'_> {
    /// Build the trace and the expected parent and child resolutions.
    fn build(&self) -> (String, PathBuf, PathBuf) {
        let mut log = String::new();
        let parent_result = if self.parent_succeeds {
            "0"
        } else {
            "-1 ENOENT"
        };
        writeln!(
            log,
            "1 chdir(\"{}\") = {parent_result}",
            self.parent_directory
        )
        .expect("writing to a String cannot fail");
        let parent_dir = if self.parent_succeeds {
            PathBuf::from(self.parent_directory)
        } else {
            PathBuf::from("/root")
        };
        writeln!(log, "1 {}( <unfinished ...>", self.spawn_name)
            .expect("writing to a String cannot fail");
        let child_result = if self.child_succeeds {
            "0"
        } else {
            "-1 ENOENT"
        };
        writeln!(
            log,
            "2 chdir(\"{}\") = {child_result}",
            self.child_directory
        )
        .expect("writing to a String cannot fail");
        writeln!(log, "1 <... {} resumed>) = 2", self.spawn_name)
            .expect("writing to a String cannot fail");
        log.push_str("1 open(\"parent-probe\", O_WRONLY|O_CREAT, 0666) = 3\n");
        log.push_str("2 open(\"child-probe\", O_WRONLY|O_CREAT, 0666) = 4\n");
        let child_dir = if self.child_succeeds {
            PathBuf::from(self.child_directory)
        } else {
            parent_dir.clone()
        };
        (
            log,
            parent_dir.join("parent-probe"),
            child_dir.join("child-probe"),
        )
    }
}

proptest! {
    /// Check only successful directory changes update the tracked directory.
    #[test]
    fn directory_changes_follow_only_successful_calls(
        steps in prop::collection::vec(directory_step(), 1..=12),
    ) {
        let (log, expected) = directory_trace(&steps);
        let found = attempts_from(&log, Some(Path::new("/root")));
        let actual: Vec<PathBuf> = found
            .iter()
            .filter(|attempt| attempt.syscall == "open")
            .filter_map(|attempt| attempt.resolved.clone())
            .collect();
        prop_assert_eq!(
            actual,
            expected,
            "relative opens should resolve against the latest successful directory"
        );
    }

    /// Check a resumed spawn preserves the child's own directory.
    #[test]
    fn a_resumed_spawn_preserves_the_childs_directory(
        spawn_name in prop::sample::select(&["vfork", "fork", "clone", "clone3"]),
        parent_directory in prop::sample::select(&["/parent-a", "/parent-b"]),
        child_directory in prop::sample::select(&["/child-a", "/child-b"]),
        parent_succeeds in any::<bool>(),
        child_succeeds in any::<bool>(),
    ) {
        let (log, expected_parent, expected_child) = SpawnCase {
            spawn_name,
            parent_directory,
            child_directory,
            parent_succeeds,
            child_succeeds,
        }
        .build();
        let found = attempts_from(&log, Some(Path::new("/root")));
        let parent = found
            .iter()
            .find(|attempt| attempt.pid == 1 && attempt.syscall == "open");
        let child = found
            .iter()
            .find(|attempt| attempt.pid == 2 && attempt.syscall == "open");
        prop_assert!(parent.is_some(), "parent open should be reported");
        prop_assert!(child.is_some(), "child open should be reported");
        prop_assert_eq!(
            parent.and_then(|attempt| attempt.resolved.as_deref()),
            Some(expected_parent.as_path()),
            "the parent's open should resolve against the parent directory"
        );
        prop_assert_eq!(
            child.and_then(|attempt| attempt.resolved.as_deref()),
            Some(expected_child.as_path()),
            "the child's open should resolve against the child's own directory"
        );
    }
}
