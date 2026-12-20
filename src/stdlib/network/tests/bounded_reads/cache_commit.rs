//! Exercise fetch-cache commit and removal through a real directory capability.

use super::super::super::{CacheEntry, File, cache_response, discard_partial_cache, read_response};
use super::super::{CacheWorkspace, Result, cache_workspace, ensure, rstest};
use super::{Script, ScriptedReader};
use std::io;
use url::Url;

#[rstest]
#[case("read")]
#[case("limit")]
#[case("write")]
#[case("sync")]
#[case("success")]
fn cache_commit_boundary(
    cache_workspace: Result<CacheWorkspace>,
    #[case] stage: &str,
) -> Result<()> {
    let (_temp, dir, _) = cache_workspace?;
    let entry = CacheEntry::new(&dir, "entry");
    let url = Url::parse("https://example.org/")?;
    let mut removals = 0;
    let result = cache_response(
        &entry,
        |file| {
            let body = b"body".as_slice();
            match stage {
                "read" => read_response(
                    &url,
                    ScriptedReader::new([Script::Bytes(vec![1]), Script::Failed("read failed")]).0,
                    4,
                    Some(file),
                ),
                "limit" => read_response(&url, body, 3, Some(file)),
                "write" => read_response(&url, body, 4, Some(&mut [0_u8; 1].as_mut_slice())),
                _ => read_response(&url, body, 4, Some(file)),
            }
        },
        |file| {
            if stage == "sync" {
                Err(io::Error::other("sync failed"))
            } else {
                file.sync_all()
            }
        },
        |cache| {
            removals += 1;
            discard_partial_cache(cache);
        },
    );
    if stage == "success" {
        ensure!(
            result? == b"body" && dir.read("entry")? == b"body",
            "expected a complete cache entry"
        );
        ensure!(removals == 0, "committed entry must survive");
    } else {
        let error = result.expect_err("injected failure should prevent commit");
        ensure!(
            removals == 1,
            "{stage} error {error} caused {removals} removals"
        );
        ensure!(
            dir.metadata("entry")
                .expect_err("partial entry should be gone")
                .kind()
                == io::ErrorKind::NotFound,
            "expected missing entry after {stage}"
        );
    }
    Ok(())
}

#[rstest]
fn cleanup_failure_preserves_sync_error(cache_workspace: Result<CacheWorkspace>) -> Result<()> {
    let (_temp, dir, _) = cache_workspace?;
    let entry = CacheEntry::new(&dir, "entry");
    let result = cache_response(
        &entry,
        |_| Ok(Vec::new()),
        |_| Err(io::Error::other("primary sync failure")),
        |cache| {
            dir.remove_file(cache.path())
                .expect("writer must be closed");
            dir.create_dir(cache.path())
                .expect("simulate removal failure");
            discard_partial_cache(cache);
        },
    );
    ensure!(
        dir.metadata("entry")?.is_dir(),
        "cleanup must have reached the replacement"
    );
    let error = result.expect_err("sync must fail");
    ensure!(
        error.to_string().contains("primary sync failure"),
        "lost primary failure in {error}"
    );
    Ok(())
}

#[cfg(panic = "unwind")]
#[rstest]
fn unwind_discards_entry(cache_workspace: Result<CacheWorkspace>) -> Result<()> {
    let (_temp, dir, _) = cache_workspace?;
    let entry = CacheEntry::new(&dir, "entry");
    let outcome = std::panic::catch_unwind(|| {
        cache_response(
            &entry,
            |_| std::panic::resume_unwind(Box::new("transfer interrupted")),
            File::sync_all,
            discard_partial_cache,
        )
    });
    ensure!(outcome.is_err(), "transfer must unwind");
    ensure!(
        dir.metadata("entry")
            .expect_err("unwind must remove entry")
            .kind()
            == io::ErrorKind::NotFound,
        "expected missing entry"
    );
    Ok(())
}
