//! Step definitions for the trusted shell resolution scenarios.
//!
//! Each step mutates one scenario world; the `When` steps build the resolver
//! and resolve through the same production entry points the composition root
//! will use. The inspection closure records every path it sees and returns the
//! outcome the scenario declared, so a scenario can assert the exact inspected
//! sequence. Step functions must not use `expect`, because the framework's lint
//! does not recognise step attributes as test code; a missing precondition
//! panics with a message instead.

use crate::shell_selection::{HostFamily, ShellName, ShellSelection};
use crate::trusted_shell::error::{
    Inspection, PathExtFault, ShellResolutionError, SystemLocationCause, SystemLocationFault,
    UnavailableCause, UnusableReason,
};
use crate::trusted_shell::registry::ConfiguredShell;
use crate::trusted_shell::resolved::{ResolvedSelection, ResolvedShell};
use crate::trusted_shell::resolver::{HostLookups, ShellResolver};
use crate::trusted_shell::search_path::TrustedEnvironment;
use camino::{Utf8Path, Utf8PathBuf};
use rstest::fixture;
use rstest_bdd_macros::{given, then, when};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::rc::Rc;

/// One outcome the scenario's inspection reports.
type Outcome = Result<Inspection, io::ErrorKind>;

/// State shared by the steps of one scenario.
#[derive(Default)]
pub(crate) struct World {
    /// The modelled host family.
    host: Option<HostFamily>,
    /// The raw `PATH` value.
    path: Option<String>,
    /// The raw `PATHEXT` value.
    pathext: Option<String>,
    /// The configured definitions.
    configured: Vec<ConfiguredShell>,
    /// Declared inspection outcomes, keyed by candidate path.
    outcomes: BTreeMap<String, Outcome>,
    /// The trusted locator's result; `Err(())` means a locator failure.
    powershell: Option<Result<String, ()>>,
    /// The resolver construction result.
    construction: Option<Result<(), String>>,
    /// The resolution result.
    resolution: Option<Result<ResolvedSelection, ShellResolutionError>>,
    /// Every path the inspection saw, in order.
    seen: Rc<RefCell<Vec<String>>>,
}

/// Provide the scenario world.
#[fixture]
pub(crate) fn world() -> World {
    World::default()
}

/// Strip one pair of surrounding double quotes from a captured value.
fn value(mut text: String) -> String {
    if text.starts_with('"') && text.ends_with('"') {
        text.remove(0);
        text.pop();
    }
    text
}

/// Translate the scenario's host word.
fn host_family(word: &str) -> HostFamily {
    match word {
        "Unix-like" => HostFamily::UnixLike,
        "Windows" => HostFamily::Windows,
        other => panic!("unknown host family {other:?}"),
    }
}

/// Return the world's host or fail the scenario with a message.
fn host(world: &World) -> HostFamily {
    let Some(host) = world.host else {
        panic!("a Given step must select the host first");
    };
    host
}

/// Record one declared inspection outcome.
fn declare(world: &mut World, path: String, outcome: Outcome) {
    world.outcomes.insert(value(path), outcome);
}

/// Select the host family and `PATH`.
#[given("a {family} host whose PATH is {path}")]
fn host_and_path(world: &mut World, family: String, path: String) {
    let family_word = value(family);
    world.host = Some(host_family(&family_word));
    world.path = Some(value(path));
}

/// Select the host family, `PATH`, and `PATHEXT`.
#[given("PATHEXT is {pathext}")]
fn pathext(world: &mut World, pathext: String) {
    world.pathext = Some(value(pathext));
}

/// Declare an executable candidate.
#[given("{path} is an executable file")]
fn executable_file(world: &mut World, path: String) {
    declare(world, path, Ok(Inspection::Executable));
}

/// Declare an absent candidate.
#[given("{path} is missing")]
fn missing_file(world: &mut World, path: String) {
    declare(world, path, Ok(Inspection::Missing));
}

/// Declare a candidate the process may not reach.
#[given("examining {path} is denied")]
fn denied_file(world: &mut World, path: String) {
    declare(
        world,
        path,
        Ok(Inspection::Unusable(UnusableReason::PermissionDenied)),
    );
}

/// Declare a candidate whose inspection faults.
#[given("examining {path} fails")]
fn faulting_file(world: &mut World, path: String) {
    declare(world, path, Err(io::ErrorKind::TimedOut));
}

/// Declare one configured definition.
#[given("a configured shell {name} running {executable} with arguments {args}")]
fn configured_shell(world: &mut World, name: String, executable: String, args: String) {
    let parsed = match ShellName::parse(&value(name)) {
        Ok(parsed) => parsed,
        Err(error) => panic!("the scenario shell name is invalid: {error}"),
    };
    world.configured.push(ConfiguredShell {
        name: parsed,
        executable: value(executable),
        args: value(args).split_whitespace().map(str::to_owned).collect(),
    });
}

/// Declare the trusted Windows PowerShell location.
#[given("the trusted Windows PowerShell is {path}")]
fn trusted_powershell(world: &mut World, path: String) {
    world.powershell = Some(Ok(value(path)));
}

/// Build the resolver and resolve one selection.
fn resolve(world: &mut World, selection: &ShellSelection) {
    let host = host(world);
    let environment = TrustedEnvironment::new(
        host,
        world.path.clone().map(OsString::from),
        world.pathext.clone().map(OsString::from),
    );
    let resolver = match ShellResolver::new(environment, world.configured.clone()) {
        Ok(resolver) => resolver,
        Err(error) => {
            world.construction = Some(Err(error.to_string()));
            return;
        }
    };
    world.construction = Some(Ok(()));
    let outcomes = world.outcomes.clone();
    let seen = Rc::clone(&world.seen);
    let inspect = move |path: &Utf8Path| {
        let text = path.as_str().to_owned();
        seen.borrow_mut().push(text.clone());
        match outcomes.get(&text) {
            Some(Ok(inspection)) => Ok(*inspection),
            Some(Err(kind)) => Err(io::Error::from(*kind)),
            None => Ok(Inspection::Missing),
        }
    };
    let powershell = world.powershell.clone();
    let locate = move || match &powershell {
        Some(Ok(path)) => Ok(Utf8PathBuf::from(path.clone())),
        _ => Err(SystemLocationFault {
            expected: None,
            cause: SystemLocationCause::DirectoryUnusable,
        }),
    };
    let lookups = HostLookups {
        inspect,
        locate_power_shell: locate,
    };
    world.resolution = Some(resolver.resolve(selection, &lookups));
}

/// Resolve the platform default.
#[when("the platform default is resolved")]
fn resolve_platform_default(world: &mut World) {
    resolve(world, &ShellSelection::PlatformDefault);
}

/// Resolve one named shell.
#[when("the shell {name} is resolved")]
fn resolve_named(world: &mut World, name: String) {
    let parsed = match ShellName::parse(&value(name)) {
        Ok(parsed) => parsed,
        Err(error) => panic!("the scenario shell name is invalid: {error}"),
    };
    resolve(world, &ShellSelection::Named(parsed));
}

/// Build the resolver without resolving anything.
#[when("the resolver is built")]
fn build_resolver(world: &mut World) {
    let host = host(world);
    let environment = TrustedEnvironment::new(
        host,
        world.path.clone().map(OsString::from),
        world.pathext.clone().map(OsString::from),
    );
    world.construction = Some(
        ShellResolver::new(environment, world.configured.clone())
            .map(|_| ())
            .map_err(|error| error.to_string()),
    );
}

/// Return the resolved shell or fail the scenario with a message.
fn resolved(world: &World) -> &ResolvedShell {
    match world.resolution.as_ref() {
        Some(Ok(ResolvedSelection::Shell(shell))) => shell,
        Some(Ok(ResolvedSelection::Direct)) => panic!("expected a shell, got direct execution"),
        Some(Err(error)) => panic!("expected a resolved shell, got {error}"),
        None => panic!("the When step must resolve before this Then step"),
    }
}

/// Return the resolution failure or fail the scenario with a message.
fn failure(world: &World) -> &ShellResolutionError {
    match world.resolution.as_ref() {
        Some(Err(error)) => error,
        Some(Ok(value)) => panic!("expected a failure, got {value:?}"),
        None => panic!("the When step must resolve before this Then step"),
    }
}

/// Assert the complete execution value.
#[then("the execution value names {name} at {path} with arguments {args}")]
fn execution_value(world: &World, name: String, path: String, args: String) {
    let shell = resolved(world);
    assert_eq!(shell.name(), value(name), "the resolved name should match");
    assert_eq!(
        shell.executable().as_str(),
        value(path),
        "the resolved executable should match"
    );
    let wanted = value(args);
    let expected: Vec<&str> = wanted.split_whitespace().collect();
    let actual: Vec<&str> = shell.args().iter().map(String::as_str).collect();
    assert_eq!(actual, expected, "the fixed arguments should match");
}

/// Assert the resolved executable alone.
#[then("the resolved executable is {path}")]
fn resolved_executable(world: &World, path: String) {
    assert_eq!(
        resolved(world).executable().as_str(),
        value(path),
        "the resolved executable should match"
    );
}

/// Assert that exactly one path was examined.
#[then("exactly {path} was examined")]
fn exactly_one(world: &World, path: String) {
    assert_eq!(
        world.seen.borrow().clone(),
        vec![value(path)],
        "the inspected sequence should contain exactly this path"
    );
}

/// Assert that exactly two paths were examined in order.
#[then("exactly {first} then {second} were examined")]
fn exactly_two(world: &World, first: String, second: String) {
    assert_eq!(
        world.seen.borrow().clone(),
        vec![value(first), value(second)],
        "the inspected sequence should contain exactly these paths in order"
    );
}

/// Assert that nothing was examined.
#[then("no file was examined")]
fn nothing_examined(world: &World) {
    assert!(
        world.seen.borrow().is_empty(),
        "no file should have been examined, saw {:?}",
        world.seen.borrow()
    );
}

/// Assert the failure class.
#[then("resolution fails as unknown")]
fn fails_unknown(world: &World) {
    assert!(
        matches!(failure(world), ShellResolutionError::Unknown { .. }),
        "expected an unknown failure, got {}",
        failure(world)
    );
}

/// Assert the unsupported class.
#[then("resolution fails as unsupported")]
fn fails_unsupported(world: &World) {
    assert!(
        matches!(failure(world), ShellResolutionError::Unsupported { .. }),
        "expected an unsupported failure, got {}",
        failure(world)
    );
}

/// Assert the unavailable class.
#[then("resolution fails as unavailable")]
fn fails_unavailable(world: &World) {
    assert!(
        matches!(failure(world), ShellResolutionError::Unavailable { .. }),
        "expected an unavailable failure, got {}",
        failure(world)
    );
}

/// Assert the blank-extension fault and its index.
#[then("resolution fails because PATHEXT entry {index} is empty")]
fn fails_blank_entry(world: &World, index: String) {
    let expected = match value(index).parse::<usize>() {
        Ok(parsed) => parsed,
        Err(error) => panic!("the scenario index is invalid: {error}"),
    };
    match failure(world) {
        ShellResolutionError::TrustedEnvironment {
            fault: PathExtFault::EntryBlank { index: reported },
            ..
        } => assert_eq!(
            reported.get(),
            expected,
            "the fault should name the blank entry"
        ),
        other => panic!("expected a blank-entry fault, got {other}"),
    }
}

/// Assert the reported skipped positions.
#[then("the failure reports skipped PATH entries {indexes}")]
fn reports_skipped(world: &World, indexes: String) {
    let expected: Vec<usize> = value(indexes)
        .replace(',', " ")
        .replace(" and ", " ")
        .split_whitespace()
        .map(|index| match index.parse::<usize>() {
            Ok(parsed) => parsed,
            Err(error) => panic!("the scenario index is invalid: {error}"),
        })
        .collect();
    match failure(world) {
        ShellResolutionError::Unavailable {
            cause:
                UnavailableCause::NoAdmissibleDirectory { skipped }
                | UnavailableCause::NotOnSearchPath { skipped, .. },
            ..
        } => {
            let reported: Vec<usize> = skipped.iter().map(|(index, _)| index.get()).collect();
            assert_eq!(reported, expected, "the skipped positions should match");
        }
        other => panic!("expected an unavailable search, got {other}"),
    }
}

/// Assert the construction failure and its configuration key.
#[then("construction fails as misconfigured at {key}")]
fn fails_misconfigured(world: &World, key: String) {
    let wanted = value(key);
    match world.construction.as_ref() {
        Some(Err(message)) => assert!(
            message.contains(&wanted),
            "the construction failure should name {wanted}, got {message}"
        ),
        Some(Ok(())) => panic!("construction should have failed"),
        None => panic!("the When step must build the resolver first"),
    }
}
