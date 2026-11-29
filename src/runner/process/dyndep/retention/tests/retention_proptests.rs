//! Property tests for bounded sidecar retention.
//!
//! Retention is a lexically greedy selection under two independent budgets,
//! driven from a directory that promises no entry order. The named tests in
//! `budget.rs` pin single examples; these properties cover the space those
//! examples sample, so a change that keeps the examples and breaks the bound
//! still fails here.
//!
//! ADR-0012 promises that obsolete sidecars are considered in deterministic
//! path order, so the retained set must not depend on the order the filesystem
//! happens to list the directory. The retention pass therefore sorts entry
//! names before selection sees them, and the permutation property below checks
//! that promise through the whole pruning path; a shuffled creation order is
//! the closest a test can come to an unpredictable listing.
//!
//! Selection state itself stays bounded: it keeps at most `max_files + 1`
//! candidates so a large directory costs bounded memory, and reapplies the
//! greedy rule over the retained set so a caller that supplies another order
//! still gets the right arithmetic. The ascending property checks that state
//! against an independently written whole-set oracle.
//!
//! Both generators exclude names Windows resolves to a device before the
//! filesystem sees them, so a property never fails for a reason that belongs to
//! the host rather than to retention. [`is_windows_device_name`] carries the
//! rule and the directed cases pin it.
//!
//! The module name is load-bearing twice over. Its `proptests` suffix is what
//! `make proptest` selects on: that target filters by test-name segment, so a
//! property outside such a module never runs in the focused loop. Its
//! `retention_` stem keeps it clear of the `budget` prefix group that
//! `tests/workflow_contracts/rust_module_layout_test.py` polices, which rejects
//! a prefixed sibling such as `budget_proptests.rs` beside `budget.rs`.

use super::*;
use proptest::collection::{btree_map, vec};
use proptest::prelude::*;
use rstest::rstest;
use std::ops::RangeInclusive;

/// Select lexically, accepting each candidate that still fits both budgets.
///
/// This is the property's independent oracle: it reads a whole candidate set at
/// once, whereas [`RetentionSelection`] sees one entry at a time.
fn reference_selection(
    candidates: &BTreeMap<String, u64>,
    policy: RetentionPolicy,
) -> BTreeMap<String, u64> {
    let mut retained = BTreeMap::new();
    let mut retained_bytes = 0_u64;
    for (name, bytes) in candidates {
        let has_file_capacity = retained.len() < policy.max_files;
        let has_byte_capacity = *bytes <= policy.max_bytes.saturating_sub(retained_bytes);
        if has_file_capacity && has_byte_capacity {
            retained_bytes = retained_bytes.saturating_add(*bytes);
            retained.insert(name.clone(), *bytes);
        }
    }
    retained
}

/// Convert an oracle result into the path-keyed shape selection state uses.
fn as_paths(retained: &BTreeMap<String, u64>) -> BTreeMap<Utf8PathBuf, u64> {
    retained
        .iter()
        .map(|(name, bytes)| (Utf8PathBuf::from(name.clone()), *bytes))
        .collect()
}

/// Run one selection over `candidates` in the given arrival order.
fn select_in_order<'a>(
    candidates: impl Iterator<Item = (&'a String, &'a u64)>,
    policy: RetentionPolicy,
) -> (BTreeMap<Utf8PathBuf, u64>, Vec<String>) {
    let mut selection = RetentionSelection::new(policy);
    let mut reclaimed = Vec::new();
    for (name, bytes) in candidates {
        let removed = selection.select(Utf8PathBuf::from(name.clone()), *bytes);
        reclaimed.extend(removed.into_iter().map(|(path, _)| path.to_string()));
    }
    (selection.paths, reclaimed)
}

/// Order candidates by a seeded hash of their names.
///
/// The creation order must be unrelated to path order and reproducible from the
/// printed proptest seed, so a failing case can be replayed from it alone.
/// Sorting by a hash of each name mixed with the seed gives both without a
/// random number generator: the result is a permutation of the candidates, and
/// the retention pass is required not to observe it.
fn seed_ordered<'a>(candidates: &mut [(&'a String, &'a u64)], seed: u64) {
    candidates.sort_by_key(|(name, _)| hash(name.as_bytes()) ^ seed);
}

/// Hash `bytes` with FNV-1a, purely to scatter the creation order.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |digest, byte| {
        (digest ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Return whether `name` names a Windows device rather than a file.
///
/// Windows resolves a device name in every directory, in any letter case, and
/// regardless of what follows it: the compared text is everything before the
/// first `.`, so `prn.dd`, `PrN` and `nul.tar.gz` all name devices, and
/// `prn.dd` cannot be created as a sidecar however well it matches the
/// generated shape. The reserved stems are `CON`, `PRN`, `AUX`, `NUL`, and
/// `COM` or `LPT` followed by exactly one of `1`–`9` or the superscript digits
/// `¹`, `²` and `³`; `COM0` and `COM10` are ordinary names. Only the four bare
/// stems are reachable from the generated `[a-z]{1,4}` base, and the numbered
/// families keep the predicate correct if that shape ever widens.
fn is_windows_device_name(name: &str) -> bool {
    /// Report whether `stem` is a device name ignoring letter case.
    fn is_device_stem(stem: &str) -> bool {
        let is_bare_device = ["con", "prn", "aux", "nul"]
            .iter()
            .any(|device| stem.eq_ignore_ascii_case(device));
        let is_numbered_device = ["com", "lpt"].iter().any(|prefix| {
            stem.get(..prefix.len())
                .is_some_and(|device| device.eq_ignore_ascii_case(prefix))
                && stem
                    .get(prefix.len()..)
                    .is_some_and(is_single_device_number)
        });
        is_bare_device || is_numbered_device
    }

    /// Report whether `number` names exactly one device in its family.
    ///
    /// Microsoft lists the superscript forms beside the digits, so `COM¹` and
    /// `COM1` name the same device while `COM10` names none.
    fn is_single_device_number(number: &str) -> bool {
        matches!(
            number,
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
    }

    let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
    is_device_stem(stem)
}

/// Generate one sidecar name that a Windows host can create.
///
/// Filtering each name rather than each generated map keeps the rejection next
/// to the value that caused it, and lets both properties share one domain.
fn writable_sidecar_name() -> impl Strategy<Value = String> {
    "[a-z]{1,4}\\.dd".prop_filter("sidecar names must be creatable on Windows", |name| {
        !is_windows_device_name(name)
    })
}

/// Generate candidate sidecars that a Windows host can actually create.
///
/// The shuffled property materializes its candidates as files, so the
/// generator excludes names no host in the CI matrix can write. The ascending
/// property builds its candidates from the same strategy, so a device name
/// cannot re-enter one domain unnoticed.
fn writable_candidates(
    values: RangeInclusive<u64>,
) -> impl Strategy<Value = BTreeMap<String, u64>> {
    btree_map(writable_sidecar_name(), values, 0..12)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Lexically ascending arrivals agree with the whole-set oracle.
    ///
    /// This ties the bounded selection state's arithmetic to an independently
    /// written rule over the same inputs.
    #[test]
    fn ascending_arrivals_match_the_whole_set_greedy_selection(
        candidates in writable_candidates(0..=40),
        max_files in 0usize..=4,
        max_bytes in 0u64..=80,
    ) {
        let policy = RetentionPolicy::new(max_files, max_bytes);
        let (retained, _) = select_in_order(candidates.iter(), policy);

        let expected = reference_selection(&candidates, policy);
        prop_assert_eq!(
            &retained,
            &as_paths(&expected),
            "ascending arrivals must reproduce the whole-set greedy result"
        );
        let retained_bytes: u64 = retained.values().sum();
        prop_assert!(
            retained.len() <= max_files,
            "retained {} paths above the {max_files}-file budget",
            retained.len()
        );
        prop_assert!(
            retained_bytes <= max_bytes,
            "retained {retained_bytes} bytes above the {max_bytes}-byte budget"
        );
    }

    /// The pass retains the greedy selection whatever order creation happened in.
    ///
    /// Everything is exercised through the pruning entry point rather than
    /// through [`RetentionSelection`] alone, because ordering is the pass's
    /// responsibility: a pass that selected as it read the directory would
    /// agree with this oracle only by luck of the listing order.
    #[test]
    fn shuffled_creation_order_yields_the_whole_set_greedy_selection(
        candidates in writable_candidates(1..=40),
        max_files in 0usize..=4,
        max_bytes in 0u64..=80,
        seed in any::<u64>(),
    ) {
        let workspace = tempfile::tempdir().expect("the property needs a scratch workspace");
        let dir = temporary_dir(&workspace)
            .expect("the scratch workspace must open as a capability");
        let policy = RetentionPolicy::new(max_files, max_bytes);

        let mut creation_order: Vec<(&String, &u64)> = candidates.iter().collect();
        seed_ordered(&mut creation_order, seed);
        for (name, bytes) in creation_order {
            let length = usize::try_from(*bytes)
                .expect("generated candidate sizes fit a usize");
            let published = sidecar(&format!(".netsuke/dyndep/{name}"), &"x".repeat(length));
            drop(
                materialize_dyndep_files(&dir, std::slice::from_ref(&published))
                    .expect("each candidate sidecar must materialize"),
            );
        }

        let current = sidecar(".netsuke/dyndep/current.dd", "current");
        let lease = materialize_dyndep_files(&dir, std::slice::from_ref(&current))
            .expect("the current bundle must materialize");
        prune_dyndep_sidecars(&dir, &lease, std::slice::from_ref(&current), policy)
            .expect("retention must succeed within the property's bounds");

        let retained: BTreeMap<String, u64> = sidecar_names(&dir)
            .expect("the scratch directory must be readable")
            .into_iter()
            .filter(|path| has_extension(path, "dd"))
            .filter_map(|path| {
                let name = dyndep_entry_name(&path)?.to_owned();
                if name == "current.dd" {
                    return None;
                }
                let bytes = dir
                    .metadata(&path)
                    .expect("a retained sidecar must be readable")
                    .len();
                Some((name, bytes))
            })
            .collect();

        prop_assert_eq!(
            &retained,
            &reference_selection(&candidates, policy),
            "the retained sidecars must not depend on the creation order"
        );
    }

    /// Repeated publication with generated, varying sizes honours both budgets
    /// once the current bundle is set aside.
    #[test]
    fn repeated_publication_stays_within_both_budgets(
        sizes in vec(1usize..=24, 1..=5),
        max_files in 0usize..=3,
        max_bytes in 0u64..=40,
    ) {
        let workspace = tempfile::tempdir().expect("the property needs a scratch workspace");
        let dir = temporary_dir(&workspace)
            .expect("the scratch workspace must open as a capability");
        let policy = RetentionPolicy::new(max_files, max_bytes);

        let mut latest = None;
        for (index, size) in sizes.iter().enumerate() {
            let published =
                sidecar(&format!(".netsuke/dyndep/sized-{index}.dd"), &"x".repeat(*size));
            let lease = materialize_dyndep_files(&dir, std::slice::from_ref(&published))
                .expect("a published sidecar must materialize");
            prune_dyndep_sidecars(&dir, &lease, std::slice::from_ref(&published), policy)
                .expect("retention must succeed within the property's bounds");
            latest = Some(published);
            drop(lease);
        }
        let latest_sidecar = latest.expect("a generated series is never empty");

        let sidecars = sidecar_names(&dir)
            .expect("the scratch directory must be readable")
            .into_iter()
            .filter(|path| has_extension(path, "dd"))
            .count();
        prop_assert!(
            sidecars <= max_files + 1,
            "retained {sidecars} sidecars beyond the {max_files}-file budget and current bundle"
        );
        let total_bytes = retained_sidecar_bytes(&dir)
            .expect("the scratch directory must be readable");
        let obsolete_bytes = total_bytes
            .checked_sub(latest_sidecar.content().len() as u64)
            .expect("retention must keep the current bundle's sidecar");
        prop_assert!(
            obsolete_bytes <= max_bytes,
            "retained {obsolete_bytes} obsolete bytes above the {max_bytes}-byte budget"
        );
        prop_assert!(
            dir.open(latest_sidecar.relative_path()).is_ok(),
            "retention must preserve the latest bundle's sidecar"
        );
    }
}

/// Device names are recognized in every spelling Windows accepts.
///
/// The extension, its absence, the letter case and the position of the first
/// dot must all leave the stem classified as a device: each of these forms has
/// failed to materialize on a Windows host or is documented as equivalent to
/// the bare device name.
#[rstest]
#[case::con("con.dd")]
#[case::prn("prn.dd")]
#[case::aux("aux.dd")]
#[case::nul("nul.dd")]
#[case::com1("com1.dd")]
#[case::com9("com9.dd")]
#[case::lpt1("lpt1.dd")]
#[case::lpt9("lpt9.dd")]
#[case::mixed_case("PrN.dd")]
#[case::uppercase("NUL.DD")]
#[case::mixed_case_numbered("Com1.dd")]
#[case::other_extension("prn.txt")]
#[case::multiple_extensions("nul.tar.gz")]
#[case::stem_before_first_dot("prn.txt.dd")]
#[case::superscript_one("com¹.dd")]
#[case::superscript_three("lpt³.dd")]
#[case::without_extension("aux")]
fn device_names_are_recognized(#[case] name: &str) {
    assert!(
        is_windows_device_name(name),
        "{name} must be classified as a Windows device name"
    );
}

/// Near misses stay ordinary sidecar names.
///
/// A predicate that accepted these would silently shrink the generated domain,
/// which is why they are as important as the device cases above.
#[rstest]
#[case::zero("com0.dd")]
#[case::two_digits("com10.dd")]
#[case::longer_base("printer.dd")]
#[case::prefixed_base("conx.dd")]
#[case::similar_base("prnx.dd")]
#[case::shorter_base("co.dd")]
fn ordinary_names_are_not_devices(#[case] name: &str) {
    assert!(
        !is_windows_device_name(name),
        "{name} must remain an ordinary sidecar name"
    );
}

proptest! {
    /// The candidate generator never offers a name Windows cannot create.
    ///
    /// The classification cases above pin the predicate; this checks the
    /// generator against a literal device set and a literal name shape instead,
    /// so a predicate weakened to accept everything cannot make both checks
    /// pass together. Only the four bare stems are reachable from the generated
    /// base, so the literal set is exhaustive for this shape.
    #[test]
    fn generated_candidates_are_writable_sidecars(candidates in writable_candidates(0..=40)) {
        for name in candidates.keys() {
            let (stem, extension) = name
                .split_once('.')
                .expect("every generated name carries an extension");
            prop_assert_eq!(extension, "dd", "generated names keep the dd extension");
            prop_assert!(
                (1..=4).contains(&stem.len()) && stem.bytes().all(|byte| byte.is_ascii_lowercase()),
                "generated stems keep the [a-z]{{1,4}} shape, got {stem:?}"
            );
            prop_assert!(
                !matches!(stem, "con" | "prn" | "aux" | "nul"),
                "the generator offered the Windows device name {stem:?}"
            );
        }
    }
}
