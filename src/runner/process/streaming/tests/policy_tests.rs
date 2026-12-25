//! Compare chunked status parsing with a whole-stream reference policy.

use super::{ChunkedReader, TEST_MAX_LINE_BYTES, record_each};
use crate::runner::process::ninja::{NinjaTaskProgressTracker, parse_ninja_status_line};
use crate::runner::process::streaming::{
    ForwardRoute, ForwardStream, forward_child_output_with_ninja_status,
};
use proptest::prelude::*;

/// One progress update as the observer receives it.
type Update = (u32, u32, String);

/// Apply the status policy to a whole stream: drop over-long lines, then parse.
fn reference_updates(input: &[u8]) -> Vec<Update> {
    let mut tracker = NinjaTaskProgressTracker::default();
    input
        .split(|byte| *byte == b'\n')
        .filter(|line| line.len() <= TEST_MAX_LINE_BYTES)
        .filter_map(|line| std::str::from_utf8(line).ok())
        .filter_map(parse_ninja_status_line)
        .filter(|progress| tracker.accept(progress))
        .map(|progress| {
            (
                progress.current(),
                progress.total(),
                progress.description().to_owned(),
            )
        })
        .collect()
}

/// Render a status line of exactly `length` bytes, to probe the line bound.
fn status_line_of(length: usize) -> Vec<u8> {
    let mut line = b"[8/8] ".to_vec();
    line.resize(length, b'x');
    line
}

/// Generate stream fragments that reach every branch of the status policy.
fn fragment() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        (1_u32..9).prop_map(|current| format!("[{current}/8] cc {current}.c").into_bytes()),
        Just(b"\n".to_vec()),
        (TEST_MAX_LINE_BYTES - 1..TEST_MAX_LINE_BYTES + 2).prop_map(status_line_of),
        prop::collection::vec(any::<u8>(), 0..16),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, .. ProptestConfig::default() })]

    #[test]
    fn chunked_status_updates_match_a_whole_stream_reference(
        fragments in prop::collection::vec(fragment(), 0..48),
        chunk_sizes in prop::collection::vec(1_usize..700, 0..128),
    ) {
        let input = fragments.concat();
        let mut updates = Vec::new();

        forward_child_output_with_ninja_status(
            ChunkedReader::new(input.clone(), chunk_sizes),
            std::io::sink(),
            |current, total, description| updates.push((current, total, description.to_owned())),
            ForwardRoute::new(ForwardStream::Stdout, &mut record_each),
        );

        prop_assert_eq!(updates, reference_updates(&input));
    }
}
