//! Tests for the analysis cache's fingerprint collision guard.
//!
//! A fingerprint is only a hint: `cached` must compare the stored texts before
//! returning an analysis, so two distinct recipe texts that happen to share a
//! fingerprint keep separate answers. These tests force such a collision; the
//! property tests cannot produce one from real hashes.

use super::cache::AnalysisCache;

/// Distinct texts under one fingerprint keep separate analyses.
#[test]
fn a_fingerprint_collision_never_shares_an_analysis() {
    let mut cache = AnalysisCache::new();
    let first = cache.insert(vec!["one"], vec!["out-one"], 7);
    let second = cache.insert(vec!["two"], vec!["out-two"], 7);
    assert_eq!(
        cache.cached(&["one"], 7),
        Some(first),
        "the first text set should resolve to its own analysis"
    );
    assert_eq!(
        cache.cached(&["two"], 7),
        Some(second),
        "the second text set should resolve to its own analysis"
    );
    assert_eq!(
        cache.cached(&["three"], 7),
        None,
        "an unseen text set must not borrow another analysis"
    );
    assert_eq!(
        cache.referenced(first),
        Some(["out-one"].as_slice()),
        "the first analysis should keep its own outputs"
    );
    assert_eq!(
        cache.referenced(second),
        Some(["out-two"].as_slice()),
        "the second analysis should keep its own outputs"
    );
}
