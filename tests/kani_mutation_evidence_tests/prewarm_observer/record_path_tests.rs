//! Tests for the optional prewarm record path environment seam.
//!
//! An absent, empty, or whitespace-only variable disables the durable channel;
//! any other read failure is reported. These tests keep that distinction
//! explicit, and cover the poisoned-mutex recovery the observer relies on.

use std::sync::{Arc, Mutex};

use anyhow::Result;
use camino::Utf8PathBuf;
use mockable::MockEnv;
use rstest::rstest;

use super::config::lock;
use super::record::RECORD_PATH_ENV;
use super::record_path_from_env;

#[test]
fn record_paths_are_read_from_the_injected_environment() {
    let mut env = MockEnv::new();
    env.expect_raw()
        .withf(|key| key == RECORD_PATH_ENV)
        .return_once(|_| Ok("target/kani-mutation-prewarm/record.json".to_owned()));

    assert_eq!(
        record_path_from_env(&env).expect("the record path must be read"),
        Some(Utf8PathBuf::from(
            "target/kani-mutation-prewarm/record.json"
        )),
        "a set record path must be returned"
    );
}

#[rstest]
#[case::absent(Err(std::env::VarError::NotPresent))]
#[case::empty(Ok(String::new()))]
#[case::whitespace(Ok(" ".to_owned()))]
fn an_absent_empty_or_whitespace_record_path_is_optional(
    #[case] value: Result<String, std::env::VarError>,
) {
    let mut env = MockEnv::new();
    env.expect_raw().return_once(move |_| value);

    assert_eq!(
        record_path_from_env(&env).expect("the record path must be read"),
        None,
        "an absent, empty, or whitespace-only record path must not publish"
    );
}

#[test]
fn lock_recovers_a_poisoned_mutex() {
    let mutex = Arc::new(Mutex::new(7_u32));
    let held = Arc::clone(&mutex);
    let joined = std::thread::spawn(move || {
        let _guard = held.lock().expect("the test mutex starts unpoisoned");
        panic!("poison the mutex while the guard is held");
    })
    .join();

    assert!(
        joined.is_err(),
        "the poisoning thread must panic, otherwise the mutex is not poisoned"
    );
    assert_eq!(
        *lock(&mutex),
        7,
        "a poisoned mutex must still yield the value recorded before the panic"
    );
}

#[test]
fn a_record_path_is_preserved_verbatim() {
    let mut env = MockEnv::new();
    env.expect_raw()
        .return_once(|_| Ok(" target/record.json ".to_owned()));

    assert_eq!(
        record_path_from_env(&env).expect("the record path must be read"),
        Some(Utf8PathBuf::from(" target/record.json ")),
        "a non-empty path must not be trimmed"
    );
}

#[test]
fn an_unreadable_record_path_is_an_error() {
    let mut env = MockEnv::new();
    env.expect_raw().return_once(|_| {
        Err(std::env::VarError::NotUnicode(std::ffi::OsString::from(
            "bad",
        )))
    });

    assert!(
        record_path_from_env(&env).is_err(),
        "an unreadable record path must be reported, not treated as absent"
    );
}
