//! Unit tests for config discovery through injected environment access.

use super::*;
use crate::cli::test_support::TestEnv;
use anyhow::{Context, ensure};
use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs::Dir};
use ortho_config::OrthoError;
use rstest::rstest;
use std::path::PathBuf;
use tempfile::tempdir;

#[test]
fn env_config_path_returns_none_when_var_unset() {
    let env = TestEnv::default();
    assert!(env_config_path(&env, "__NETSUKE_TEST_VAR").is_none());
}

#[test]
fn env_config_path_returns_none_when_var_empty() {
    let env = TestEnv::default().with_var("__NETSUKE_TEST_VAR", "");
    assert!(env_config_path(&env, "__NETSUKE_TEST_VAR").is_none());
}

#[test]
fn env_config_path_returns_path_when_var_set() {
    let env = TestEnv::default().with_var("__NETSUKE_TEST_VAR", "/tmp/foo.toml");
    let result = env_config_path(&env, "__NETSUKE_TEST_VAR");
    assert_eq!(result, Some(PathBuf::from("/tmp/foo.toml")));
}

#[rstest]
#[case::cli_wins_over_env(Some("/env/path.toml"), Some("/cli/path.toml"), Some("/cli/path.toml"))]
#[case::env_used_without_cli(Some("/env/path.toml"), None, Some("/env/path.toml"))]
#[case::none_when_sources_missing(None, None, None)]
fn explicit_config_path_obeys_precedence(
    #[case] env_path: Option<&'static str>,
    #[case] cli_path: Option<&'static str>,
    #[case] expected: Option<&'static str>,
) {
    let mut env = TestEnv::default();
    if let Some(path) = env_path {
        env = env.with_var(CONFIG_ENV_VAR, path);
    }
    let cli = Cli {
        config: cli_path.map(PathBuf::from),
        ..Cli::default()
    };

    assert_eq!(
        explicit_config_path_with_env(&cli, &env),
        expected.map(PathBuf::from)
    );
}

#[test]
fn collect_diag_file_layers_uses_injected_explicit_config() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let config_path = dir.path().join("netsuke.toml");
    let config_dir = Dir::open_ambient_dir(dir.path(), ambient_authority())?;
    config_dir.write("netsuke.toml", b"json = true\n")?;

    let env = TestEnv::default().with_var(CONFIG_ENV_VAR, config_path.as_os_str());
    let discovered = collect_diag_file_layers_with_env(&Cli::default(), &env);
    // `load_config_file_as_chain` canonicalises the layer path through the
    // same normalizer discovery uses, so compare the injected path in that
    // canonical form. On Windows this folds short-name and UNC-prefixed
    // spellings into the long-name form the layer records.
    let expected_path =
        paths::normalized_path_key(&paths::FsPathNormalizer, &config_path.to_string_lossy())
            .context("canonicalise injected config path")?
            .to_string_lossy()
            .into_owned();

    ensure!(
        discovered.layers().iter().any(|layer| layer
            .path()
            .is_some_and(|path| path.as_str() == expected_path)),
        "should include the injected explicit config layer at {expected_path}"
    );

    Ok(())
}

/// Which explicit selector names the invalid file.
#[derive(Clone, Copy)]
enum Selector {
    /// The `--config` command-line option.
    Cli,
    /// The `NETSUKE_CONFIG` environment variable.
    Env,
}

/// An invalid explicit selector fails even when a valid project file exists.
///
/// `OrthoConfig` v0.12.0 makes a non-empty `ConfigDiscoveryBuilder::env_var`
/// selector fail closed. Netsuke registers no selector with the dependency and
/// performs explicit selection itself, so this pins the equivalent Netsuke-owned
/// rule for both selectors it accepts: `--config` or `NETSUKE_CONFIG` naming a
/// missing file is an error, and the project file automatic discovery would
/// have found cannot stand in for it. The two branches are exclusive in
/// `collect_file_layers_with_env`; this test is what keeps them so.
#[rstest]
#[case::config_flag(Selector::Cli)]
#[case::config_env(Selector::Env)]
fn invalid_explicit_selector_fails_despite_a_valid_project_file(
    #[case] selector: Selector,
) -> anyhow::Result<()> {
    let dir = tempdir()?;
    let root = Dir::open_ambient_dir(dir.path(), ambient_authority())?;
    root.write(".netsuke.toml", b"json = true\n")?;
    let directory = Utf8PathBuf::from_path_buf(dir.path().to_path_buf())
        .map_err(|path| anyhow::anyhow!("temporary path should be UTF-8: {path:?}"))?;
    let missing = dir.path().join("missing.toml");
    let mut env = TestEnv::default();
    let cli = match selector {
        Selector::Cli => Cli {
            config: Some(missing),
            directory: Some(directory),
            ..Cli::default()
        },
        Selector::Env => {
            env = env.with_var(CONFIG_ENV_VAR, missing.as_os_str());
            Cli {
                directory: Some(directory),
                ..Cli::default()
            }
        }
    };

    let outcome = discover_file_layers(&cli, &env);

    ensure!(
        outcome.first_error().is_some(),
        "a missing explicit selector must fail even though a project file exists"
    );
    ensure!(
        outcome.layers().is_empty(),
        "automatic discovery must not supply layers when the explicit selector fails"
    );
    Ok(())
}

/// Write a `depth`-file TOML `extends` chain into `dir`.
///
/// `link_0` is the root ancestor, each later link extends the one before it,
/// and `config.toml` extends the last link. Every file carries `level =
/// <index>` so the layers are distinguishable. The chain contains exactly
/// `depth` files, including the entry file.
pub(super) fn write_extends_chain(dir: &Dir, depth: usize) -> anyhow::Result<()> {
    ensure!(depth >= 1, "a chain contains at least the entry file");
    for index in 0..depth - 1 {
        let body = if index == 0 {
            format!("level = {index}\n")
        } else {
            format!("level = {index}\nextends = \"link_{}.toml\"\n", index - 1)
        };
        dir.write(format!("link_{index}.toml"), body.as_bytes())?;
    }
    let entry = if depth <= 1 {
        String::from("level = 0\n")
    } else {
        format!(
            "level = {}\nextends = \"link_{}.toml\"\n",
            depth - 1,
            depth - 2
        )
    };
    dir.write("config.toml", entry.as_bytes())?;
    Ok(())
}

/// A chain exactly at the upstream limit still loads every layer.
///
/// `OrthoConfig` v0.12.0 bounds one `extends` chain at `MAX_EXTENDS_DEPTH`
/// files, counting the entry file. This pins that the boundary itself is
/// accepted and that the whole ancestor-first chain survives.
#[test]
fn configuration_chain_at_the_extends_limit_loads() -> anyhow::Result<()> {
    let depth = ortho_config::MAX_EXTENDS_DEPTH;
    let dir = tempdir()?;
    let root = Dir::open_ambient_dir(dir.path(), ambient_authority())?;
    write_extends_chain(&root, depth)?;

    let layers = load_layers_from_path(&dir.path().join("config.toml"))
        .context("a chain at the limit should load")?;

    ensure!(
        layers.len() == depth,
        "the whole chain should contribute one layer per file, got {} for depth {depth}",
        layers.len()
    );
    Ok(())
}

/// A chain one file past the upstream limit is rejected by name.
///
/// This is the user-visible consequence of the v0.12.0 bound: a chain that
/// 0.10.0 loaded now fails before the excess file is read. The error names the
/// limit rather than silently truncating the chain.
#[test]
fn configuration_chain_past_the_extends_limit_is_rejected() -> anyhow::Result<()> {
    let depth = ortho_config::MAX_EXTENDS_DEPTH + 1;
    let dir = tempdir()?;
    let root = Dir::open_ambient_dir(dir.path(), ambient_authority())?;
    write_extends_chain(&root, depth)?;

    let error = load_layers_from_path(&dir.path().join("config.toml"))
        .expect_err("a chain past the limit should be rejected");

    ensure!(
        matches!(
            error.as_ref(),
            OrthoError::ExtendsDepthExceeded { limit, .. }
                if *limit == ortho_config::MAX_EXTENDS_DEPTH
        ),
        "the rejection should name the upstream limit, got {error:?}"
    );
    Ok(())
}

/// Assert the loader's verdict for a chain of `depth` files.
///
/// The chain is written into a fresh temporary directory, so no case can
/// observe another's files, and the loader is the same explicit one production
/// uses. The property test in `extends_proptests` shares this helper, keeping
/// the generated and exhaustive cases on one assertion.
pub(super) fn assert_chain_depth_verdict(depth: usize) -> anyhow::Result<()> {
    let dir = tempdir()?;
    let root = Dir::open_ambient_dir(dir.path(), ambient_authority())?;
    write_extends_chain(&root, depth)?;

    let result = load_layers_from_path(&dir.path().join("config.toml"));
    if depth <= ortho_config::MAX_EXTENDS_DEPTH {
        let layers = result.with_context(|| format!("a {depth}-file chain should load"))?;
        ensure!(
            layers.len() == depth,
            "every admitted file should contribute one layer for depth {depth}, got {}",
            layers.len()
        );
        return Ok(());
    }

    let error = result
        .err()
        .with_context(|| format!("a {depth}-file chain should be rejected"))?;
    ensure!(
        matches!(
            error.as_ref(),
            OrthoError::ExtendsDepthExceeded { limit, .. }
                if *limit == ortho_config::MAX_EXTENDS_DEPTH
        ),
        "the rejection should name the upstream limit for depth {depth}: {error:?}"
    );
    Ok(())
}

/// Every depth from one file to two past the limit agrees with the limit.
///
/// The generated property test samples this range, and the named boundary
/// cases above are the readable specification. This sweep visits every value,
/// making the `ExecPlan`'s "every depth" claim deterministic evidence rather
/// than a hope about sampling. Two depths past the limit are enough to show
/// the rejection is not an off-by-one at the edge.
#[test]
fn every_chain_depth_agrees_with_the_extends_limit() -> anyhow::Result<()> {
    for depth in 1..=ortho_config::MAX_EXTENDS_DEPTH + 2 {
        assert_chain_depth_verdict(depth)?;
    }
    Ok(())
}
