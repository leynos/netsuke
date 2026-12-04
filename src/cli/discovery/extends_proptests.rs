//! Generated-depth coverage for the upstream `extends` chain bound.
//!
//! `OrthoConfig` v0.12.0 rejects a chain naming more than `MAX_EXTENDS_DEPTH`
//! files, counting the file that starts it. The named 64- and 65-file cases in
//! `unit_tests` are the readable specification; these generated cases exercise
//! every depth around the threshold so a future change to the loader cannot
//! move the boundary without failing here.

use super::load_layers_from_path;
use super::unit_tests::write_extends_chain;
use cap_std::{ambient_authority, fs::Dir};
use ortho_config::OrthoError;
use proptest::prelude::*;
use tempfile::tempdir;

proptest! {
    /// Every generated chain depth lands on the side of the limit it belongs to.
    ///
    /// The range spans both sides of `MAX_EXTENDS_DEPTH`, so the threshold and
    /// its neighbours are exercised. Each case writes its chain into a fresh
    /// directory, so no case can observe another's files.
    #[test]
    fn generated_chain_depths_respect_the_extends_limit(
        depth in 1_usize..=(ortho_config::MAX_EXTENDS_DEPTH + 2),
    ) {
        let dir = tempdir().expect("create chain directory");
        let root = Dir::open_ambient_dir(dir.path(), ambient_authority())
            .expect("open chain directory");
        write_extends_chain(&root, depth).expect("write generated chain");

        let result = load_layers_from_path(&dir.path().join("config.toml"));
        if depth <= ortho_config::MAX_EXTENDS_DEPTH {
            let layers = result.expect("a chain within the limit should load");
            prop_assert_eq!(
                layers.len(),
                depth,
                "every admitted file should contribute one layer for depth {}",
                depth
            );
        } else {
            match result {
                Ok(layers) => prop_assert!(
                    false,
                    "a {}-file chain should be rejected, got {} layers",
                    depth,
                    layers.len()
                ),
                Err(error) => prop_assert!(
                    matches!(
                        error.as_ref(),
                        OrthoError::ExtendsDepthExceeded { limit, .. }
                            if *limit == ortho_config::MAX_EXTENDS_DEPTH
                    ),
                    "the rejection should name the upstream limit for depth {}: {error:?}",
                    depth
                ),
            }
        }
    }
}
