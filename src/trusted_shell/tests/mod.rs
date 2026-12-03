//! Test suites for trusted admission, search, and classification.
//!
//! The property suites compare production against independent oracles over
//! generated inputs, the enumeration runs every small grid and component
//! sequence, and the classification table drives every selection kind through
//! the finite host, environment, and inspection states.

mod admission_property_tests;
mod classification;
mod exhaustive;
mod registry_agreement;
mod search_property_tests;
