//! Scopes are identified by span, and poisoning preserves coordinates.

use super::poisoning::{find_run, identifiers};
use super::{locate, poison};
use crate::mutation_selection::catalogue::{Mutant, parse};
use crate::mutation_selection::{files, source};

/// One record for `file` at `line`, with an optional function name and span.
fn records(file: &str, line: usize, function: Option<(&str, usize)>) -> Vec<Mutant> {
    let function_json = function.map_or_else(
        || "null".to_owned(),
        |(name, start)| {
            format!(
                "{{\"function_name\": \"{name}\", \"span\": {{\"start\": \
                 {{\"line\": {start}, \"column\": 5}}, \"end\": {{\"line\": \
                 {start}, \"column\": 9}}}}}}"
            )
        },
    );
    let json = format!(
        "[{{\"package\": \"netsuke-build\", \"file\": \"{file}\", \
         \"function\": {function_json}, \"replacement\": \"0\", \
         \"span\": {{\"start\": {{\"line\": {line}, \"column\": 9}}, \
         \"end\": {{\"line\": {line}, \"column\": 10}}}}}}]"
    );
    parse(json.as_bytes(), std::path::Path::new(".")).expect("the fixture record parses")
}

/// Two methods of one `impl`, identical in name and different in span.
const SAME_NAMED: &str = concat!(
    "impl Thing {\n",
    "    #[cfg(kani)]\n",
    "    fn insert_edge(&mut self) {\n",
    "        let value = 1;\n",
    "        value;\n",
    "    }\n",
    "    fn insert_edge(&mut self) {\n",
    "        let value = 2;\n",
    "        value;\n",
    "    }\n",
    "}\n",
);

#[test]
fn same_named_implementations_are_distinguished_by_span() {
    let first = records("src/example.rs", 4, Some(("Thing::insert_edge", 3)));
    let second = records("src/example.rs", 8, Some(("Thing::insert_edge", 7)));
    let located = locate("src/example.rs", SAME_NAMED, &first).expect("the first is located");
    let other = locate("src/example.rs", SAME_NAMED, &second).expect("the second is located");

    assert_ne!(
        located.first().map(|item| &item.scope.body),
        other.first().map(|item| &item.scope.body),
        "two same-named functions must not collapse into one scope"
    );
    assert_eq!(
        located.first().expect("one scope").scope.label,
        "insert_edge",
        "the label must name the method"
    );
}

#[test]
fn duplicate_records_belong_to_one_scope() {
    let mut duplicate = records("src/example.rs", 4, Some(("Thing::insert_edge", 3)));
    let extra = duplicate.first().expect("one record").clone();
    duplicate.push(extra);
    let located = locate("src/example.rs", SAME_NAMED, &duplicate).expect("duplicates are located");

    assert_eq!(located.len(), 1, "duplicates must not create two scopes");
    assert_eq!(
        located.first().expect("one scope").records.len(),
        2,
        "both records must be retained for reporting"
    );
}

#[test]
fn a_nested_constant_is_a_setup_error() {
    let source_text = concat!(
        "const OUTER: usize = 1;\n",
        "fn f() {\n",
        "    const INNER: usize = 2;\n",
        "    let _ = INNER;\n",
        "}\n",
    );
    let json = concat!(
        "[{\"package\": \"netsuke-build\", \"file\": \"src/example.rs\", ",
        "\"function\": {\"function_name\": \"f\", \"span\": {\"start\": ",
        "{\"line\": 2, \"column\": 1}, \"end\": {\"line\": 5, \"column\": 2}}}, ",
        "\"replacement\": \"0\", \"span\": {\"start\": {\"line\": 3, ",
        "\"column\": 9}, \"end\": {\"line\": 3, \"column\": 10}}},",
        "{\"package\": \"netsuke-build\", \"file\": \"src/example.rs\", ",
        "\"function\": null, \"replacement\": \"1\", \"span\": {\"start\": ",
        "{\"line\": 3, \"column\": 25}, \"end\": {\"line\": 3, ",
        "\"column\": 26}}}]",
    );
    let parsed = parse(json.as_bytes(), std::path::Path::new(".")).expect("the records parse");
    let error = locate("src/example.rs", source_text, &parsed)
        .expect_err("nested suppressed scopes are unclassified");

    assert!(
        error.to_string().contains("overlap"),
        "the failure must name the overlap: {error}"
    );
}

#[test]
fn an_unknown_function_is_a_setup_error() {
    let unknown = records("src/example.rs", 4, Some(("Thing::missing", 3)));
    let error = locate("src/example.rs", SAME_NAMED, &unknown).expect_err("the function is absent");
    assert!(
        error.to_string().contains("missing"),
        "the failure must name the function: {error}"
    );
}

#[test]
fn a_constant_without_a_function_is_located_by_containment() {
    let source_text = "const N: usize = 1 + 2;\nfn f() {}\n";
    let record = records("src/example.rs", 1, None);
    let located = locate("src/example.rs", source_text, &record).expect("the constant is found");

    assert_eq!(
        located.first().expect("one scope").scope.label,
        "N",
        "a function-less mutation belongs to the constant"
    );
}

#[test]
fn poisoning_preserves_length_and_newlines() {
    let root = tempfile::tempdir().expect("temp dir");
    files::open(root.path())
        .expect("the scratch root opens")
        .create_dir_all("src")
        .expect("the source directory is created");
    files::write(root.path(), "src/example.rs", SAME_NAMED).expect("the fixture is written");
    let record = records("src/example.rs", 4, Some(("Thing::insert_edge", 3)));
    let located = locate("src/example.rs", SAME_NAMED, &record).expect("the scope is located");
    let markers = poison(root.path(), &located).expect("the body is poisoned");
    let edited = files::read(root.path(), "src/example.rs").expect("the edit is readable");

    source::ensure_coordinates_preserved(SAME_NAMED, &edited)
        .expect("poisoning must preserve coordinates");
    assert!(
        edited.contains("zzq_scope_0"),
        "the body must carry the poison: {edited}"
    );
    assert_eq!(
        markers.first().map(|marker| marker.body_start_line),
        Some(3),
        "the marker must name the poisoned body's first line"
    );
}

#[test]
fn runs_are_split_by_both_newline_kinds() {
    let run = find_run(b"abcd\r\ne", 2).expect("the first run is long enough");
    let (range, with_call) = run;
    assert!(
        with_call,
        "a four-byte run has room for a call's parentheses"
    );
    assert_eq!(
        b"abcd\r\ne".get(range.clone()),
        Some(&b"abcd"[..]),
        "the run must be a newline-free slice: {range:?}"
    );
}

#[test]
fn identifier_collection_sees_nested_groups() {
    let found = identifiers("fn a() { let x = [1; 2]; }").expect("the source tokenizes");
    assert!(
        found.contains("x") && found.contains("let"),
        "nested identifiers must be collected: {found:?}"
    );
}
