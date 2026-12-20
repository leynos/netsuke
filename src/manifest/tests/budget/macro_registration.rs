//! Verify that unused declarations still pay for template initialization.

use super::{ManifestBudgetLimits, from_str_with_limits, small_limits};
use rstest::rstest;

#[rstest]
#[case::evaluation(1, 256)]
#[case::aggregate(64, 1)]
fn registering_an_unused_macro_requires_fuel(
    small_limits: ManifestBudgetLimits,
    #[case] evaluation_fuel: u64,
    #[case] manifest_fuel: u64,
) {
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "macros:\n",
        "  - signature: unused()\n",
        "    body: hello\n",
        "targets: []\n",
    );
    from_str_with_limits(yaml, small_limits).expect("normal registration must succeed");
    let limits = ManifestBudgetLimits {
        evaluation_fuel,
        manifest_fuel,
        ..small_limits
    };
    let error = from_str_with_limits(yaml, limits)
        .expect_err("registration must consume fuel without an invocation");
    let detail = format!("{error:#}");
    assert!(
        detail.contains("resource budget exhausted") && detail.contains("macro"),
        "unexpected error: {detail}"
    );
}
