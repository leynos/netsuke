//! Generated-depth coverage for the upstream `extends` chain bound.
//!
//! `OrthoConfig` v0.12.0 rejects a chain naming more than `MAX_EXTENDS_DEPTH`
//! files, counting the file that starts it. The named 64- and 65-file cases and
//! the deterministic depth sweep in `unit_tests` are the specification; this
//! property samples the same range through the shared helper and therefore adds
//! no coverage beyond the sweep. It stays so the `make proptest` selector keeps
//! exercising the loader, with a small fixed case count because the sweep
//! already covers every value, and a boundary move still fails both.

use super::unit_tests::assert_chain_depth_verdict;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// Every generated chain depth lands on the side of the limit it belongs to.
    ///
    /// The range spans both sides of `MAX_EXTENDS_DEPTH`. The strategy permits
    /// the threshold and its neighbours but does not guarantee them, so the
    /// deterministic sweep in `unit_tests` is what covers every value. Each
    /// case writes its chain into a fresh directory through the shared helper,
    /// so no case can observe another's files.
    #[test]
    fn generated_chain_depths_respect_the_extends_limit(
        depth in 1_usize..=(ortho_config::MAX_EXTENDS_DEPTH + 2),
    ) {
        assert_chain_depth_verdict(depth)
            .expect("a generated chain depth should agree with the extends limit");
    }
}
