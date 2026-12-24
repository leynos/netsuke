//! The resource policy handed to the YAML parser for every manifest load.
//!
//! Every limit that shapes admission is named here rather than inherited, so a
//! `serde-saphyr` upgrade cannot change the policy without a change to this
//! file.

/// Build the parser options for a document of at most `source_bytes` bytes.
///
/// The caller charges the manifest string against its source allowance before
/// parsing; the reader byte cap cannot bound a string that is already loaded.
///
/// The alias-replay limits match the 1.2.0 defaults. The event and node budgets
/// are reached before the replay total, and recorded anchors hold expanded
/// events, so replay does not nest.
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
