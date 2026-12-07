//! Publication must not compile without a reservation proof.
//!
//! `materialize_dyndep_bundle` requires the proof the refusal returns, so a
//! command that skipped the refusal has nothing to pass. This fixture mirrors
//! the signature and calls it without the proof, which the compiler must
//! reject.

mod publication {
    /// Stand-in for the workspace handle publication writes through.
    pub struct Workspace;

    /// Stand-in for the proof the refusal returns.
    pub struct ReservedStateChecked;

    /// Stand-in for the generated bundle being published.
    pub struct GeneratedNinja;

    /// Stand-in for the publication lease.
    pub struct DyndepPublication;

    /// Mirror of `dyndep::materialize_dyndep_bundle`.
    pub fn materialize_dyndep_bundle(
        _workspace: &Workspace,
        _checked: &ReservedStateChecked,
        _bundle: &GeneratedNinja,
    ) -> DyndepPublication {
        DyndepPublication
    }
}

fn main() {
    let workspace = publication::Workspace;
    let bundle = publication::GeneratedNinja;
    let _ = publication::materialize_dyndep_bundle(&workspace, &bundle);
}
