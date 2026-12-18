//! Behavioural and property suites for trusted shell resolution.
//!
//! The property suites compare production against independent oracles over
//! generated inputs, the enumeration runs every small grid and component
//! sequence, and the classification table drives every selection kind through
//! the finite host, environment, and inspection states. The scenarios bind the
//! feature file to typed steps that drive the same production entry points.

mod admission_property_tests;
mod capture_once;
mod classification;
mod exhaustive;
mod merge;
mod redaction;
mod registry_agreement;
mod search_property_tests;
mod steps;

use rstest_bdd_macros::scenario;
use steps::{World, world};

/// Bind one scenario, keeping its generated test in this module.
macro_rules! scenario_test {
    ($function:ident, $name:literal) => {
        #[scenario(
                                            path = "src/trusted_shell/tests/trusted_shell.feature",
                                            name = $name
                                        )]
        fn $function(world: World) {
            drop(world);
        }
    };
}

scenario_test!(
    platform_default_never_searches,
    "The platform default never searches and ignores configured shells"
);
scenario_test!(
    configured_bare_executable_found_in_search_order,
    "A configured bare executable is found in search order"
);
scenario_test!(
    configured_absolute_executable_ignores_search_path,
    "A configured absolute executable ignores the search path"
);
scenario_test!(
    windows_search_tries_extensions_per_directory,
    "A Windows search tries extensions inside each directory"
);
scenario_test!(
    windows_powershell_comes_from_trusted_location,
    "Windows PowerShell comes from its trusted location"
);
scenario_test!(
    already_extended_name_receives_no_suffix,
    "An already extended name receives no suffix"
);
scenario_test!(
    repository_local_candidate_never_examined,
    "A repository-local candidate is never examined"
);
scenario_test!(
    skipped_entries_reported_when_nothing_found,
    "Skipped entries are reported when nothing is found"
);
scenario_test!(
    malformed_extension_list_not_replaced,
    "A malformed extension list is not replaced by the default"
);
scenario_test!(
    unreadable_directory_does_not_hide_later_executable,
    "An unreadable directory does not hide a later executable"
);
scenario_test!(
    inspection_fault_stops_the_search,
    "An inspection fault stops the search"
);
scenario_test!(
    unknown_name_reported_before_environment,
    "An unknown name is reported before the environment"
);
scenario_test!(
    unsupported_built_in_reported_before_environment,
    "An unsupported built-in is reported before the environment"
);
scenario_test!(
    unsafe_name_leaves_platform_default_unchanged,
    "An unsafe configured name leaves the platform default unchanged"
);
scenario_test!(
    unsafe_name_disables_only_itself,
    "An unsafe configured name disables only itself"
);
scenario_test!(
    definition_for_other_host_prevents_construction,
    "A definition spelled for the other host prevents construction"
);
