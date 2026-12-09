//! Parsing rejects malformed records instead of treating them as evidence.

use super::parse;

#[test]
fn a_documented_record_parses_into_its_coordinates() {
    let json = br#"[
            {
                "package": "netsuke-build",
                "file": "src/example.rs",
                "function": {
                    "function_name": "Thing::method",
                    "span": {
                        "start": {"line": 3, "column": 5},
                        "end": {"line": 8, "column": 6}
                    }
                },
                "replacement": "0",
                "span": {
                    "start": {"line": 5, "column": 9},
                    "end": {"line": 5, "column": 10}
                }
            }
        ]"#;
    let records = parse(json, std::path::Path::new(".")).expect("the record is documented");
    let first = records.first().expect("one record was parsed");
    assert_eq!(
        first.coordinate(),
        "src/example.rs:5:9",
        "the coordinate must be the mutation site, not the function span"
    );
    assert_eq!(
        first.function_identifier(),
        Some("method"),
        "the last path segment names the method"
    );
}

#[test]
fn an_empty_replacement_is_a_deletion_not_a_malformed_record() {
    let json = br#"[
            {
                "package": "netsuke-build",
                "file": "src/example.rs",
                "function": null,
                "replacement": "",
                "span": {
                    "start": {"line": 1, "column": 4},
                    "end": {"line": 1, "column": 5}
                }
            }
        ]"#;
    let records = parse(json, std::path::Path::new("."))
        .expect("cargo-mutants emits an empty replacement for a deletion");
    let first = records.first().expect("one record was parsed");
    assert_eq!(
        first.replacement, "",
        "a deletion must keep its empty replacement as part of its key"
    );
}

#[test]
fn a_non_array_document_is_rejected() {
    let error =
        parse(b"{}", std::path::Path::new(".")).expect_err("an object is not the documented array");
    assert!(
        error.to_string().contains("JSON array"),
        "the failure must name the expected shape: {error}"
    );
}

#[test]
fn an_inverted_span_is_rejected() {
    let json = br#"[
            {
                "package": "netsuke-build",
                "file": "src/example.rs",
                "function": null,
                "replacement": "0",
                "span": {
                    "start": {"line": 9, "column": 1},
                    "end": {"line": 2, "column": 1}
                }
            }
        ]"#;
    let error = parse(json, std::path::Path::new(".")).expect_err("an inverted span is malformed");
    assert!(
        error.to_string().contains("inverted"),
        "the failure must name the inverted span: {error}"
    );
}

#[test]
fn a_non_rust_file_is_rejected() {
    let json = br#"[
            {
                "package": "netsuke-build",
                "file": "README.md",
                "function": null,
                "replacement": "0",
                "span": {
                    "start": {"line": 1, "column": 1},
                    "end": {"line": 1, "column": 2}
                }
            }
        ]"#;
    let error = parse(json, std::path::Path::new(".")).expect_err("a non-Rust path is malformed");
    assert!(
        error.to_string().contains("Rust source"),
        "the failure must name the unexpected file: {error}"
    );
}
