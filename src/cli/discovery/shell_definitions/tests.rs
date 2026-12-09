//! Unit tests for occurrence validation, with rendering applied.
//!
//! Each case names the exact field key and rule text, so removing or
//! weakening a shape check fails a test rather than silently widening what
//! an operator may declare. The bounded cases count emitted UTF-8 bytes: an
//! unknown field name is a bare 64-byte preview, while a declaring path is a
//! quoted 64-byte preview whose count includes both quotes and the marker.

use super::*;
use serde_json::json;

/// State that a definition is well formed apart from the field under test.
fn well_formed() -> serde_json::Map<String, Value> {
    json!({
        "name": "dash",
        "executable": "dash",
        "args": ["-c"],
    })
    .as_object()
    .cloned()
    .expect("the fixture literal is an object")
}

/// Wrap one entry list as a configuration document declaring `shells`.
fn declaring(entries: &Value) -> Value {
    json!({ SHELLS_KEY: entries })
}

/// Return the key and message of the single diagnostic `value` warrants.
fn single_diagnostic(value: &Value) -> (String, String) {
    let errors = occurrence_errors(value, None);
    assert_eq!(errors.len(), 1, "expected one diagnostic: {errors:?}");
    let error = errors.first().expect("asserted exactly one diagnostic");
    validation_parts(error)
}

/// Split one validation error into its key and message.
fn validation_parts(error: &OrthoError) -> (String, String) {
    let OrthoError::Validation { key, message } = error else {
        panic!("expected a validation error, got {error:?}");
    };
    (key.clone(), message.clone())
}

#[test]
fn unknown_field_is_rejected_by_name() {
    let mut entry = well_formed();
    entry.insert("executabl".to_owned(), json!("dash"));

    let (key, message) = single_diagnostic(&declaring(&json!([entry])));

    assert_eq!(key, "shells[0].executabl");
    assert_eq!(
        message,
        "is not a field of a shell definition; expected name, executable, and args"
    );
}

#[test]
fn missing_name_is_reported_against_its_key() {
    let mut entry = well_formed();
    entry.remove("name");

    let (key, message) = single_diagnostic(&declaring(&json!([entry])));

    assert_eq!(key, "shells[0].name");
    assert!(message.starts_with("is required"), "unexpected: {message}");
}

#[test]
fn missing_executable_is_reported_against_its_key() {
    let mut entry = well_formed();
    entry.remove("executable");

    let (key, message) = single_diagnostic(&declaring(&json!([entry])));

    assert_eq!(key, "shells[0].executable");
    assert!(message.starts_with("is required"), "unexpected: {message}");
}

#[test]
fn missing_args_is_reported_against_its_key() {
    let mut entry = well_formed();
    entry.remove("args");

    let (key, message) = single_diagnostic(&declaring(&json!([entry])));

    assert_eq!(key, "shells[0].args");
    assert!(message.starts_with("is required"), "unexpected: {message}");
}

#[test]
fn non_list_shells_is_rejected_at_the_registry_key() {
    let (key, message) = single_diagnostic(&declaring(&json!("dash")));

    assert_eq!(key, "shells");
    assert_eq!(message, "must be a list of shell definitions");
}

#[test]
fn non_table_entry_is_rejected_at_its_index() {
    let (key, message) = single_diagnostic(&declaring(&json!(["dash"])));

    assert_eq!(key, "shells[0]");
    assert_eq!(
        message,
        "must be a table declaring name, executable, and args"
    );
}

#[test]
fn wrong_typed_name_is_rejected_without_echoing_it() {
    let mut entry = well_formed();
    entry.insert("name".to_owned(), json!(1));

    let (key, message) = single_diagnostic(&declaring(&json!([entry])));

    assert_eq!(key, "shells[0].name");
    assert_eq!(message, "must be a string");
}

#[test]
fn wrong_typed_arguments_are_rejected_without_echoing_them() {
    let mut entry = well_formed();
    entry.insert("args".to_owned(), json!("-c"));

    let (key, message) = single_diagnostic(&declaring(&json!([entry])));

    assert_eq!(key, "shells[0].args");
    assert_eq!(message, "must be a list of strings");
}

#[test]
fn every_fault_in_one_entry_is_reported() {
    let value = declaring(&json!([{
        "name": 1,
        "args": ["-c"],
        "extra": true,
    }]));

    let keys = occurrence_errors(&value, None)
        .iter()
        .map(|error| validation_parts(error).0)
        .collect::<Vec<_>>();

    assert_eq!(
        keys,
        vec!["shells[0].extra", "shells[0].name", "shells[0].executable"]
    );
}

#[test]
fn an_absent_key_yields_no_diagnostic() {
    assert!(occurrence_errors(&json!({"jobs": 2}), None).is_empty());
    assert!(!declares_shells(&json!({"jobs": 2})));
    assert!(declares_shells(&declaring(&json!([]))));
}

#[test]
fn rendering_names_the_declaring_file_once() {
    let source = Utf8Path::new("/etc/netsuke/config.toml");
    let errors = occurrence_errors(&declaring(&json!("dash")), Some(source));
    let error = errors.first().expect("expected one diagnostic");
    let (key, message) = validation_parts(error);

    assert_eq!(key, "shells");
    assert_eq!(
        message,
        "must be a list of shell definitions; declared in \"/etc/netsuke/config.toml\""
    );
}

/// Bound a rejected unknown field name by emitted bytes rather than characters.
#[test]
fn an_unknown_field_name_preview_is_bounded() {
    let mut entry = well_formed();
    entry.insert("x".repeat(80), json!(true));

    let (key, _) = single_diagnostic(&declaring(&json!([entry])));
    let shown = key
        .strip_prefix("shells[0].")
        .expect("the diagnostic key should name the unknown field");

    assert_eq!(
        shown.len(),
        64,
        "the bare field preview must fill the 64-byte budget: {shown:?}"
    );
    assert!(
        shown.ends_with('…'),
        "a bounded field name must state the omission: {shown:?}"
    );
}

/// Escape a control character in an unknown field name.
#[test]
fn an_unknown_field_name_escapes_controls() {
    let mut entry = well_formed();
    entry.insert("odd\u{7}name".to_owned(), json!(true));

    let (key, message) = single_diagnostic(&declaring(&json!([entry])));

    assert_eq!(
        key, "shells[0].odd\\u{7}name",
        "the field key should carry the visible escape spelling"
    );
    assert_eq!(
        message, "is not a field of a shell definition; expected name, executable, and args",
        "the rule text should be unaffected by the field name"
    );
}

/// Count the declaring path's quotes and marker inside the byte budget.
#[test]
fn a_declaring_path_preview_counts_its_frame() {
    let long_path = format!("/{}/config.toml", "x".repeat(90));
    let source = Utf8Path::new(&long_path);
    let errors = occurrence_errors(&declaring(&json!("dash")), Some(source));
    let error = errors.first().expect("expected one diagnostic");
    let (_, message) = validation_parts(error);
    let clause = message
        .split_once("declared in ")
        .map(|(_, clause)| clause)
        .expect("the message should name the declaring file");

    assert!(
        clause.len() <= 64,
        "the quoted path preview must count its quotes within 64 bytes: {clause:?}"
    );
    assert!(
        clause.ends_with("…\""),
        "the marker must sit inside the closing quote: {clause:?}"
    );
}

/// Escape a control character in a declaring path.
#[test]
fn a_declaring_path_escapes_controls() {
    let source = Utf8Path::new("/etc/\u{7}netsuke.toml");
    let errors = occurrence_errors(&declaring(&json!("dash")), Some(source));
    let error = errors.first().expect("expected one diagnostic");
    let (_, message) = validation_parts(error);

    assert!(
        message.ends_with("declared in \"/etc/\\u{7}netsuke.toml\""),
        "the declaring path should be escaped inside its frame: {message:?}"
    );
    assert!(
        !message.contains('\u{7}'),
        "a raw control must never reach the diagnostic: {message:?}"
    );
}

/// Omit the declaring clause when the layer has no file.
#[test]
fn a_source_less_diagnostic_omits_the_declaring_clause() {
    let errors = occurrence_errors(&declaring(&json!("dash")), None);
    let error = errors.first().expect("expected one diagnostic");
    let (key, message) = validation_parts(error);

    assert_eq!(
        key, "shells",
        "the diagnostic key should be the registry key"
    );
    assert_eq!(
        message, "must be a list of shell definitions",
        "a source-less layer must not fabricate a declaring file"
    );
}
