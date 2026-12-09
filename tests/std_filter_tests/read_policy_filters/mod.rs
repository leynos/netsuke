//! File-reading policy tests for the bounded `contents`, `linecount`, `hash`,
//! and `digest` filters.
//!
//! The file-type and budget clauses of that policy are shared by all four
//! filters, so they are asserted through one table of filter cases: a policy
//! enforced on only some entry points then fails on the entry point that
//! ignores it instead of passing because a sibling filter was tested.
//! `filter_cases` owns the table and this module owns the render helpers;
//! `budget_tests` pins the byte budget, `file_type_tests` pins the symlink and
//! file-type policy,
//! `confinement_tests` pins resolution within the workspace capability, and
//! `unknown_kwargs_tests` pins the per-call keyword contract.
use anyhow::{Context, Result, bail, ensure};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use minijinja::context;

// Only `create_fifo` builds one, and it needs `mknodat`, which rustix offers
// on Linux alone: macOS has `mknod` but no `*at` form of it. The FIFO cases
// are therefore a Linux lane, and the macOS read-policy lane covers the
// symlink policy without them.
#[cfg(target_os = "linux")]
use anyhow::anyhow;
#[cfg(target_os = "linux")]
use rustix::fs::{Dev, FileType as RxFileType, Mode, mknodat};

pub(super) use super::support::fallible;

/// Inputs for one bounded-read render against a policy workspace.
#[derive(Clone, Copy)]
pub(super) struct PolicyRender<'a> {
    /// File-read budget configured on the stdlib environment.
    pub(super) limit: u64,
    /// Template registration name.
    pub(super) name: &'a str,
    /// Template source exercising a file-reading filter.
    pub(super) template: &'a str,
    /// Workspace root the stdlib environment is bound to.
    pub(super) root: &'a camino::Utf8Path,
    /// Path the template reads.
    pub(super) path: &'a camino::Utf8Path,
}

pub(crate) use filter_cases::{CONTENTS, DIGEST, FilterCase, HASH, LINECOUNT};

/// The `follow_symlinks` policy a policy test renders under.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Policy {
    /// The filter's default, which refuses a final symlink.
    Omitted,
    /// The explicit `follow_symlinks=false` spelling of the default.
    FollowFalse,
    /// The opt-in that resolves a final symlink.
    FollowTrue,
}

impl Policy {
    /// Every policy, in the order the policy tables exercise them.
    ///
    /// Only the manual-resolver modules iterate this list, and both are Linux
    /// test modules, so it is compiled where it has a caller; a lane that
    /// compiles the file-type tables alone already names each policy explicitly
    /// and would otherwise see this constant as dead code.
    #[cfg(target_os = "linux")]
    pub(super) const ALL: [Self; 3] = [Self::Omitted, Self::FollowFalse, Self::FollowTrue];

    /// Build a template that reads `path` through `case` under this policy.
    pub(super) fn template(self, case: FilterCase) -> String {
        self.kwargs()
            .map_or_else(|| case.template(), |kwargs| case.template_with(kwargs))
    }

    /// The stable label used in fixture and template names.
    pub(super) fn suffix(self) -> &'static str {
        match self {
            Self::Omitted => "default",
            Self::FollowFalse => "false",
            Self::FollowTrue => "true",
        }
    }

    /// Whether this policy asks the resolver to follow a final symlink.
    ///
    /// The FIFO cases and the manual-resolver cases ask this question; the
    /// cross-platform file-type table spells each expected outcome out per
    /// case instead. Both callers are Linux test modules, so the method is
    /// gated like `Self::ALL`: Windows and macOS compile neither caller and
    /// would otherwise see it as dead code.
    #[cfg(target_os = "linux")]
    pub(super) fn follows(self) -> bool {
        self == Self::FollowTrue
    }

    /// The keyword argument spelling, or `None` for the omitted default.
    fn kwargs(self) -> Option<&'static str> {
        match self {
            Self::Omitted => None,
            Self::FollowFalse => Some("follow_symlinks=false"),
            Self::FollowTrue => Some("follow_symlinks=true"),
        }
    }
}

/// Open `root` as an ambient capability for fixture setup.
///
/// Every fixture helper needs the workspace root as a directory capability
/// before it can create or inspect an entry, and the same ambient open with a
/// purpose-named failure would otherwise be repeated in each of them.
fn fixture_dir(root: &Utf8Path, purpose: &str) -> Result<Dir> {
    Dir::open_ambient_dir(root, ambient_authority())
        .with_context(|| format!("open workspace root {root} to {purpose}"))
}

/// Assert that `link` really is a symlink, failing setup when it is not.
///
/// The metadata read does not follow the link, so a regular file sitting at the
/// same path cannot pass for one. A special-file policy test must create the
/// requested file type or skip because that file type is unavailable; it must
/// not substitute a regular file, which here would invert the assertion — the
/// filters would be expected to reject a perfectly ordinary file.
pub(super) fn require_real_symlink(root: &Utf8Path, link: &Utf8Path) -> Result<()> {
    let dir = fixture_dir(root, "stat the symlink fixture")?;
    let name = link
        .file_name()
        .with_context(|| format!("symlink fixture {link} has no file name"))?;
    let metadata = dir
        .symlink_metadata(Utf8Path::new(name))
        .with_context(|| format!("stat symlink fixture {link}"))?;
    ensure!(
        metadata.file_type().is_symlink(),
        "fixture {link} is not a symlink; the symlink policy cannot be exercised \
         without one, and substituting a regular file would invert the assertions"
    );
    Ok(())
}

/// Assert that `link` really is a reparse point, failing setup when it is not.
///
/// This is the Windows counterpart of [`require_real_symlink`]. `mklink /J`
/// can silently produce something other than a junction — on a filesystem
/// without reparse-point support it fails, and a fixture that degraded to a
/// plain empty directory would still render, inverting the assertion: the
/// default policy rejects the files all four filters read, so a directory
/// would make every case pass for the wrong reason. The attribute is read
/// without following the link, so the check cannot be satisfied by the target.
///
/// A special-file policy test must create the requested file type or skip
/// because that file type is unavailable; it must not substitute one.
#[cfg(windows)]
pub(super) fn require_real_junction(root: &Utf8Path, link: &Utf8Path) -> Result<()> {
    use cap_std::fs::MetadataExt as _;

    /// `FILE_ATTRIBUTE_REPARSE_POINT`: the entry carries a reparse tag, which
    /// is what distinguishes a junction from the plain directory it points at.
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

    let dir = fixture_dir(root, "stat the junction fixture")?;
    let name = link
        .file_name()
        .with_context(|| format!("junction fixture {link} has no file name"))?;
    let metadata = dir
        .symlink_metadata(Utf8Path::new(name))
        .with_context(|| format!("stat junction fixture {link}"))?;
    ensure!(
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0,
        "fixture {link} is not a reparse point; the reparse-point policy cannot be \
         exercised without one, and substituting a plain directory would invert \
         the assertions"
    );
    Ok(())
}

/// Write `contents` to `name` inside `root`, returning the fixture's path.
pub(super) fn write_fixture(
    root: &Utf8Path,
    name: &str,
    contents: &[u8],
) -> Result<camino::Utf8PathBuf> {
    let dir = fixture_dir(root, &format!("write {name}"))?;
    dir.write(name, contents)
        .with_context(|| format!("write fixture {name}"))?;
    Ok(root.join(name))
}

/// Create a relative symlink named `link` inside `root`, returning its path.
///
/// The target is a sibling name rather than an absolute path so the fixture
/// stays inside the workspace on every platform. Callers verify the entry with
/// [`require_real_symlink`] before rendering, because a host that silently
/// substituted a regular file would invert a rejection assertion.
///
/// Only the Linux harness modules create a link explicitly; the cross-platform
/// file-type tables go through `fallible::file_symlink_fixture`, so the helper
/// is gated with its callers.
///
/// # Errors
///
/// Returns the setup error when the link cannot be created.
#[cfg(target_os = "linux")]
pub(super) fn create_symlink(
    root: &Utf8Path,
    link: &str,
    target: &str,
) -> Result<camino::Utf8PathBuf> {
    let dir = fixture_dir(root, &format!("create symlink {link}"))?;
    dir.symlink(target, link)
        .with_context(|| format!("create fixture symlink {link} -> {target}"))?;
    Ok(root.join(link))
}

/// Create a FIFO named `name` inside `root`, returning its path.
///
/// A FIFO is the special file that makes the open policy observable: opening
/// one for reading blocks until a writer appears unless the open carries
/// `O_NONBLOCK`, so a policy that omits the flag wedges the calling thread
/// rather than returning a rejection.
///
/// `mknodat` is a Linux entry point in rustix, so the fixture — and the FIFO
/// module that owns its cases — is Linux only.
#[cfg(target_os = "linux")]
pub(super) fn create_fifo(root: &Utf8Path, name: &str) -> Result<camino::Utf8PathBuf> {
    let dir = fixture_dir(root, "create the FIFO fixture")?;
    mknodat(
        &dir,
        name,
        RxFileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        Dev::default(),
    )
    .map_err(|err| anyhow!("create FIFO fixture {name}: {err}"))?;
    Ok(root.join(name))
}

/// Render a bounded-read template, returning the raw result for assertions.
pub(super) fn render_with_file_read_limit(
    render: PolicyRender<'_>,
) -> Result<std::result::Result<String, minijinja::Error>> {
    let mut env = fallible::stdlib_env_with_root_and_file_read_limit(render.root, render.limit)?;
    fallible::register_template(&mut env, render.name, render.template)?;
    let registered = env
        .get_template(render.name)
        .context("fetch policy template")?;
    Ok(registered.render(context!(path => render.path.as_str())))
}

/// A fixture to read and the operator ceiling to read it under.
#[derive(Clone, Copy)]
pub(super) struct ReadTarget<'a> {
    /// Workspace root the stdlib environment is bound to.
    pub(super) root: &'a Utf8Path,
    /// Path the template reads.
    pub(super) path: &'a Utf8Path,
    /// File-read budget configured on the stdlib environment.
    pub(super) limit: u64,
}

impl<'a> ReadTarget<'a> {
    /// Read `path` within `root` under a `limit`-byte budget.
    pub(super) const fn new(root: &'a Utf8Path, path: &'a Utf8Path, limit: u64) -> Self {
        Self { root, path, limit }
    }
}

/// Render `template` through `case` against `target`, tagged with `suffix`.
pub(super) fn render_case(
    case: FilterCase,
    suffix: &str,
    target: ReadTarget<'_>,
    template: &str,
) -> Result<std::result::Result<String, minijinja::Error>> {
    let name = case.name_for(suffix);
    render_with_file_read_limit(PolicyRender {
        limit: target.limit,
        name: &name,
        template,
        root: target.root,
        path: target.path,
    })
}

/// Unwrap the rejection from a render, naming the filter on failure.
pub(super) fn rejection(
    case: FilterCase,
    result: std::result::Result<String, minijinja::Error>,
) -> Result<minijinja::Error> {
    match result {
        Ok(output) => bail!("{}: expected a rejection but rendered {output}", case.name),
        Err(err) => Ok(err),
    }
}

mod budget_tests;

mod confinement_tests;

// The FIFO fixture needs `mknodat`, which rustix offers on Linux alone.
#[cfg(target_os = "linux")]
mod fifo_tests;

mod file_type_tests;

mod filter_cases;

#[cfg(target_os = "linux")]
mod resolver_child_tests;

#[cfg(target_os = "linux")]
mod resolver_fallback_tests;

#[cfg(target_os = "linux")]
mod resolver_trace;

mod unknown_kwargs_tests;
