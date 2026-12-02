//! Compile-time tests for Cargo cfg wiring.
//!
//! These tests keep the `cfg(kani)` and `cfg(netsuke_runtime)` contracts
//! visible outside the Kani runner: ordinary Cargo builds must know that both
//! names are intentional, while misspelled cfg names should still be rejected
//! when the same check-cfg policy is applied. The runtime/Kani case pins the
//! split gate that keeps presentation-only nested messages out of the domain
//! proofs.

use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use test_support::bounded_process::{COMPILE_DEADLINE, RUN_DEADLINE, output_within};

/// Verify repository policy files used by the `cfg(kani)` compile contract.
///
/// The fixture is compiled with the workspace `rustc` and then executed, so
/// its assertions run against the checked-in policy files. Trybuild previously
/// drove this case, but it discards ambient `RUSTFLAGS` and workspace
/// `build.rustflags`, so while Polonius was flag-gated it rebuilt the `netsuke`
/// dependency without the analysis and rejected the crate's `POLONIUS(...)`
/// sites (see docs/polonius.md). The pinned nightly now enables Polonius by
/// default, but the fixture needs no dependencies at all, so the direct
/// compile remains the simpler harness.
#[test]
fn compiled_fixture_validates_kani_cfg_policy_sources() -> io::Result<()> {
    let output_dir = tempfile::tempdir()?;
    let binary = output_dir.path().join("cfg-kani-policy-pass");
    let compile = compile_ui_fixture("tests/ui/cfg_kani_policy_pass.rs", &binary)?;
    if !compile.status.success() {
        return Err(io::Error::other(format!(
            "policy fixture should compile:\n{}",
            stderr(&compile),
        )));
    }

    let run = output_within(&mut Command::new(&binary), RUN_DEADLINE)?;
    if !run.status.success() {
        return Err(io::Error::other(format!(
            "policy fixture assertions should pass:\n{}",
            stderr(&run),
        )));
    }
    Ok(())
}

/// `cfg(kani)` compiles when the expected check-cfg declaration is active.
#[test]
fn cfg_kani_is_accepted_by_compile_time_policy() -> io::Result<()> {
    let output = rustc_with_kani_check_cfg("tests/ui/cfg_kani_compile_pass.rs")?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "cfg(kani) should be accepted:\n{}",
            stderr(&output),
        )));
    }
    Ok(())
}

/// Verify marker declarations fail to compile without their underscore prefix.
#[test]
fn marker_prefix_invariant_is_rejected_at_compile_time() -> io::Result<()> {
    let output = rustc_with_kani_check_cfg("tests/ui/cfg_kani_marker_prefix_compile_fail.rs")?;
    let stderr = stderr(&output);

    if output.status.success() {
        return Err(io::Error::other(
            "marker tokens without underscore prefixes should fail to compile",
        ));
    }
    if !stderr.contains("marker fallback in find_substitution only runs at underscore positions") {
        return Err(io::Error::other(format!(
            "marker-prefix diagnostic should explain the invariant:\n{stderr}",
        )));
    }
    Ok(())
}

/// Unknown cfg names fail under the same check-cfg declaration.
#[test]
fn unknown_cfg_is_rejected_by_compile_time_policy() -> io::Result<()> {
    let output = rustc_with_kani_check_cfg("tests/ui/unknown_cfg_compile_fail.rs")?;
    let stderr = stderr(&output);

    if output.status.success() {
        return Err(io::Error::other("unknown cfg should be rejected by rustc"));
    }
    if !stderr.contains("unexpected `cfg` condition name") {
        return Err(io::Error::other(format!(
            "stderr should explain the unexpected cfg:\n{stderr}",
        )));
    }
    if !stderr.contains("netsuke_unknown_cfg_for_ui_test") {
        return Err(io::Error::other(format!(
            "stderr should name the rejected cfg:\n{stderr}",
        )));
    }
    Ok(())
}

/// One cfg-policy case: a compiler probe and the outcome it must produce.
struct CfgCase {
    /// Compiler inputs for this case.
    probe: CfgProbe<'static>,
    /// Outcome the compiler must produce for the fixture.
    expected: CfgOutcome,
}

/// The compiler inputs for one cfg-policy probe.
struct CfgProbe<'a> {
    /// Fixture path relative to the crate root.
    source: &'a str,
    /// cfg names enabled for the compilation.
    cfgs: &'a [&'a str],
    /// cfg names the check-cfg policy declares expected.
    check_cfg_names: &'a [&'a str],
}

/// Outcome a cfg-policy case must observe.
enum CfgOutcome {
    /// The fixture compiles under the declared policy.
    Accepted,
    /// The compiler rejects the named cfg.
    Rejected(&'static str),
}

/// Verify every `netsuke_runtime` cfg contract under the check-cfg policy.
#[rstest::rstest]
#[case::netsuke_runtime_accepted(CfgCase {
    probe: CfgProbe {
        source: "tests/ui/netsuke_runtime_compile_pass.rs",
        cfgs: &["netsuke_runtime"],
        check_cfg_names: &["netsuke_runtime"],
    },
    expected: CfgOutcome::Accepted,
})]
#[case::netsuke_runtime_typo_rejected(CfgCase {
    probe: CfgProbe {
        source: "tests/ui/netsuke_runtime_typo_compile_fail.rs",
        cfgs: &["netsuke_runtime"],
        check_cfg_names: &["netsuke_runtime"],
    },
    expected: CfgOutcome::Rejected("netsuke_runtim"),
})]
#[case::runtime_kani_gate_accepted(CfgCase {
    probe: CfgProbe {
        source: "tests/ui/netsuke_runtime_kani_gate_compile_pass.rs",
        cfgs: &["kani", "netsuke_runtime"],
        check_cfg_names: &["kani", "netsuke_runtime"],
    },
    expected: CfgOutcome::Accepted,
})]
fn netsuke_runtime_cfg_policy_cases(#[case] case: CfgCase) -> io::Result<()> {
    let output = rustc_with_cfg_policy(&case.probe)?;
    assert_cfg_outcome(&output, case.expected)
}

/// Assert the compiler produced the outcome the case expects.
///
/// # Errors
///
/// Return an error when the fixture compiles although rejection was expected,
/// or when compilation fails or omits the diagnostic an accepted case needs.
fn assert_cfg_outcome(output: &Output, expected: CfgOutcome) -> io::Result<()> {
    match (output.status.success(), expected) {
        (true, CfgOutcome::Accepted) => Ok(()),
        (false, CfgOutcome::Rejected(name)) => assert_rejected_cfg(output, name),
        (true, CfgOutcome::Rejected(_)) => Err(io::Error::other(
            "the fixture should be rejected by rustc but compiled",
        )),
        (false, CfgOutcome::Accepted) => Err(io::Error::other(format!(
            "the fixture should compile:\n{}",
            stderr(output),
        ))),
    }
}

/// Assert rustc rejected the named cfg and explained why.
///
/// # Errors
///
/// Return an error when stderr omits the unexpected-cfg explanation or does
/// not name the rejected cfg.
fn assert_rejected_cfg(output: &Output, name: &str) -> io::Result<()> {
    let stderr = stderr(output);
    if !stderr.contains("unexpected `cfg` condition name") {
        return Err(io::Error::other(format!(
            "stderr should explain the unexpected cfg:\n{stderr}",
        )));
    }
    if !stderr.contains(&format!("`{name}`")) {
        return Err(io::Error::other(format!(
            "stderr should name the rejected cfg:\n{stderr}",
        )));
    }
    Ok(())
}

/// Compile a fixture with only `cfg(kani)` declared as expected.
///
/// # Errors
///
/// Return an error if the temporary output directory cannot be created or the
/// compiler cannot be started within the deadline.
fn rustc_with_kani_check_cfg(source: &str) -> io::Result<Output> {
    rustc_with_cfg_policy(&CfgProbe {
        source,
        cfgs: &["kani"],
        check_cfg_names: &["kani"],
    })
}

/// Compile a fixture with the cfgs and check-cfg declarations of one probe.
///
/// # Errors
///
/// Return an error if the temporary output directory cannot be created or the
/// compiler cannot be started within the deadline.
fn rustc_with_cfg_policy(probe: &CfgProbe<'_>) -> io::Result<Output> {
    let output_dir = tempfile::tempdir()?;
    compile_ui_fixture_with(probe, &output_dir.path().join("ui-test-bin"))
}

/// Compile a fixture with `cfg(kani)` alone, as the policy fixture expects.
///
/// # Errors
///
/// Return an error if the compiler cannot be started within the deadline.
fn compile_ui_fixture(source: &str, output_path: &Path) -> io::Result<Output> {
    compile_ui_fixture_with(
        &CfgProbe {
            source,
            cfgs: &["kani"],
            check_cfg_names: &["kani"],
        },
        output_path,
    )
}

/// Compile one UI fixture with the cfg flags and declarations of one probe.
///
/// # Errors
///
/// Return an error if the compiler cannot be started within the deadline.
fn compile_ui_fixture_with(probe: &CfgProbe<'_>, output_path: &Path) -> io::Result<Output> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source_path = manifest_dir.join(probe.source);

    // nested-cargo-allow: timed the spawn is bounded by `output_within`'s deadline
    let mut compile = Command::new(rustc());
    compile.arg("--edition=2024").arg("--crate-type=bin");
    for cfg in probe.cfgs {
        compile.arg(format!("--cfg={cfg}"));
    }
    for name in probe.check_cfg_names {
        compile.arg(format!("--check-cfg=cfg({name})"));
    }
    compile
        .arg("-Dunexpected-cfgs")
        .arg(source_path)
        .arg("-o")
        .arg(output_path);
    output_within(&mut compile, COMPILE_DEADLINE)
}

/// Locate the compiler Cargo selected, falling back to the PATH entry.
#[expect(
    clippy::disallowed_methods,
    reason = "locating build artefacts Cargo reports through the environment; there is no seam to inject and no process state to isolate"
)]
fn rustc() -> PathBuf {
    std::env::var_os("RUSTC").map_or_else(|| Path::new("rustc").to_path_buf(), PathBuf::from)
}

/// Read a compiler invocation's standard error as lossy text.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
