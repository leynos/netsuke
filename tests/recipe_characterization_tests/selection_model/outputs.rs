//! Comparing two output paths the way production does.
//!
//! `AXIOM-PATH-EQ` is exercised by the corpus rather than proved here; this
//! module is the model's statement of it, kept apart from the model so the
//! model's module stays within the file-size limit.

/// The components two output paths are compared by.
///
/// This mirrors `AXIOM-PATH-EQ`, which the corpus exercises rather than this
/// model proving: `camino` path equality drops interior `.` components and
/// repeated or trailing separators, but keeps a *leading* `.` and any `..`.
/// So `x/./out`, `x//out`, and `x/out/` all equal `x/out`, while `./out` and
/// `x/z/../out` do not.
pub(super) fn path_components(path: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    // A leading separator is the root and is significant: `/a/b` is not the
    // same output as `a/b`. `camino` yields a `RootDir` component there, so
    // the model marks it the same way rather than letting the empty split
    // segment vanish.
    if path.starts_with('/') {
        parts.insert(0, "/");
    }
    // A leading `.` is significant; every later one is not.
    let keep = usize::from(parts.first() == Some(&"."));
    let mut cleaned = Vec::with_capacity(parts.len());
    for (index, part) in parts.into_iter().enumerate() {
        if index < keep || part != "." {
            cleaned.push(part);
        }
    }
    cleaned
}

/// Whether two output paths name the same output.
pub(crate) fn same_output(left: &str, right: &str) -> bool {
    path_components(left) == path_components(right)
}
