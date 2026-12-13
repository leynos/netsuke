//! Classify the project configuration file's identity for authority decisions.
//!
//! Discovery computes the project key once per scan, so each candidate root and
//! each stored layer occurrence can be compared against it without
//! re-normalizing every recorded path. The key separates two questions that the
//! merge must not conflate: whether a path *is* the project file, and whether
//! that identity could be established at all.

use super::super::paths::{PathNormalizer, absolute_spelling};
use camino::Utf8Path;
use std::path::{Path, PathBuf};

/// Closed answer to whether a candidate root is the project configuration file.
///
/// The three states keep identification and trust apart. A definite project
/// match may be skipped from the fallback scan, because the project pass loads
/// it again with project quarantine. `Other` is the only state that may donate
/// operator authority. `Unresolved` is neither: it cannot prove the candidate
/// is the project file, so skipping it could drop an ordinary user chain, and
/// it cannot prove the candidate is something else, so granting authority would
/// be a guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CandidateIdentity {
    /// The candidate resolves to, or literally spells, the project file.
    Project,
    /// The candidate could not be resolved and is not the literal key.
    Unresolved,
    /// The candidate provably names a different file.
    Other,
}

/// Authority decision for the root a candidate chain was selected from.
///
/// The states keep trust apart from identification. Only a candidate that
/// provably names another file may donate operator authority. A candidate that
/// spells the project configuration path is project scope even when it
/// resolves elsewhere, because that path is a mutable alias. An unresolved
/// candidate is neither: it cannot be ruled out as the project file, so it
/// carries no authority and is quarantined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::cli::discovery) enum RootProvenance {
    /// A candidate provably names a file other than the project file.
    Operator,
    /// The candidate names the project configuration path.
    Project,
    /// The candidate cannot be ruled out as the project file.
    Untrusted,
}

impl RootProvenance {
    /// Report whether this root may donate operator authority.
    pub(super) const fn is_trusted(self) -> bool {
        matches!(self, Self::Operator)
    }

    /// Report whether this root is the project configuration file.
    pub(super) const fn is_project(self) -> bool {
        matches!(self, Self::Project)
    }
}

/// The project key paired with the resolution seam that classified it.
///
/// Discovery compares every candidate with the key through the same normalizer
/// that produced the key, so the two can never be resolved by different views of
/// the filesystem. Carrying the pair as one value keeps that invariant visible
/// in the signatures rather than in a comment, and keeps the helpers that need
/// both within a readable parameter list.
#[derive(Clone, Copy)]
pub(in crate::cli::discovery) struct ProjectIdentity<'a> {
    /// Resolution seam that classified `project_key`.
    normalizer: &'a dyn PathNormalizer,
    /// Key for the project configuration file, when discovery has one.
    project_key: Option<&'a ProjectKey>,
}

impl<'a> ProjectIdentity<'a> {
    /// Pair `normalizer` with the key it classified.
    pub(in crate::cli::discovery) const fn new(
        normalizer: &'a dyn PathNormalizer,
        project_key: Option<&'a ProjectKey>,
    ) -> Self {
        Self {
            normalizer,
            project_key,
        }
    }

    /// Borrow the resolution seam that classified the project key.
    pub(super) const fn normalizer(&self) -> &'a dyn PathNormalizer {
        self.normalizer
    }

    /// Return the project spelling the key was classified from, if any.
    pub(super) fn project_spelling(&self) -> Option<&'a Path> {
        self.project_key.map(ProjectKey::spelling)
    }

    /// Report whether `candidate` is a definite match for the project file.
    ///
    /// A literal spelling identifies the project file even when the key is
    /// ambiguous or the spelling resolves elsewhere; the path is a mutable
    /// alias, so its current target is not evidence about the file the
    /// selector named. Only a definite match may be skipped from the fallback
    /// scan, because the project pass loads the same chain again with project
    /// quarantine. An unresolved candidate that does not spell the project
    /// path stays in the walk and is loaded untrusted instead.
    pub(super) fn candidate_is_project_file(&self, candidate: &Path) -> bool {
        self.project_key.is_some_and(|key| {
            key.classify_candidate(self.normalizer, candidate) == CandidateIdentity::Project
        })
    }

    /// Report whether `candidate` provably names a file other than the project one.
    ///
    /// The project configuration is not a user file, because a project can
    /// influence it wherever it is read from. Trust is granted only to a
    /// candidate that provably names another file: an ambiguous key or an
    /// unresolvable candidate cannot rule the project file out, so both fail
    /// closed.
    pub(super) fn candidate_is_trusted(&self, candidate: &Path) -> bool {
        self.classify_root(candidate).is_trusted()
    }

    /// Decide a candidate root's authority before its chain is loaded.
    ///
    /// The decision is a single observation. The result is carried with the
    /// loaded chain, and re-observing the filesystem after loading may only
    /// withhold authority: a target that changed while the chain loaded must
    /// not restore trust the root did not have when it was selected.
    pub(in crate::cli::discovery) fn classify_root(&self, candidate: &Path) -> RootProvenance {
        let Some(key) = self.project_key else {
            return RootProvenance::Operator;
        };
        if key.is_ambiguous() {
            return RootProvenance::Untrusted;
        }
        match key.classify_candidate(self.normalizer, candidate) {
            CandidateIdentity::Project => RootProvenance::Project,
            CandidateIdentity::Other => RootProvenance::Operator,
            CandidateIdentity::Unresolved => RootProvenance::Untrusted,
        }
    }
}

/// Normalized comparison key for the project configuration file.
pub(in crate::cli::discovery) struct ProjectKey {
    /// Absolute lexical spelling the selector used for the project file.
    spelling: PathBuf,
    /// Normalized key, or the literal spelling when resolution failed.
    key: PathBuf,
    /// Literal spelling, retained only when the key is not valid UTF-8.
    lossy: Option<String>,
    /// Whether an existing project file could not be normalized.
    ///
    /// An unresolvable project file cannot be proven distinct from any
    /// occurrence, so discovery withholds operator authority rather than grant
    /// it to a project-controlled file.
    unresolved: bool,
    /// Whether the key resolved when it was captured.
    ///
    /// A captured resolution is evidence of one identity. If the path stops
    /// resolving later, that is a change, not the pre-existing absence that an
    /// unresolved capture represents, so the two cases are kept apart.
    resolved: bool,
}

impl ProjectKey {
    /// Build the comparison key while keeping resolution failures observable.
    ///
    /// Normalization reads the original path, not its lossy spelling. Passing
    /// the spelling would fail to resolve a project file that exists under a
    /// directory whose name is not valid UTF-8, and that failure would mark the
    /// key ambiguous, withholding authority from every occurrence — including
    /// valid operator shells. The spelling is therefore kept for authority
    /// decisions, the fallback comparison, and the diagnostics that need text.
    pub(in crate::cli::discovery) fn classify(
        normalizer: &(impl PathNormalizer + ?Sized),
        path: &Path,
    ) -> Self {
        let (key, is_resolved) = normalizer
            .normalize(path)
            .map_or_else(|_| (path.to_path_buf(), false), |key| (key, true));
        Self {
            spelling: absolute_spelling(path),
            lossy: key
                .to_str()
                .is_none()
                .then(|| path.to_string_lossy().into_owned()),
            key,
            unresolved: !is_resolved && may_exist(normalizer, path),
            resolved: is_resolved,
        }
    }

    /// Report whether a recorded layer path is the project configuration file.
    pub(super) fn matches(&self, path: &Utf8Path) -> bool {
        self.matches_path(path.as_std_path())
    }

    /// Borrow the absolute lexical spelling this key classified.
    pub(in crate::cli::discovery) fn spelling(&self) -> &Path {
        &self.spelling
    }

    /// Report whether `path` spells the project configuration path.
    ///
    /// The project path is a mutable alias, so its spelling is authority
    /// evidence: whatever the alias resolves to now, a candidate that spells
    /// it names project configuration. The comparison is lexical and absolute,
    /// so it never performs a filesystem query that a concurrent writer could
    /// change between observations.
    pub(super) fn is_project_spelling(&self, path: &Path) -> bool {
        self.spelling == path || absolute_spelling(path) == self.spelling
    }

    /// Report whether `path` still resolves to the identity this key recorded.
    ///
    /// A path that resolved when the key was captured but now names a
    /// different file, or no longer resolves at all, is an inconsistent
    /// observation: discovery may withhold authority on that evidence but never
    /// grant it. A key that did not resolve at capture has no identity to
    /// compare against, so a path that still fails to resolve at the same
    /// spelling is consistent and ordinary discovery without a project file is
    /// unaffected.
    pub(in crate::cli::discovery) fn still_matches(
        &self,
        normalizer: &impl PathNormalizer,
        path: &Path,
    ) -> bool {
        if self.resolved {
            return normalizer
                .normalize(path)
                .is_ok_and(|resolved| self.matches_path(&resolved));
        }
        normalizer.normalize(path).map_or_else(
            |_| self.matches_path(path),
            |resolved| self.matches_path(&resolved),
        )
    }

    /// Classify a candidate root against the project configuration file.
    ///
    /// The spelling is checked before resolution. The project path is a
    /// mutable alias, so a candidate that spells it is the project file even
    /// when the alias now resolves to another target; trusting that target
    /// would let a lower-trust writer promote project configuration. Otherwise
    /// resolving the candidate keeps a differently-cased or short-name
    /// spelling from looking distinct on a case-insensitive filesystem, and
    /// resolves a link to the project file so it cannot be mistaken for an
    /// independent user file.
    ///
    /// A candidate that neither spells the project path nor resolves to it is
    /// reported as [`CandidateIdentity::Unresolved`] rather than as a plain
    /// miss. Collapsing it into a miss would let an identity that cannot be
    /// established grant operator authority, which is the silent trust upgrade
    /// the key's own ambiguity flag already refuses.
    pub(super) fn classify_candidate(
        &self,
        normalizer: &(impl PathNormalizer + ?Sized),
        path: &Path,
    ) -> CandidateIdentity {
        if self.is_project_spelling(path) {
            return CandidateIdentity::Project;
        }
        match normalizer.normalize(path) {
            Ok(resolved) if self.matches_path(&resolved) => CandidateIdentity::Project,
            Ok(_) => CandidateIdentity::Other,
            Err(_) if self.matches_path(path) => CandidateIdentity::Project,
            Err(_) => CandidateIdentity::Unresolved,
        }
    }

    /// Report whether a plain path is literally the project configuration file.
    ///
    /// Identification stays literal even when normalization failed, so the
    /// existing project-scope second pass keeps the same deduplication outcome.
    pub(super) fn matches_path(&self, path: &Path) -> bool {
        self.key.as_os_str() == path.as_os_str()
            || self
                .lossy
                .as_deref()
                .is_some_and(|lossy| lossy == path.to_string_lossy())
    }

    /// Report whether the project file's identity could not be established.
    ///
    /// Authority classification treats every occurrence as possibly the project
    /// file in that state; only identification, not trust, is ambiguous.
    pub(super) const fn is_ambiguous(&self) -> bool {
        self.unresolved
    }
}

/// Report whether an unresolvable project path must be treated as present.
///
/// A missing project file cannot appear as an occurrence, so the literal
/// fallback key stays trustworthy. One that exists but will not resolve does
/// not, and neither does a path whose existence could not be established at
/// all: an unreadable directory entry is classified as present, because
/// concluding absence from a failed query is exactly the silent trust upgrade
/// the ambiguity flag exists to prevent.
fn may_exist(normalizer: &(impl PathNormalizer + ?Sized), path: &Path) -> bool {
    normalizer.exists(path).unwrap_or(true)
}
