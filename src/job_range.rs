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

/// Parse a job count for the bare Clap schema, which carries no localizer.
///
/// The localized runtime parser replaces this adapter, so its English wording
/// reaches only direct schema consumers such as `Cli::try_parse_from`.
///
/// For example, `parse_for_schema("8")` yields `Ok(8)`.
///
/// # Errors
///
/// Returns a message when `value` is not a number or lies outside the range.
pub(crate) fn parse_for_schema(value: &str) -> Result<usize, String> {
    value
        .parse()
        .ok()
        .filter(|jobs| accepts(*jobs))
        .ok_or_else(|| format!("jobs must be between {MIN_JOBS} and {MAX_JOBS}"))
}
