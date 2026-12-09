//! Neutralize item-level `#[mutants::skip]` attributes for one observation.
//!
//! `cargo-mutants` honours `mutants::skip` wherever it appears: on a function,
//! an `impl`, a trait, a module, a file's inner attribute, a constant, or even
//! an expression, and nested inside `cfg_attr` without evaluating the
//! condition. The counterfactual therefore has to disable every occurrence,
//! not the two occurrences in the graph module.
//!
//! A same-width rename is what keeps the counterfactual comparable: deleting
//! the attribute or its line would shift every later source coordinate, so a
//! record's span would no longer line up with the effective inventory. The
//! token stream is the locator, so a comment or a string that mentions
//! `mutants::skip` is not an edit site, and no Rust semantics are interpreted.

use anyhow::{Context, Result, ensure};
use proc_macro2::{Group, Span, TokenStream, TokenTree};

use super::source;

/// One `mutants::skip` occurrence in the original source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Marker {
    /// One-based line of the `skip` identifier.
    pub line: usize,
    /// One-based character column of the `skip` identifier.
    pub column: usize,
}

/// Source with every `mutants::skip` token renamed, plus the edit sites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neutralized {
    /// The rewritten source, with every coordinate unchanged.
    pub source: String,
    /// Where each `skip` token was in the original source.
    pub markers: Vec<Marker>,
}

/// Rename every `mutants::skip` token in `original` to the same-width `skix`.
///
/// `skix` is not a member of the `mutants` crate, so the pinned tool no longer
/// recognizes the attribute. The renamed token is never compiled: the
/// counterfactual tree is only enumerated with `--list`.
///
/// # Errors
///
/// Returns an error when the source does not tokenize, when a token's span
/// cannot be mapped back to the source, or when the edit moves a coordinate.
pub fn neutralize(original: &str) -> Result<Option<Neutralized>> {
    let stream: TokenStream = original.parse().map_err(|error| {
        anyhow::anyhow!("tokenize the source to locate `mutants::skip`: {error}")
    })?;
    let mut spans = Vec::new();
    collect_skip_spans(&stream, &mut spans);
    if spans.is_empty() {
        return Ok(None);
    }

    let mut ranges = Vec::with_capacity(spans.len());
    for span in spans {
        let range = span.byte_range();
        let token = original
            .get(range.clone())
            .with_context(|| format!("the span {range:?} does not lie on the source"))?;
        ensure!(
            token == "skip",
            "a `mutants::skip` path's final token is {token:?}, not `skip`; the \
             locator and the source disagree"
        );
        ranges.push(range);
    }
    ranges.sort_by_key(|range| range.start);

    let edited = rename(&ranges, original)?;
    source::ensure_coordinates_preserved(original, &edited)?;
    let mut markers = Vec::with_capacity(ranges.len());
    for range in &ranges {
        let position = source::position(original, range.start)?;
        markers.push(Marker {
            line: position.line,
            column: position.column,
        });
    }
    Ok(Some(Neutralized {
        source: edited,
        markers,
    }))
}

/// Push the span of every `skip` token in a `mutants::skip` path token tree.
fn collect_skip_spans(stream: &TokenStream, found: &mut Vec<Span>) {
    let tokens = tokens_of(stream);
    found.extend(skip_spans_in(&tokens));
    for group in groups_in(&tokens) {
        collect_skip_spans(&group.stream(), found);
    }
}

/// The stream's tokens, so overlapping windows can be read.
fn tokens_of(stream: &TokenStream) -> Vec<TokenTree> {
    stream.clone().into_iter().collect()
}

/// The span of every `mutants::skip` path in one token sequence.
fn skip_spans_in(tokens: &[TokenTree]) -> Vec<Span> {
    tokens.windows(4).filter_map(skip_path_span).collect()
}

/// Every delimiter group in `tokens`, for the recursive descent.
fn groups_in(tokens: &[TokenTree]) -> impl Iterator<Item = &Group> + '_ {
    tokens.iter().filter_map(|token| match token {
        TokenTree::Group(group) => Some(group),
        _ => None,
    })
}

/// The span of `skip` when `window` is exactly the path `mutants::skip`.
fn skip_path_span(window: &[TokenTree]) -> Option<Span> {
    let [
        TokenTree::Ident(first),
        TokenTree::Punct(first_colon),
        TokenTree::Punct(second_colon),
        TokenTree::Ident(last),
    ] = window
    else {
        return None;
    };
    if first != "mutants" {
        return None;
    }
    if first_colon.as_char() != ':' || second_colon.as_char() != ':' {
        return None;
    }
    (last == "skip").then_some(last.span())
}

/// Replace every four-byte range in `ranges` with `skix`.
fn rename(ranges: &[std::ops::Range<usize>], original: &str) -> Result<String> {
    let mut edited = String::with_capacity(original.len());
    let mut cursor = 0_usize;
    for range in ranges {
        let unchanged = original
            .get(cursor..range.start)
            .with_context(|| format!("the edit range {range:?} is out of order"))?;
        edited.push_str(unchanged);
        edited.push_str("skix");
        cursor = range.end;
    }
    let tail = original
        .get(cursor..)
        .context("the final edit range runs past the source")?;
    edited.push_str(tail);
    Ok(edited)
}

#[cfg(test)]
mod tests {
    //! Every supported attribute position is found, and nothing else is edited.

    use super::{Marker, neutralize};
    use crate::mutation_selection::source;

    #[test]
    fn a_direct_attribute_is_renamed_without_moving_coordinates() {
        let original = "fn a() {}\n#[mutants::skip]\nfn b() {}\n";
        let result = neutralize(original)
            .expect("the source tokenizes")
            .expect("the attribute is present");

        assert_eq!(
            result.source, "fn a() {}\n#[mutants::skix]\nfn b() {}\n",
            "only the `skip` token may change"
        );
        assert_eq!(
            result.markers,
            vec![Marker {
                line: 2,
                column: 12
            }],
            "the marker must name the `skip` token's original position"
        );
        source::ensure_coordinates_preserved(original, &result.source)
            .expect("the rename must preserve every coordinate");
    }

    #[test]
    fn a_nested_cfg_attr_attribute_is_renamed() {
        let original = "#[cfg_attr(kani, mutants::skip)]\nfn proof_only() {}\n";
        let result = neutralize(original)
            .expect("the source tokenizes")
            .expect("the nested attribute is present");

        assert_eq!(
            result.source, "#[cfg_attr(kani, mutants::skix)]\nfn proof_only() {}\n",
            "the nested skip token must be renamed too"
        );
    }

    #[test]
    fn an_inner_file_attribute_is_renamed() {
        let original = "#![mutants::skip]\nfn a() {}\n";
        let result = neutralize(original)
            .expect("the source tokenizes")
            .expect("the inner attribute is present");

        assert_eq!(
            result.source, "#![mutants::skix]\nfn a() {}\n",
            "a file-level skip must be neutralized"
        );
    }

    #[test]
    fn comments_strings_and_other_attributes_are_left_alone() {
        let original = concat!(
            "// #[mutants::skip]\n",
            "const TEXT: &str = \"#[mutants::skip]\";\n",
            "#[must_use]\n",
            "fn a() {}\n",
        );
        assert!(
            neutralize(original)
                .expect("the source tokenizes")
                .is_none(),
            "only real attribute paths may be edited"
        );
    }

    #[test]
    fn many_attributes_are_all_renamed() {
        let original = "#[mutants::skip]\nfn a() {}\n#[mutants::skip]\nfn b() {}\n";
        let result = neutralize(original)
            .expect("the source tokenizes")
            .expect("both attributes are present");

        assert_eq!(result.markers.len(), 2, "both skip tokens must be recorded");
        assert_eq!(
            result.source.matches("mutants::skix").count(),
            2,
            "both tokens must be renamed"
        );
        assert!(
            !result.source.contains("mutants::skip"),
            "no skip token may remain"
        );
    }

    #[test]
    fn an_unrelated_mutants_path_is_not_renamed() {
        let original = "#[mutants::other]\nfn a() {}\n";
        assert!(
            neutralize(original)
                .expect("the source tokenizes")
                .is_none(),
            "a different member of the crate must not be edited"
        );
    }
}
