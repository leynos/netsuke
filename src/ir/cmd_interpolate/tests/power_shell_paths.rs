//! PowerShell path-binding interpolation tests.

use super::*;

#[test]
fn power_shell_bindings_preserve_literal_backticks_in_paths() {
    assert_power_shell_path_interpolation(
        "source`file",
        "output`file",
        "Copy-Item 'source`file' 'output`file'",
        "PowerShell single-quoted paths should preserve literal backticks",
    );
}

/// Assert PowerShell interpolation for one input/output path pair.
fn assert_power_shell_path_interpolation(
    input_path: &str,
    output_path: &str,
    expected_command: &str,
    expect_message: &str,
) {
    let inputs = [Utf8PathBuf::from(input_path)];
    let outputs = [Utf8PathBuf::from(output_path)];
    let bindings = CommandBindings::new(&inputs, &outputs, RecipeShell::PowerShell);
    let interpolation = interpolate_command_with_bindings(
        &format!("Copy-Item {INS_TOKEN} {OUTS_TOKEN}"),
        &bindings,
        &mut fresh_budget(),
    );
    assert!(interpolation.is_ok(), "{expect_message}: {interpolation:?}");
    let Ok(command) = interpolation else {
        return;
    };
    assert_eq!(command, expected_command);
}
/// Verify that PowerShell-specific escaped double quotes bypass POSIX syntax checks.
#[test]
fn power_shell_bindings_allow_escaped_double_quotes() {
    let bindings = CommandBindings::new(&[], &[], RecipeShell::PowerShell);
    let command =
        interpolate_command_with_bindings(r#"Write-Output "a`"b""#, &bindings, &mut fresh_budget())
            .expect("PowerShell escaped double quotes should interpolate");
    assert_eq!(command, r#"Write-Output "a`"b""#);
}
