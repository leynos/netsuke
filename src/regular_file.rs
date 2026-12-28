//! Open capability-relative regular inputs before applying a consumer's byte limit.

use std::io;

use camino::Utf8Path;
#[cfg(unix)]
use cap_std::fs_utf8::OpenOptionsExt;
use cap_std::fs_utf8::{Dir, File, OpenOptions};

use crate::localization::{self, keys};

/// Open a file for reading and check the same handle that supplies the bytes.
///
/// Keep cap-std's normal confined symlink resolution. On Unix a FIFO may
/// otherwise wait for a writer before the handle can be inspected.
///
/// # Errors
///
/// Preserve open and metadata errors and reject non-regular handles.
pub(crate) fn open(dir: &Dir, path: &Utf8Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(
        i32::try_from(rustix::fs::OFlags::NONBLOCK.bits())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?,
    );
    let file = dir.open_with(path, &options)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            localization::message(keys::STDLIB_PATH_NOT_REGULAR_FILE)
                .with_arg(
                    "path",
                    crate::terminal_text::terminal_safe(path.as_str()).into_owned(),
                )
                .to_string(),
        ));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    //! Check regular-file admission and the Linux non-blocking open policy.

    use super::{Dir, Utf8Path, open};
    use anyhow::{Context, ensure};
    use cap_std::ambient_authority;
    use rstest::{fixture, rstest};

    /// Keep a temporary root alive alongside its directory capability.
    #[fixture]
    fn workspace() -> anyhow::Result<(tempfile::TempDir, Dir)> {
        let root = tempfile::tempdir()?;
        let dir = Dir::open_ambient_dir(
            Utf8Path::from_path(root.path()).context("UTF-8 fixture path")?,
            ambient_authority(),
        )?;
        Ok((root, dir))
    }

    #[rstest]
    fn reject_a_directory_even_if_the_platform_can_open_it(
        workspace: anyhow::Result<(tempfile::TempDir, Dir)>,
    ) -> anyhow::Result<()> {
        let (_root, dir) = workspace?;
        dir.create_dir("directory")?;
        ensure!(
            open(&dir, Utf8Path::new("directory")).is_err(),
            "a directory must never be admitted as a regular input"
        );
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[rstest]
    fn input_open_is_nonblocking_and_refuses_fifos(
        workspace: anyhow::Result<(tempfile::TempDir, Dir)>,
    ) -> anyhow::Result<()> {
        use super::{OpenOptions, io};
        use rustix::fs::{Dev, FileType, Mode, OFlags, fcntl_getfl, mknodat};

        let (_root, dir) = workspace?;
        dir.write("input", b"data")?;
        let file = open(&dir, Utf8Path::new("input"))?;
        ensure!(
            fcntl_getfl(&file)?.contains(OFlags::NONBLOCK),
            "a blocking open could hang before metadata validation"
        );
        mknodat(
            &dir,
            "pipe",
            FileType::Fifo,
            Mode::RUSR | Mode::WUSR,
            Dev::default(),
        )?;
        // Holding both ends makes even a mistakenly blocking read-open return.
        let _peer = dir.open_with("pipe", OpenOptions::new().read(true).write(true))?;
        let error = open(&dir, Utf8Path::new("pipe"))
            .err()
            .context("FIFO must be rejected")?;
        ensure!(
            error.kind() == io::ErrorKind::InvalidInput,
            "wrong FIFO error: {error}"
        );
        Ok(())
    }
}
