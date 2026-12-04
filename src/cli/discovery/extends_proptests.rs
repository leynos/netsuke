//! Generated-depth coverage for the upstream `extends` chain bound.
//!
//! `OrthoConfig` v0.12.0 rejects a chain naming more than `MAX_EXTENDS_DEPTH`
//! files, counting the file that starts it. The named 64- and 65-file cases and
//! the deterministic depth sweep in `unit_tests` are the readable
//! specification; this property samples the same range with generated cases.
//! The sweep proves every depth, and the sample keeps the property-test
//! selector exercised so a future change to the loader cannot move the
//! boundary without failing both.

use super::unit_tests::assert_chain_depth_verdict;
use proptest::prelude::*;

proptest! {
    /// Every generated chain depth lands on the side of the limit it belongs to.
    ///
    /// The range spans both sides of `MAX_EXTENDS_DEPTH`, so the threshold and
    /// its neighbours are sampled. Each case writes its chain into a fresh
    /// directory through the shared helper, so no case can observe another's
    /// files.
    #[test]
    fn generated_chain_depths_respect_the_extends_limit(
        depth in 1_usize..=(ortho_config::MAX_EXTENDS_DEPTH + 2),
    ) {
        assert_chain_depth_verdict(depth)
            .expect("a generated chain depth should agree with the extends limit");
    }
}
