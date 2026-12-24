//! The resource policy handed to the YAML parser for every manifest load.
//!
//! Every limit that shapes admission is named here rather than inherited, so a
//! `serde-saphyr` upgrade cannot change the policy without a change to this
//! file.

/// Build the parser options for a document of at most `source_bytes` bytes.
///
/// Four values have no document that reaches them under this policy, so the
/// test below pins them instead (`serde-saphyr` 1.2.0):
///
/// - `max_reader_input_bytes` applies to reader input only. The caller charges
///   the manifest string against its source allowance before parsing.
/// - `max_total_replayed_events` cannot be reached: replayed scalars and
///   collection starts are nodes, so the node budget stops replay below
///   500,000 events.
/// - `max_replay_stack_depth` cannot exceed one: recorded anchors hold expanded
///   events, so replay does not nest.
/// - `max_alias_expansions_per_anchor` is unlimited.
///
/// The alias-replay values match the 1.2.0 defaults.
pub(super) fn parser_options(source_bytes: usize) -> serde_saphyr::Options {
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_reader_input_bytes: Some(source_bytes),
            max_depth: 64,
            max_events: 1_000_000,
            max_nodes: 250_000,
            max_aliases: 50_000,
            max_anchors: 50_000,
            enforce_alias_anchor_ratio: true,
            alias_anchor_min_aliases: 100,
            alias_anchor_ratio_multiplier: 10,
            max_recorded_anchor_events: 1_000_000,
            max_recorded_anchor_bytes: 64 * 1024 * 1024,
            max_total_scalar_bytes: 64 * 1024 * 1024,
        },
        alias_limits: serde_saphyr::alias_limits! {
            max_total_replayed_events: 1_000_000,
            max_replay_stack_depth: 64,
            max_alias_expansions_per_anchor: usize::MAX,
        },
    }
}

#[cfg(test)]
mod tests {
    //! Pin the limits that no manifest can reach.
    use super::parser_options;
    use anyhow::{Result, anyhow, ensure};

    /// A changed value here needs a deliberate change to the policy.
    #[test]
    fn unreachable_limits_keep_their_configured_values() -> Result<()> {
        let options = parser_options(123);
        let budget = options.budget.ok_or_else(|| anyhow!("no parser budget"))?;
        let alias = options.alias_limits;
        ensure!(
            budget.max_reader_input_bytes == Some(123),
            "reader cap should follow the source allowance: {budget:?}"
        );
        ensure!(
            (
                alias.max_total_replayed_events,
                alias.max_replay_stack_depth,
                alias.max_alias_expansions_per_anchor
            ) == (1_000_000, 64, usize::MAX),
            "unexpected alias-replay limits: {alias:?}"
        );
        Ok(())
    }
}
