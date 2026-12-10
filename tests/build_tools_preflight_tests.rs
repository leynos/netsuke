//! Behavioural tests for the active-toolchain half of the build-tools gate.
//!
//! `check-build-tools` used to stop at "the pinned nightly is installed". A
//! stale directory override, an inherited `RUSTUP_TOOLCHAIN`, or a restored
//! `RUSTUP_HOME` can leave a different compiler active beside the pin, and the
//! gate would report success one line before Cargo rejected the nightly-only
//! flags. These cases prove the gate asks rustup what it will actually select
//! and stops every build target before it runs a compiler or a linter.
//!
//! The four invalid-file cases also prove the one strict reader fails before
//! rustup is invoked at all, naming the file it refused.

#![cfg(all(unix, target_os = "linux"))]

use anyhow::{Result, ensure};
use rstest::{fixture, rstest};
use test_support::build_tools::{
    MakeInvocation, RecordingCargo, Sandbox, combined, pinned_mold_version, pinned_toolchain,
};

/// Put the pinned mold where the sandbox `PATH` finds it, so the linker half of
/// the gate passes and only the toolchain half can fail.
fn install_pinned_mold(sandbox: &Sandbox) -> Result<()> {
    sandbox.write_mold(&sandbox.prefix().join("bin"), &pinned_mold_version()?)?;
    Ok(())
}

#[test]
fn rejects_an_installed_pin_that_is_not_active() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let pin = pinned_toolchain()?;
    install_pinned_mold(&sandbox)?;
    // The pin is installed -- `rustup toolchain list` reports it -- but an
    // override selects stable. Printing the whole line is what carries both
    // values and the override source into the diagnostic.
    sandbox.write_rustup_active(
        &pin,
        "stable-x86_64-unknown-linux-gnu (directory override for '/srv/checkout')",
    )?;

    let output = sandbox.make("check-build-tools")?;
    let text = combined(&output);

    ensure!(
        !output.status.success(),
        "an inactive pin must fail the gate, got `{text}`"
    );
    ensure!(
        text.contains(&pin) && text.contains("stable-x86_64-unknown-linux-gnu"),
        "the diagnostic must report both the pin and the active channel, got `{text}`"
    );
    ensure!(
        text.contains("directory override"),
        "the diagnostic must name the override source, got `{text}`"
    );
    Ok(())
}

/// Which way the active toolchain is made to differ from the installed pin.
#[derive(Clone, Copy)]
enum OverrideSource {
    /// An installed pin with a different active selection.
    InactivePin,
    /// The pin installed and selected, but an inherited environment override.
    Inherited,
}

impl OverrideSource {
    /// Arrange the fake rustup and return the Make invocation for `target`.
    fn invocation(self, sandbox: &Sandbox, pin: &str, target: &str) -> Result<MakeInvocation> {
        match self {
            Self::InactivePin => {
                sandbox.write_rustup_active(
                    pin,
                    "stable-x86_64-unknown-linux-gnu (directory override for '/srv/checkout')",
                )?;
                Ok(MakeInvocation::new(target))
            }
            Self::Inherited => {
                sandbox.write_rustup(pin)?;
                Ok(MakeInvocation::new(target)
                    .environment("RUSTUP_TOOLCHAIN", "nightly-1970-01-01"))
            }
        }
    }
}

/// Supply each boundary case with a sandbox holding the pinned mold.
#[fixture]
fn preflight_sandbox() -> Result<Sandbox> {
    let sandbox = Sandbox::new()?;
    install_pinned_mold(&sandbox)?;
    Ok(sandbox)
}

#[rstest]
#[case::inactive_pin(OverrideSource::InactivePin)]
#[case::inherited_override(OverrideSource::Inherited)]
fn a_mismatched_toolchain_stops_the_test_build_before_cargo(
    #[case] source: OverrideSource,
    #[from(preflight_sandbox)] sandbox_res: Result<Sandbox>,
) -> Result<()> {
    let sandbox = sandbox_res?;
    let pin = pinned_toolchain()?;
    // Cargo is installed and recording rather than absent: an empty `PATH`
    // would also explain why Cargo never ran, and would hide a recipe that
    // invoked it and swallowed the failure.
    let cargo = RecordingCargo::install(&sandbox)?;
    let invocation = source
        .invocation(&sandbox, &pin, "test-nextest")?
        .variable("CARGO", cargo.executable());
    let output = sandbox.run_make(&invocation)?;
    let text = combined(&output);

    ensure!(
        !output.status.success(),
        "the test build must fail, got `{text}`"
    );
    ensure!(
        text.contains("does not match the pin"),
        "the failure must be the active-toolchain mismatch, got `{text}`"
    );
    ensure!(
        cargo.invocations()?.is_empty(),
        "the test build must not reach Cargo"
    );
    Ok(())
}

#[rstest]
#[case::inactive_pin(OverrideSource::InactivePin)]
#[case::inherited_override(OverrideSource::Inherited)]
fn a_mismatched_toolchain_stops_the_lint_before_whitaker(
    #[case] source: OverrideSource,
    #[from(preflight_sandbox)] sandbox_res: Result<Sandbox>,
) -> Result<()> {
    let sandbox = sandbox_res?;
    let pin = pinned_toolchain()?;
    let whitaker_marker = sandbox.home().join("whitaker-ran");
    sandbox.write_fake(
        &sandbox.bin(),
        "whitaker",
        &format!(": > '{whitaker_marker}'"),
    )?;
    let invocation = source.invocation(&sandbox, &pin, "lint-whitaker")?;
    let output = sandbox.run_make(&invocation)?;
    let text = combined(&output);

    ensure!(!output.status.success(), "the lint must fail, got `{text}`");
    ensure!(
        text.contains("does not match the pin"),
        "the failure must be the active-toolchain mismatch, got `{text}`"
    );
    ensure!(
        !whitaker_marker.as_std_path().exists(),
        "the lint gate must not reach Whitaker"
    );
    Ok(())
}

#[rstest]
fn accepts_the_host_qualified_pin(
    #[from(preflight_sandbox)] sandbox_res: Result<Sandbox>,
) -> Result<()> {
    let sandbox = sandbox_res?;
    let pin = pinned_toolchain()?;
    // The fake's default active line is the pin with the Linux host triple.
    sandbox.write_rustup(&pin)?;
    let output = sandbox.make("check-build-tools")?;
    let text = combined(&output);
    ensure!(
        output.status.success(),
        "a host-qualified pin must pass the gate: {text}"
    );
    ensure!(
        text.contains(&format!("toolchain {pin} active")),
        "the gate must report the selected pin: {text}"
    );
    Ok(())
}

#[rstest]
#[case::local_suffix("local")]
#[case::host_shaped_suffix("fake-host-triple")]
fn rejects_an_arbitrary_suffix_on_the_active_toolchain(
    #[case] suffix: &str,
    #[from(preflight_sandbox)] sandbox_res: Result<Sandbox>,
) -> Result<()> {
    let sandbox = sandbox_res?;
    let pin = pinned_toolchain()?;
    sandbox.write_rustup_active(&pin, &format!("{pin}-{suffix}"))?;
    let output = sandbox.make("check-build-tools")?;
    let text = combined(&output);
    ensure!(
        !output.status.success(),
        "a {suffix:?} suffix must not pass as the pin: {text}"
    );
    ensure!(
        text.contains("does not match the pin"),
        "the failure must be the active-toolchain mismatch: {text}"
    );
    Ok(())
}

#[test]
fn an_inherited_rustup_toolchain_is_reported_as_the_override() -> Result<()> {
    let sandbox = Sandbox::new()?;
    install_pinned_mold(&sandbox)?;
    sandbox.write_rustup(&pinned_toolchain()?)?;

    let inherited = "nightly-1970-01-01";
    let invocation =
        MakeInvocation::new("check-build-tools").environment("RUSTUP_TOOLCHAIN", inherited);
    let output = sandbox.run_make(&invocation)?;
    let text = combined(&output);

    ensure!(
        !output.status.success(),
        "an inherited RUSTUP_TOOLCHAIN must fail the gate, got `{text}`"
    );
    ensure!(
        text.contains(inherited) && text.contains("RUSTUP_TOOLCHAIN"),
        "the diagnostic must name the inherited channel and its source, got `{text}`"
    );
    Ok(())
}

#[test]
fn an_inherited_override_stops_the_test_build_before_cargo() -> Result<()> {
    let sandbox = Sandbox::new()?;
    install_pinned_mold(&sandbox)?;
    sandbox.write_rustup(&pinned_toolchain()?)?;
    let cargo = RecordingCargo::install(&sandbox)?;

    let invocation = MakeInvocation::new("test-nextest")
        .variable("CARGO", cargo.executable())
        .environment("RUSTUP_TOOLCHAIN", "nightly-1970-01-01");
    let output = sandbox.run_make(&invocation)?;
    let text = combined(&output);

    ensure!(
        !output.status.success(),
        "an inherited override must fail the test build, got `{text}`"
    );
    ensure!(
        text.contains("does not match the pin"),
        "the failure must be the active-toolchain mismatch, got `{text}`"
    );
    ensure!(
        cargo.invocations()?.is_empty(),
        "the test build must not reach Cargo"
    );
    Ok(())
}

#[test]
fn an_inherited_override_stops_the_lint_before_whitaker() -> Result<()> {
    let sandbox = Sandbox::new()?;
    install_pinned_mold(&sandbox)?;
    sandbox.write_rustup(&pinned_toolchain()?)?;
    let whitaker_marker = sandbox.home().join("whitaker-ran");
    sandbox.write_fake(
        &sandbox.bin(),
        "whitaker",
        &format!(": > '{whitaker_marker}'"),
    )?;

    let invocation =
        MakeInvocation::new("lint-whitaker").environment("RUSTUP_TOOLCHAIN", "nightly-1970-01-01");
    let output = sandbox.run_make(&invocation)?;
    let text = combined(&output);

    ensure!(
        !output.status.success(),
        "an inherited override must fail the lint, got `{text}`"
    );
    ensure!(
        text.contains("does not match the pin"),
        "the failure must be the active-toolchain mismatch, got `{text}`"
    );
    ensure!(
        !whitaker_marker.as_std_path().exists(),
        "the lint gate must not reach Whitaker"
    );
    Ok(())
}

#[rstest]
#[case::missing("missing.toml", None, "cannot read toolchain file")]
#[case::channel_less(
    "channel-less.toml",
    Some("[toolchain]\ncomponents = []\n"),
    "missing channel"
)]
#[case::stable(
    "stable.toml",
    Some("[toolchain]\nchannel = \"stable\"\n"),
    "invalid channel"
)]
#[case::malformed(
    "malformed.toml",
    Some("[toolchain\nchannel = \"nightly-2030-01-02\"\n"),
    "malformed section header"
)]
fn an_invalid_toolchain_file_fails_before_rustup(
    #[case] name: &str,
    #[case] contents: Option<&str>,
    #[case] expected: &str,
) -> Result<()> {
    let sandbox = Sandbox::new()?;
    install_pinned_mold(&sandbox)?;
    // Installed so the failure cannot be rustup's absence, and logged so the
    // case can prove the reader refused before rustup ran.
    sandbox.write_rustup("nightly-2030-01-02")?;
    let path = sandbox.home().join(name);
    if let Some(document) = contents {
        sandbox.write_file(&path, document)?;
    }

    let invocation = MakeInvocation::new("check-build-tools")
        .environment("RUST_TOOLCHAIN_FILE", path.to_string());
    let output = sandbox.run_make(&invocation)?;
    let text = combined(&output);

    ensure!(
        !output.status.success(),
        "`{name}` must fail the gate, got `{text}`"
    );
    ensure!(
        text.contains(expected),
        "`{name}` must report `{expected}`, got `{text}`"
    );
    ensure!(
        text.contains(name),
        "`{name}` must name the offending file, got `{text}`"
    );
    ensure!(
        sandbox.rustup_invocations()?.is_empty(),
        "`{name}` must be refused before rustup runs, recorded `{:?}`",
        sandbox.rustup_invocations()?
    );
    Ok(())
}
