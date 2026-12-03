//! The trusted shell resolution proofs.
//!
//! The kernel states and proves the contract roadmap task 11.2.3 gives the
//! resolver: admission partitions the trusted `PATH` component sequence, the
//! search is the first decisive cell of the candidate grid, a faulted
//! extension input returns before any inspection, every inspected path lies
//! inside an admitted directory, and an exhausted search reports the admission
//! record. The model's classifier and probe are parameters, so the proofs do
//! not restate the production predicates; the production side is pinned by the
//! tables, property suites, and exhaustive enumeration beside the module.
//!
//! `EP-M2` admits the components; `EP-M3a` adds the search and the resolution
//! layer that ties admission and search together.
//!
//! No `assume`, `admit`, external body, or axiom beyond `vstd`'s own appears.

use vstd::prelude::*;

verus! {

mod admission;

/// Provide the entry point Verus requires; it carries no proof of its own.
fn main() {}

} // verus!