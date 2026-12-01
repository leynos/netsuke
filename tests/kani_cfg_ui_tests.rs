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

/// Verify that `cfg(netsuke_runtime)` is accepted by the check-cfg policy.
#[test]
fn netsuke_runtime_is_accepted_by_compile_time_policy() -> io::Result<()> {
    let output = rustc_with_cfg_policy(
        "tests/ui/netsuke_runtime_compile_pass.rs",
        &["netsuke_runtime"],
        &["netsuke_runtime"],
    )?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "cfg(netsuke_runtime) should be accepted:\n{}",
            stderr(&output),
        )));
    }
    Ok(())
}

/// Verify that a misspelled `netsuke_runtime` cfg is still rejected.
#[test]
fn misspelled_netsuke_runtime_is_rejected_by_compile_time_policy() -> io::Result<()> {
    let output = rustc_with_cfg_policy(
        "tests/ui/netsuke_runtime_typo_compile_fail.rs",
        &["netsuke_runtime"],
        &["netsuke_runtime"],
    )?;
    let stderr = stderr(&output);

    if output.status.success() {
        return Err(io::Error::other(
            "a misspelled netsuke_runtime cfg should be rejected by rustc",
        ));
    }
    if !stderr.contains("unexpected `cfg` condition name") {
        return Err(io::Error::other(format!(
            "stderr should explain the unexpected cfg:\n{stderr}",
        )));
    }
    if !stderr.contains("`netsuke_runtim`") {
        return Err(io::Error::other(format!(
            "stderr should name the rejected cfg:\n{stderr}",
        )));
    }
    Ok(())
}

/// Verify that the runtime/Kani split compiles under the check-cfg policy.
#[test]
fn netsuke_runtime_kani_gate_compiles_under_compile_time_policy() -> io::Result<()> {
    let output = rustc_with_cfg_policy(
        "tests/ui/netsuke_runtime_kani_gate_compile_pass.rs",
        &["kani", "netsuke_runtime"],
        &["kani", "netsuke_runtime"],
    )?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "the netsuke_runtime/kani gate should compile:\n{}",
            stderr(&output),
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
    rustc_with_cfg_policy(source, &["kani"], &["kani"])
}

/// Compile a fixture with the supplied cfgs and check-cfg declarations.
///
/// # Errors
///
/// Return an error if the temporary output directory cannot be created or the
/// compiler cannot be started within the deadline.
fn rustc_with_cfg_policy(
    source: &str,
    cfgs: &[&str],
    check_cfg_names: &[&str],
) -> io::Result<Output> {
    let output_dir = tempfile::tempdir()?;
    compile_ui_fixture_with(
        source,
        &output_dir.path().join("ui-test-bin"),
        cfgs,
        check_cfg_names,
    )
}

/// Compile a fixture with `cfg(kani)` alone, as the policy fixture expects.
///
/// # Errors
///
/// Return an error if the compiler cannot be started within the deadline.
fn compile_ui_fixture(source: &str, output_path: &Path) -> io::Result<Output> {
    compile_ui_fixture_with(source, output_path, &["kani"], &["kani"])
}

/// Compile one UI fixture with the supplied cfg flags and declarations.
///
/// # Errors
///
/// Return an error if the compiler cannot be started within the deadline.
fn compile_ui_fixture_with(
    source: &str,
    output_path: &Path,
    cfgs: &[&str],
    check_cfg_names: &[&str],
) -> io::Result<Output> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source_path = manifest_dir.join(source);

    // nested-cargo-allow: timed the spawn is bounded by `output_within`'s deadline
    let mut compile = Command::new(rustc());
    compile.arg("--edition=2024").arg("--crate-type=bin");
    for cfg in cfgs {
        compile.arg(format!("--cfg={cfg}"));
    }
    for name in check_cfg_names {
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
