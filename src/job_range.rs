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
