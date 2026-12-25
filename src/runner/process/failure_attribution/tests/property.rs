//! Property-based agreement between both attribution policies and simple models.

use super::super::{FailureAttributionWriter, NinjaFailureOutputTail, parse_marker};
use super::support::{ACTION_IDENTITY, ScriptedWrite, ScriptedWriter, TAIL_CAPACITY, marker};
use proptest::prelude::*;
use std::io::Write;

/// Strategy for a chunk drawn from arbitrary bytes or marker grammar.
fn chunk_strategy() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        prop::collection::vec(any::<u8>(), 0..32),
        Just(marker(3).into_bytes()),
        Just(b"netsuke command-list failure: action ".to_vec()),
        Just(ACTION_IDENTITY.as_bytes().to_vec()),
        Just(b", entry ".to_vec()),
        Just(b"\n".to_vec()),
        Just(b"\r\n".to_vec()),
        (100_usize..140).prop_map(|length| vec![b'x'; length]),
        (0_u16..1_000).prop_map(|value| value.to_string().into_bytes()),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

    #[test]
    fn ring_retention_and_attribution_match_an_unbounded_suffix(
        chunks in prop::collection::vec((chunk_strategy(), 0_usize..40), 0..40),
    ) {
        let mut writer = NinjaFailureOutputTail::new(ScriptedWriter::new());
        let mut accepted = Vec::new();

        for (chunk, accepted_limit) in chunks {
            let limit = accepted_limit.min(chunk.len());
            writer.inner.respond(ScriptedWrite::AcceptPrefix(limit));
            let count = writer
                .write(&chunk)
                .expect("a prefix-accepting writer should succeed");

            prop_assert_eq!(count, limit, "the wrapper must forward the accepted count");
            accepted.extend_from_slice(
                chunk
                    .get(..limit)
                    .expect("the accepted limit stays within the chunk"),
            );
            prop_assert!(
                writer.tail_len() <= TAIL_CAPACITY,
                "retention must stay bounded after {} accepted bytes",
                accepted.len()
            );

            let expected_start = accepted.len().saturating_sub(TAIL_CAPACITY);
            prop_assert_eq!(
                writer.retained(),
                accepted
                    .get(expected_start..)
                    .expect("the suffix start stays within the accepted bytes")
                    .to_vec(),
                "the ring must retain the final suffix of the accepted bytes"
            );
        }

        let suffix_start = accepted.len().saturating_sub(TAIL_CAPACITY);
        let expected = accepted
            .get(suffix_start..)
            .expect("the suffix start stays within the accepted bytes")
            .split(|byte| *byte == b'\n')
            .filter_map(parse_marker)
            .next_back();
        prop_assert_eq!(writer.into_failure(), expected);
    }

    #[test]
    fn line_attribution_matches_a_whole_stream_reference(
        chunks in prop::collection::vec((chunk_strategy(), 0_usize..160), 0..40),
    ) {
        let mut writer = FailureAttributionWriter::new(ScriptedWriter::new());
        let mut accepted = Vec::new();

        for (chunk, accepted_limit) in chunks {
            let limit = accepted_limit.min(chunk.len());
            writer.inner.respond(ScriptedWrite::AcceptPrefix(limit));
            let count = writer
                .write(&chunk)
                .expect("a prefix-accepting writer should succeed");
            accepted.extend_from_slice(chunk.split_at(count).0);
        }

        // Only newline-terminated lines count, each cut to the retained bound.
        let expected = accepted
            .split_inclusive(|byte| *byte == b'\n')
            .filter_map(|line| line.strip_suffix(b"\n"))
            .map(|line| {
                line.split_at(line.len().min(FailureAttributionWriter::<Vec<u8>>::MAX_LINE_BYTES)).0
            })
            .filter_map(parse_marker)
            .next_back();
        prop_assert_eq!(writer.into_failure(), expected);
    }
}
