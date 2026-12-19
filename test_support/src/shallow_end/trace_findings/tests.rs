//! Cases for the trace-findings reader.
//!
//! These read a captured trace through [`TraceFindings`], proving the adapter
//! wires every shared reader family into one value a caller can inspect.

use super::{REQUIRE_STRACE_VARIABLE, TraceFindings, require_or_report};
use mockable::MockEnv;
use rstest::rstest;

/// A log in which a shell starts one program and does one local and one write.
const LOG: &str = concat!(
    "10 execve(\"/bin/sh\", [\"/bin/sh\", \"-c\", \"true\"], 0x0 /* 1 vars */) = 0\n",
    "10 vfork( <unfinished ...>\n",
    "11 execve(\"/bin/echo\", [\"/bin/echo\", \"hi\"], 0x0 /* 1 vars */ <unfinished ...>\n",
    "10 <... vfork resumed>)            = 11\n",
    "11 <... execve resumed>)           = 0\n",
    "11 connect(3, {sa_family=AF_UNIX, sun_path=\"/run/bus\"}, 110) = 0\n",
    "11 openat(AT_FDCWD, \"/work/out\", O_WRONLY|O_CREAT, 0666) = 3\n",
);

#[rstest]
fn findings_hold_every_reader_family() {
    let findings = TraceFindings::read(LOG);

    assert_eq!(
        findings.programs.len(),
        2,
        "the findings should hold both started programs, got {:?}",
        findings.programs
    );
    assert!(
        findings.network.is_empty(),
        "a Unix socket is local and should not be a network attempt"
    );
    assert_eq!(
        findings.paths.len(),
        1,
        "the findings should hold the one path attempt"
    );
    assert!(
        !findings.attempt_findings.is_empty(),
        "the shared reader should report the write intent"
    );
}

#[rstest]
fn programs_under_names_the_children_of_a_process() {
    let findings = TraceFindings::read(LOG);

    let children = findings.programs_under(10);
    assert_eq!(
        children
            .iter()
            .map(|program| program.program.as_str())
            .collect::<Vec<_>>(),
        ["/bin/echo"],
        "the shell's only program child is echo, got {children:?}"
    );
}

#[test]
fn an_absent_tracer_is_a_skippable_error_when_not_required() {
    let mut env = MockEnv::new();
    env.expect_os_string()
        .withf(|key| key == REQUIRE_STRACE_VARIABLE)
        .once()
        .return_once(|_| None);

    let error = require_or_report(&env, Err(anyhow::anyhow!("strace cannot attach")))
        .expect_err("an absent tracer should be reported as an error");
    assert!(
        error.to_string().contains("cannot attach"),
        "the error should preserve the probe failure, got {error}"
    );
}

#[test]
#[should_panic(expected = "strace is required for this test run")]
fn an_absent_tracer_panics_when_required() {
    let mut env = MockEnv::new();
    env.expect_os_string()
        .withf(|key| key == REQUIRE_STRACE_VARIABLE)
        .once()
        .return_once(|_| Some(std::ffi::OsString::from("1")));

    let _outcome = require_or_report(&env, Err(anyhow::anyhow!("strace cannot attach")));
}
