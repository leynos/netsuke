//! Check that splitting and both stream consumers examine each new byte once.

use super::super::failure_attribution::forward_stderr_with_attribution;
use super::super::streaming::{
    ForwardFailure, ForwardRoute, ForwardStream, forward_child_output_with_ninja_status,
};
use super::{scan_work::examined_by, segments};
use proptest::prelude::*;
use rstest::rstest;
use std::io::{self, Read};

/// Deliver a byte stream in reads of a fixed maximum size.
struct SplitReads<'a> {
    remaining: &'a [u8],
    read_size: usize,
}

impl Read for SplitReads<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.read_size.min(buffer.len()).min(self.remaining.len());
        let (head, tail) = self.remaining.split_at(count);
        buffer.split_at_mut(count).0.copy_from_slice(head);
        self.remaining = tail;
        Ok(count)
    }
}

/// Ignore forwarding failures, which an in-memory sink cannot raise.
fn ignore(_: ForwardStream, _: &ForwardFailure) {}

#[rstest]
#[case(b"x", 1)]
#[case(b"\n", 8192)]
#[case(b"x\n", 8192)]
fn scans_disjoint_spans(#[case] pattern: &[u8], #[case] expected: usize) {
    let bytes = pattern.repeat(8192);
    let mut consumed = 0;
    let mut calls = 0;
    let examined = examined_by(|| {
        for span in segments(&bytes) {
            assert_eq!(
                span.as_ptr(),
                bytes.split_at(consumed).1.as_ptr(),
                "span must start at the next byte"
            );
            consumed += span.len();
            calls += 1;
        }
    });
    assert_eq!(consumed, bytes.len(), "the spans should cover the read");
    assert_eq!(calls, expected, "each line or fragment needs one span");
    assert_eq!(examined, bytes.len(), "searches must not overlap");
}

/// Delimiter-free, dense and split-line inputs: a consumer that searched its
/// retained prefix again would examine more bytes than it was given.
#[rstest]
fn consumers_examine_each_forwarded_byte_once(
    #[values(b"x".to_vec(), b"x\n".to_vec(), [vec![b'x'; 100], vec![b'\n']].concat())] pattern: Vec<
        u8,
    >,
    #[values(1, 7, 127, 8192)] read_size: usize,
) {
    let input = pattern.repeat(1024);
    let reads = || SplitReads {
        remaining: &input,
        read_size,
    };

    let status = examined_by(|| {
        forward_child_output_with_ninja_status(
            reads(),
            io::sink(),
            |_, _, _| {},
            ForwardRoute::new(ForwardStream::Stdout, &mut ignore),
        );
    });
    let attribution = examined_by(|| {
        forward_stderr_with_attribution(
            reads(),
            io::sink(),
            ForwardRoute::new(ForwardStream::Stderr, &mut ignore),
        );
    });

    assert_eq!(status, input.len(), "status parsing work must stay linear");
    assert_eq!(
        attribution,
        input.len(),
        "failure attribution work must stay linear"
    );
}

proptest! {
    /// The spans rebuild the read exactly, and a newline only ever ends a
    /// span. Only the last span may lack one.
    #[test]
    fn segments_partition_a_read_at_its_newlines(
        bytes in prop::collection::vec(prop_oneof![Just(b'\n'), any::<u8>()], 0..256),
    ) {
        let spans: Vec<&[u8]> = segments(&bytes).collect();
        prop_assert_eq!(spans.concat(), bytes.clone(), "the spans must rebuild the read");
        for (index, span) in spans.iter().enumerate() {
            let Some((last, rest)) = span.split_last() else {
                return Err(TestCaseError::fail("a span must not be empty"));
            };
            prop_assert!(!rest.contains(&b'\n'), "a newline must end its span");
            prop_assert!(
                *last == b'\n' || index + 1 == spans.len(),
                "only the last span may be an unterminated fragment"
            );
        }
    }
}
