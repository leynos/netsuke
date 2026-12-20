//! Exercise the YAML admission boundaries shared by builds and discovery.

use super::{
    ManifestBudgetLimits, Result, ensure, from_path_for_manifest_query_with_limits,
    from_str_with_limits, rstest, tempdir, test_fs,
};

#[rstest]
#[case(99, true)]
#[case(100, false)]
fn repeated_aliases_share_the_same_limit(
    #[case] count: usize,
    #[case] accepted: bool,
) -> Result<()> {
    let yaml = format!(
        "netsuke_version: 1.0.0\nvars:\n  first: &one [a, b]\n  copies: [{}]\ntargets: []\n",
        "*one, ".repeat(count)
    );
    let temp = tempdir()?;
    let path = temp.path().join("Netsukefile");
    test_fs::write(&path, &yaml)?;
    let limits = ManifestBudgetLimits::default();
    for result in [
        from_str_with_limits(&yaml, limits),
        from_path_for_manifest_query_with_limits(&path, limits, None),
    ] {
        if accepted {
            result?;
        } else {
            let error = result.expect_err("one anchor must not support 100 aliases");
            let message = format!("{error:#}");
            ensure!(
                message.to_lowercase().contains("alias"),
                "expected alias diagnostic in {message}"
            );
            ensure!(
                !message.contains("*one, *one"),
                "unexpected source excerpt in {message}"
            );
        }
    }
    Ok(())
}

#[rstest]
#[case(62, true)]
#[case(63, false)]
fn collection_depth_counts_the_root_and_variables(
    #[case] depth: usize,
    #[case] accepted: bool,
) -> Result<()> {
    let yaml = format!(
        "netsuke_version: 1.0.0\ntargets: []\nvars:\n  nested: {}0{}\n",
        "[".repeat(depth),
        "]".repeat(depth)
    );
    let result = from_str_with_limits(&yaml, ManifestBudgetLimits::default());
    if accepted {
        result?;
    } else {
        let error = result.expect_err("excess depth should fail YAML admission");
        let message = format!("{error:#}");
        ensure!(
            message.to_lowercase().contains("depth"),
            "expected depth diagnostic in {message}"
        );
    }
    Ok(())
}
