//! Identify the implementations the mutation-selection contract is about.
//!
//! This module answers one question: *where are the designated implementations
//! in this copy of the graph module?* It does **not** decide whether
//! `cargo-mutants` selects them. Selection is observed from the tool; this is
//! only the map from a tool record's source coordinates back to the
//! implementation it falls inside.
//!
//! The distinction matters. An earlier version of this contract modelled
//! cargo-mutants' selection rules — exclusion inheritance, cfg satisfiability,
//! display names — and became a second implementation of the tool that the
//! tests then validated against itself. What remains is deliberately narrow: a
//! fixed table of fourteen named methods, a gate discriminator for the direct
//! `cfg(kani)` / `cfg(not(kani))` pairs this repository writes, and a span.
//!
//! Nothing here interprets `cfg_attr`, nested `all`/`any`/`not`, or arbitrary
//! cfg expressions. A subject that cannot be identified, or a table that
//! matches anything other than exactly one implementation per entry, is a
//! setup failure: the test needs updating, and silence would be worse.

use anyhow::{Context, Result, bail, ensure};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{Attribute, ImplItem, Item, ItemImpl, Meta, MetaList, Type};

/// Which role a designated implementation plays in the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Exists only under `cfg(kani)`; must be absent from the ordinary lane.
    ProofOnly,
    /// The `cfg(not(kani))` counterpart of a proof-only implementation; must
    /// stay selected.
    ProductionTwin,
    /// Ordinary graph logic with no Kani variant; must stay selected.
    Shared,
}

/// The `cfg` gate written directly on a designated implementation.
///
/// Only the two forms this file actually uses are recognised. A designated
/// method carrying anything else is a setup failure, not a silent `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// `#[cfg(kani)]`.
    Kani,
    /// `#[cfg(not(kani))]`.
    NotKani,
    /// No `cfg` attribute.
    None,
}

/// One designated implementation, located in a particular copy of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// Human-readable name, used in failure diagnostics only.
    pub label: &'static str,
    /// The role this implementation plays.
    pub kind: Kind,
    /// Gate written on the item.
    pub gate: Gate,
    /// First line of the implementation, 1-based.
    pub start: usize,
    /// Last line of the implementation, 1-based.
    pub end: usize,
}

/// The designated implementations, as `(method, gate, kind, label)`.
///
/// This is the whole of the contract's subject matter. `output_index` appears
/// only as a proof-only implementation: it has no production counterpart,
/// because the production duplicate-output scan reads the target map directly.
///
/// The former Kani duplicates of `edge_id_for_output` and `target_for_output`
/// were consolidated into the shared `stored_output` and
/// `edge_entry_for_output` implementations. Those four are ordinary logic the
/// lane must keep mutating; only `insert_edge` and `output_index` remain
/// proof-only.
pub const DESIGNATED: [(&str, Gate, Kind, &str); 14] = [
    (
        "insert_edge",
        Gate::Kani,
        Kind::ProofOnly,
        "insert_edge (kani)",
    ),
    (
        "output_index",
        Gate::Kani,
        Kind::ProofOnly,
        "output_index (kani)",
    ),
    (
        "insert_edge",
        Gate::NotKani,
        Kind::ProductionTwin,
        "insert_edge (production)",
    ),
    (
        "edge_id_for_output",
        Gate::None,
        Kind::Shared,
        "edge_id_for_output",
    ),
    ("stored_output", Gate::None, Kind::Shared, "stored_output"),
    (
        "target_for_output",
        Gate::None,
        Kind::Shared,
        "target_for_output",
    ),
    (
        "edge_entry_for_output",
        Gate::None,
        Kind::Shared,
        "edge_entry_for_output",
    ),
    (
        "insert_canonical_edge",
        Gate::None,
        Kind::Shared,
        "insert_canonical_edge",
    ),
    (
        "index_output_aliases",
        Gate::None,
        Kind::Shared,
        "index_output_aliases",
    ),
    ("index_output", Gate::None, Kind::Shared, "index_output"),
    (
        "replace_edge_for_output",
        Gate::None,
        Kind::Shared,
        "replace_edge_for_output",
    ),
    // `duplicate_output` is gated to production rather than ungated, but it is
    // still ordinary logic the lane must keep mutating: the gate says which
    // build sees it, not that it is proof-only.
    (
        "duplicate_output",
        Gate::NotKani,
        Kind::Shared,
        "duplicate_output",
    ),
    ("edge_count", Gate::None, Kind::Shared, "edge_count"),
    ("output_count", Gate::None, Kind::Shared, "output_count"),
];

/// Locate every designated implementation in `source`.
///
/// # Errors
///
/// Returns an error when `source` does not parse, when a designated method is
/// absent, or when an entry matches more than one implementation. All three
/// mean the contract no longer describes the file, which must fail rather than
/// pass on a subject it never found.
pub fn locate(source: &str) -> Result<Vec<Subject>> {
    let file: syn::File = syn::parse_str(source).context("parse the graph module")?;
    let mut found = Vec::new();
    for entry in &file.items {
        let Item::Impl(block) = entry else {
            continue;
        };
        if !is_build_graph(block) {
            continue;
        }
        collect(block, &mut found)?;
    }

    for (method, gate, kind, label) in DESIGNATED {
        let matches: Vec<&Subject> = found
            .iter()
            .filter(|subject| subject.label == label)
            .collect();
        ensure!(
            matches.len() == 1,
            "the designated implementation `{label}` must appear exactly once in \
             `{}`, found {}; the contract's subject table needs updating",
            method,
            matches.len()
        );
        let Some(subject) = matches.first() else {
            bail!("`{label}` disappeared between the length check and its use");
        };
        ensure!(
            subject.kind == kind && subject.gate == gate,
            "`{label}` is declared in the table as {kind:?}/{gate:?} but the \
             source has {:?}/{:?}; the table and the file disagree",
            subject.kind,
            subject.gate
        );
    }
    Ok(found)
}

/// True when `block` is an inherent `impl BuildGraph`.
fn is_build_graph(block: &ItemImpl) -> bool {
    block.trait_.is_none() && type_name(&block.self_ty).as_deref() == Some("BuildGraph")
}

/// The last path segment of a type, when it has one.
fn type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .map(|segment| segment.ident.to_string()),
        _ => None,
    }
}

/// Push every designated method of `block` into `found`.
fn collect(block: &ItemImpl, found: &mut Vec<Subject>) -> Result<()> {
    for item in &block.items {
        let ImplItem::Fn(method) = item else {
            continue;
        };
        let name = method.sig.ident.to_string();
        let gate = gate_of(&method.attrs)?;
        let Some((_, _, kind, label)) = DESIGNATED
            .iter()
            .find(|(wanted, gate_wanted, _, _)| *wanted == name && *gate_wanted == gate)
        else {
            continue;
        };
        let span = method.span();
        found.push(Subject {
            label,
            kind: *kind,
            gate,
            start: span.start().line,
            end: span.end().line,
        });
    }
    Ok(())
}

/// The gate written directly on `attrs`.
///
/// # Errors
///
/// Returns an error for any `cfg` form other than the two recognised ones, so
/// an unrecognised gate is reported rather than silently treated as ungated.
fn gate_of(attrs: &[Attribute]) -> Result<Gate> {
    for attr in attrs {
        if let Some(gate) = gate_from(attr)? {
            return Ok(gate);
        }
    }
    Ok(Gate::None)
}

/// The gate written by one attribute, or `None` when it is not a `cfg`.
///
/// # Errors
///
/// Returns an error when the attribute is a `cfg` whose predicate is neither
/// `kani` nor `not(kani)`.
fn gate_from(attr: &Attribute) -> Result<Option<Gate>> {
    let Some(list) = cfg_list(attr) else {
        return Ok(None);
    };
    let predicate = parse_predicate(list, attr)?;
    if predicate.path().is_ident("kani") {
        return Ok(Some(Gate::Kani));
    }
    if is_not_kani(&predicate) {
        return Ok(Some(Gate::NotKani));
    }
    bail!(
        "a designated method carries a cfg this contract does not identify: \
         `{}`; only direct `cfg(kani)` and `cfg(not(kani))` are recognised",
        tokens(attr)
    );
}

/// Return the list of a `cfg(...)` attribute.
fn cfg_list(attr: &Attribute) -> Option<&MetaList> {
    match &attr.meta {
        Meta::List(list) if list.path.is_ident("cfg") => Some(list),
        _ => None,
    }
}

/// Parse the predicate inside a `cfg(...)` list.
///
/// # Errors
///
/// Returns an error when the predicate does not parse as metadata.
fn parse_predicate(list: &MetaList, attr: &Attribute) -> Result<Meta> {
    syn::parse2::<Meta>(list.tokens.clone()).with_context(|| {
        format!(
            "parse a cfg predicate on a designated method: {}",
            tokens(attr)
        )
    })
}

/// True when `predicate` is exactly `not(kani)`.
fn is_not_kani(predicate: &Meta) -> bool {
    let Meta::List(inner) = predicate else {
        return false;
    };
    if !inner.path.is_ident("not") {
        return false;
    }
    // Parsing one identifier, rather than walking nested metadata, rejects
    // `not(kani, test)` and `not(test, kani)` alike: neither is the direct
    // form this locator claims to understand.
    syn::parse2::<syn::Ident>(inner.tokens.clone()).is_ok_and(|ident| ident == "kani")
}

/// Render an attribute for a diagnostic.
fn tokens(attr: &Attribute) -> String {
    attr.to_token_stream().to_string()
}

/// The subject whose lines contain `line`, if any.
///
/// Attribution is by containment of the record's own start line: a mutation
/// site inside an implementation belongs to it. Implementations do not
/// overlap, so at most one can match.
#[must_use]
pub fn containing(subjects: &[Subject], line: usize) -> Option<&Subject> {
    subjects
        .iter()
        .find(|subject| (subject.start..=subject.end).contains(&line))
}

#[cfg(test)]
mod tests {
    //! Unit tests for the narrow cfg-gate reader.

    use syn::{Attribute, parse_quote};

    use super::{Gate, gate_of};

    #[test]
    fn gate_of_reads_the_direct_gates() {
        let kani: Vec<Attribute> = vec![parse_quote!(#[cfg(kani)])];
        let production: Vec<Attribute> = vec![parse_quote!(#[cfg(not(kani))])];
        let plain: Vec<Attribute> = vec![parse_quote!(#[must_use])];

        assert_eq!(
            gate_of(&kani).expect("cfg(kani) must be recognised"),
            Gate::Kani,
            "cfg(kani) must map to the Kani gate"
        );
        assert_eq!(
            gate_of(&production).expect("cfg(not(kani)) must be recognised"),
            Gate::NotKani,
            "cfg(not(kani)) must map to the production gate"
        );
        assert_eq!(
            gate_of(&plain).expect("an unrelated attribute is ungated"),
            Gate::None,
            "an attribute that is not a cfg must leave the item ungated"
        );
    }

    #[test]
    fn gate_of_rejects_a_cfg_it_does_not_recognise() {
        let any: Vec<Attribute> = vec![parse_quote!(#[cfg(any(kani, test))])];
        let mixed: Vec<Attribute> = vec![parse_quote!(#[cfg(not(test, kani))])];

        for attrs in [&any, &mixed] {
            let error = gate_of(attrs).expect_err("an unrecognised cfg must fail");
            assert!(
                error.to_string().contains("does not identify"),
                "the error must name the unrecognised cfg: {error}"
            );
        }
    }
}
