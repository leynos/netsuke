//! Property tests for the bounded-read boundary and the strict decoder.
//!
//! The named cases pin chosen inputs. The interesting behaviour is the
//! boundary itself, which the length and budget have to vary together to
//! reach: a read that consumes exactly the budget must succeed, one byte more
//! must fail, and no byte may be dropped or duplicated in between. Generating
//! both sides lets the partition fall at arbitrary offsets, including inside a
//! multi-byte sequence and either side of the 8192-byte chunk. The decoder
//! properties add the replacement's own contract: it accepts exactly the byte
//! streams whole-input validation accepts, however the stream is partitioned.

use proptest::prelude::*;

use super::super::strict_utf8::MIN_SCRATCH_BYTES;
use super::super::{BoundedRead, linecount, read_bounded_chunk};
use super::{budget as read_limits, fixture, run_decoder, run_validator};
use crate::stdlib::path::ReadingRoot;
use crate::stdlib::path::fs_utils::{ReadScope, open_file_checked};

/// Generate a fragment drawn from valid scalars, truncated scalars, and bytes.
///
/// Mixing the three classes keeps the generated streams reachable by real
/// input: a strategy of uniform random bytes almost never forms a long valid
/// prefix, so it would barely exercise the decoder's pending state.
fn fragment() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        Just(Vec::new()),
        Just(b"alpha".to_vec()),
        Just(b"\n".to_vec()),
        Just("\u{e9}".as_bytes().to_vec()),
        Just("\u{20ac}".as_bytes().to_vec()),
        Just("\u{1f600}".as_bytes().to_vec()),
        Just(vec![0xc3]),
        Just(vec![0xe2, 0x82]),
        Just(vec![0xf0, 0x9f, 0x98]),
        Just(vec![0xc0, 0xaf]),
        Just(vec![0xed, 0xa0, 0x80]),
        prop::collection::vec(any::<u8>(), 0..6),
    ]
}

/// Partition `whole` at `bounds`, keeping empty chunks from repeated cuts.
fn chunks_at<'a>(whole: &'a [u8], bounds: &[usize]) -> Vec<&'a [u8]> {
    bounds
        .windows(2)
        .map(|pair| {
            let start = *pair.first().expect("a window has a first element");
            let end = *pair
                .get(1)
                .expect("a two-element window has a second element");
            whole
                .get(start..end)
                .expect("sorted cuts stay within the whole input")
        })
        .collect()
}

proptest! {
    /// A bounded read fails exactly past the budget and loses no byte.
    #[test]
    fn bounded_read_is_length_exact(
        payload in prop::collection::vec(any::<u8>(), 0..20_000),
        budget in 0_usize..20_000,
    ) {
        let budget_u64 = u64::try_from(budget).expect("a usize budget fits u64");
        let (_dir, file) = fixture(&payload).expect("stage the payload");
        let root = ReadingRoot::for_fixture(&file).expect("open the fixture root");
        let mut handle = open_file_checked(
            &file,
            ReadScope::new(&read_limits(budget_u64), &root),
        )
        .expect("open the fixture");
        let mut state = BoundedRead::new(budget_u64);
        let mut buffer = [0_u8; 8192];
        let mut collected = Vec::new();
        let mut failure = None;
        loop {
            match read_bounded_chunk(&mut state, &mut handle, &mut buffer, &file) {
                Ok(Some(chunk)) => collected.extend_from_slice(chunk),
                Ok(None) => break,
                Err(err) => {
                    failure = Some(err);
                    break;
                }
            }
        }
        if payload.len() > budget {
            prop_assert!(
                failure.is_some(),
                "a {}-byte read must fail a {budget}-byte budget",
                payload.len()
            );
        } else {
            prop_assert!(
                failure.is_none(),
                "a {}-byte read must fit a {budget}-byte budget: {failure:?}",
                payload.len()
            );
            prop_assert_eq!(collected, payload);
        }
    }

    /// The count matches a reference split of any text within budget.
    #[test]
    fn linecount_matches_a_reference_split(
        chars in prop::collection::vec(
            prop::sample::select(vec!['a', '\n', '\u{e9}', '\u{20ac}', '\u{1f600}']),
            0..4_000,
        ),
        budget in 0_usize..20_000,
    ) {
        let text: String = chars.into_iter().collect();
        let (_dir, file) = fixture(text.as_bytes()).expect("stage the payload");
        let root = ReadingRoot::for_fixture(&file).expect("open the fixture root");
        let counted = linecount(
            &file,
            ReadScope::new(
                &read_limits(u64::try_from(budget).expect("a usize budget fits u64")),
                &root,
            ),
        );
        if text.len() > budget {
            prop_assert!(
                counted.is_err(),
                "a {}-byte file must fail a {budget}-byte budget, but counted {counted:?}",
                text.len()
            );
        } else {
            let total = counted.expect("a file within budget must be counted");
            prop_assert_eq!(total, text.lines().count());
        }
    }

    /// The strict decoder accepts exactly the byte streams whole-input
    /// validation accepts, however the stream is partitioned.
    #[test]
    fn strict_decoder_agrees_with_whole_input(
        chunks in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..8), 0..12),
        scratch_bytes in MIN_SCRATCH_BYTES..=16_usize,
    ) {
        let whole: Vec<u8> = chunks.iter().flatten().copied().collect();
        let views: Vec<&[u8]> = chunks.iter().map(Vec::as_slice).collect();
        let expected = std::str::from_utf8(&whole).is_ok();
        prop_assert_eq!(
            run_decoder(&views, scratch_bytes).is_ok(),
            expected,
            "strict decoder disagreed with whole-input validation for {:?}",
            whole
        );
        prop_assert_eq!(
            run_validator(&views).is_ok(),
            expected,
            "legacy validator disagreed with whole-input validation for {:?}",
            whole
        );
    }

    /// Fragments partitioned at generated cuts agree with whole-input
    /// validation, including repeated cuts that produce empty chunks.
    #[test]
    fn fragment_partitions_agree_with_whole_input(
        pieces in prop::collection::vec(fragment(), 0..10),
        cuts in prop::collection::vec(0_usize..=64, 0..10),
        scratch_bytes in MIN_SCRATCH_BYTES..=16_usize,
    ) {
        let whole: Vec<u8> = pieces.into_iter().flatten().collect();
        let expected = std::str::from_utf8(&whole).is_ok();
        let mut bounds: Vec<usize> = cuts
            .into_iter()
            .filter(|cut| *cut <= whole.len())
            .collect();
        bounds.push(0);
        bounds.push(whole.len());
        bounds.sort_unstable();
        let chunks = chunks_at(&whole, &bounds);
        prop_assert_eq!(
            run_decoder(&chunks, scratch_bytes).is_ok(),
            expected,
            "decoder disagreed for {:?} partitioned at {:?}",
            whole,
            bounds
        );
        prop_assert_eq!(
            run_validator(&chunks).is_ok(),
            expected,
            "legacy validator disagreed for {:?} partitioned at {:?}",
            whole,
            bounds
        );
    }
}
