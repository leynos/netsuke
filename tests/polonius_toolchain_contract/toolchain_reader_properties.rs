//! Generated documents checked against the `toml` crate and the consumers.
//!
//! The fixture matrix names the malformed shapes. These properties assemble
//! supported documents and require the reader to print the channel the `toml`
//! crate sees, and require all three consumers to agree on whether a generated
//! document is acceptable.

use anyhow::{Result, ensure};
use proptest::prelude::*;

use super::toolchain_reader::{consumer_outputs, resolver_script, run_consumer, run_resolver};

/// Valid TOML fragments the reader must ignore or extract around. Every key
/// and table is distinct, so any subset is valid TOML.
const EXTRAS: [&str; 10] = [
    "",
    "# a comment",
    "profile = \"minimal\"",
    "components = [\"rustfmt\", \"clippy\"]",
    "targets = [\"x86_64-unknown-linux-gnu\"]",
    "notes = [\"[\", \"]\"]",
    "comment_like = \"value # not a comment\"",
    "literal_profile = 'literal'",
    "[other]\nkey = \"value\"",
    "escaped = \"a\\\"b\"",
];

/// Build a document from a dated channel and a generated set of fragments.
///
/// A repeated index is included once, so the guess list can draw duplicates
/// without making the generated TOML invalid by repeating a key or table.
fn generated_document(year: u32, month: u32, day: u32, extras: &[u8]) -> String {
    let mut lines = vec![
        "# generated".to_owned(),
        "[toolchain]".to_owned(),
        format!("channel = \"nightly-{year:04}-{month:02}-{day:02}\""),
    ];
    let mut seen = [false; EXTRAS.len()];
    for raw in extras {
        if let Some(flag) = seen.get_mut(usize::from(*raw)) {
            *flag = true;
        }
    }
    lines.extend(
        EXTRAS
            .iter()
            .zip(seen)
            .filter(|(_, selected)| *selected)
            .map(|(extra, _)| (*extra).to_owned()),
    );
    lines.push(String::new());
    lines.join("\n")
}

/// The reader's stdout when it accepts, or `None` when it refuses.
fn accepted_channel(document: &str) -> Result<Option<String>> {
    let output = run_consumer(
        "bash scripts/read-toolchain-channel.sh rust-toolchain.toml",
        Some(document),
    )?;
    if output.status.success() {
        Ok(Some(
            String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        ))
    } else {
        Ok(None)
    }
}

#[test]
fn the_reader_accepts_octal_looking_month_and_day() -> Result<()> {
    let document = "[toolchain]\nchannel = \"nightly-2030-08-09\"\n";
    let channel = accepted_channel(document)?;
    ensure!(
        channel.as_deref() == Some("nightly-2030-08-09"),
        "the reader should accept 08 and 09 without octal parsing, got {channel:?}"
    );
    Ok(())
}

#[test]
fn the_reader_accepts_boundary_four_digit_years() -> Result<()> {
    for year in ["0000", "0001", "9999"] {
        let channel = format!("nightly-{year}-01-02");
        let document = format!("[toolchain]\nchannel = \"{channel}\"\n");
        let accepted = accepted_channel(&document)?;
        ensure!(
            accepted.as_deref() == Some(channel.as_str()),
            "the reader should accept the four-digit year {year}, got {accepted:?}"
        );
    }
    Ok(())
}

proptest! {
    #[test]
    fn the_reader_extracts_the_toml_channel_for_generated_documents(
        year in 0u32..10000,
        month in 1u32..13,
        day in 1u32..32,
        extras in proptest::collection::vec(0u8..10, 0..6),
    ) {
        let document = generated_document(year, month, day, &extras);
        let channel = accepted_channel(&document)
            .expect("run the reader")
            .expect("the reader should accept a supported document");
        let parsed: toml::Value = document
            .parse()
            .expect("a generated supported document must be valid TOML");
        let expected = parsed
            .get("toolchain")
            .and_then(|toolchain| toolchain.get("channel"))
            .and_then(toml::Value::as_str)
            .expect("the generated document should name a channel");
        assert_eq!(
            channel, expected,
            "the reader must print the channel the toml crate sees for `{document}`"
        );
    }

    #[test]
    fn the_three_consumers_agree_on_generated_documents(
        year in 0u32..10000,
        month in 0u32..100,
        day in 0u32..100,
        extras in proptest::collection::vec(0u8..10, 0..6),
        duplicate in any::<bool>(),
    ) {
        let mut document = generated_document(year, month, day, &extras);
        if duplicate {
            document.push_str("[toolchain]\nchannel = \"nightly-2031-03-04\"\n");
        }
        let script = resolver_script().expect("read the resolver body");
        let (resolver_ok, exported) = run_resolver(&script, Some(&document))
            .expect("run the resolver over a generated document");
        let outputs = consumer_outputs(Some(&document))
            .expect("run the two directory-based consumers");
        let [reader, pinned] = outputs.as_slice() else {
            panic!("consumer_outputs should return the reader and pinned_toolchain");
        };
        let reader_ok = reader.1.status.success();
        let pinned_ok = pinned.1.status.success();
        assert_eq!(
            resolver_ok, reader_ok,
            "resolver and reader disagree on `{document}` (exported `{exported}`)"
        );
        assert_eq!(
            reader_ok, pinned_ok,
            "reader and pinned_toolchain disagree on `{document}`"
        );
    }
}
