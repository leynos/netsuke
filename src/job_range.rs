//! Define the job counts shared by build metadata, configuration and Ninja.

/// Smallest explicit job count. Absence leaves scheduling to Ninja.
pub(crate) const MIN_JOBS: usize = 1;
/// Largest parallel build accepted by Netsuke.
pub(crate) const MAX_JOBS: usize = 64;

/// Accept explicit counts in the inclusive job range.
///
/// For example, one job is valid and zero is rejected.
pub(crate) const fn accepts(jobs: usize) -> bool {
    jobs >= MIN_JOBS && jobs <= MAX_JOBS
}

#[cfg(test)]
mod tests {
    //! Pin the range independently of the CLI and process adapters.

    use super::{MAX_JOBS, MIN_JOBS, accepts};
    use rstest::rstest;

    #[test]
    fn explicit_limits_match_the_documented_contract() {
        assert_eq!(
            (MIN_JOBS, MAX_JOBS),
            (1, 64),
            "explicit jobs must span 1 through 64"
        );
    }

    #[rstest]
    #[case::zero(0, false)]
    #[case::minimum(1, true)]
    #[case::maximum(64, true)]
    #[case::too_many(65, false)]
    fn admissibility_includes_both_endpoints(#[case] jobs: usize, #[case] expected: bool) {
        assert_eq!(
            accepts(jobs),
            expected,
            "unexpected admission for {jobs} jobs"
        );
    }
}
