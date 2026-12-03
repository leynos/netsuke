//! Property and enumeration suites for trusted admission.
//!
//! The property suites compare production against an independent scan oracle
//! over generated component sequences for both host families. The enumeration
//! runs every sequence up to length five over a small alphabet, which is the
//! bounded correspondence evidence the design record cites beside the Verus
//! kernel.

mod admission_property_tests;

mod exhaustive;
