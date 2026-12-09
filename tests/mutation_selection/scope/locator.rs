//! Find the syntactic items a mutation can belong to.
//!
//! Functions, methods, constants, and statics are the items `cargo-mutants`
//! attributes mutations to. Each candidate keeps the item's line range and the
//! byte range that a poison will replace: a block's interior for a function, or
//! an initializer expression for a constant.
//!
//! The traversal is syntax-only. Attributes are carried by the item's own span,
//! which is why a record's reported function start line can be matched exactly;
//! no predicate is evaluated.

use std::ops::Range;

use anyhow::{Context, Result, ensure};
use proc_macro2::Span as TokenSpan;
use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::mutation_selection::source;

/// A syntactic item that can contain a mutation.
#[derive(Debug, Clone)]
pub(super) struct Candidate {
    /// Identifier of the function, constant, or static.
    pub(super) label: String,
    /// Byte range of the whole item.
    pub(super) item: Range<usize>,
    /// First line of the item, including its attributes.
    pub(super) item_start: usize,
    /// Byte range to poison.
    pub(super) body: Range<usize>,
}

/// Whether the poisoned range is a block's interior or an initializer expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BodyKind {
    /// A function body, whose braces stay in place.
    Block,
    /// A constant's initializer expression, replaced as a whole.
    Expression,
}

/// The byte ranges of one item and the body that will be poisoned.
struct Placement {
    /// Byte range of the whole item.
    item: Range<usize>,
    /// Byte range to replace.
    body: Range<usize>,
    /// How to replace the range.
    kind: BodyKind,
}

/// Collect every function, constant, and static item in `source`.
///
/// # Errors
///
/// Returns an error when the source does not parse, when a span cannot be
/// mapped onto the source, or when no item is found at all.
pub(super) fn collect(source: &str) -> Result<Vec<Candidate>> {
    let syntax: syn::File = syn::parse_str(source).context("parse the source")?;
    let mut collector = Collector {
        source,
        candidates: Vec::new(),
        failure: None,
    };
    collector.visit_file(&syntax);
    if let Some(failure) = collector.failure {
        return Err(failure.context("collect the syntactic items"));
    }
    ensure!(
        !collector.candidates.is_empty(),
        "the file contains no function or constant item to attribute a mutation to"
    );
    Ok(collector.candidates)
}

/// Collect every function, constant, and static item in a file.
struct Collector<'a> {
    /// The file's text, for turning spans into lines.
    source: &'a str,
    /// Items found so far.
    candidates: Vec<Candidate>,
    /// The first span that could not be converted.
    failure: Option<anyhow::Error>,
}

impl Collector<'_> {
    /// Remember a failure without stopping the traversal.
    fn record(&mut self, result: Result<()>) {
        if self.failure.is_none()
            && let Err(error) = result
        {
            self.failure = Some(error);
        }
    }

    /// Record a function with a block body.
    fn function(&mut self, label: String, span: TokenSpan, block: &syn::Block) {
        let placement = Placement {
            item: span.byte_range(),
            body: block.span().byte_range(),
            kind: BodyKind::Block,
        };
        let recorded = self.push(label, placement);
        self.record(recorded);
    }

    /// Record an item whose initializer expression is replaceable as a whole.
    fn initializer(&mut self, label: String, span: TokenSpan, body: TokenSpan) {
        let placement = Placement {
            item: span.byte_range(),
            body: body.byte_range(),
            kind: BodyKind::Expression,
        };
        let recorded = self.push(label, placement);
        self.record(recorded);
    }

    /// Push a candidate after checking that its ranges lie on the source.
    fn push(&mut self, label: String, placement: Placement) -> Result<()> {
        ensure!(
            placement.item.start < placement.item.end && placement.body.start < placement.body.end,
            "the syntactic item `{label}` has an empty span"
        );
        let interior = match placement.kind {
            BodyKind::Block => {
                let open = self
                    .source
                    .as_bytes()
                    .get(placement.body.start)
                    .context("a block body starts outside the source")?;
                let close = self
                    .source
                    .as_bytes()
                    .get(placement.body.end.saturating_sub(1))
                    .context("a block body ends outside the source")?;
                ensure!(
                    *open == b'{' && *close == b'}',
                    "the item `{label}` is recorded as a block but its span is not \
                     delimited by braces"
                );
                placement.body.start.saturating_add(1)..placement.body.end.saturating_sub(1)
            }
            BodyKind::Expression => placement.body,
        };
        self.candidates.push(Candidate {
            label,
            item_start: source::line(self.source, placement.item.start)?,
            item: placement.item,
            body: interior,
        });
        Ok(())
    }
}

impl<'ast> Visit<'ast> for Collector<'_> {
    /// Record an item function, then keep descending into it.
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.function(node.sig.ident.to_string(), node.span(), &node.block);
        syn::visit::visit_item_fn(self, node);
    }

    /// Record an inherent or trait-impl method.
    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.function(node.sig.ident.to_string(), node.span(), &node.block);
        syn::visit::visit_impl_item_fn(self, node);
    }

    /// Record a trait method's default body.
    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if let Some(block) = &node.default {
            self.function(node.sig.ident.to_string(), node.span(), block);
        }
        syn::visit::visit_trait_item_fn(self, node);
    }

    /// Record a constant's initializer.
    fn visit_item_const(&mut self, node: &'ast syn::ItemConst) {
        self.initializer(node.ident.to_string(), node.span(), node.expr.span());
        syn::visit::visit_item_const(self, node);
    }

    /// Record a static's initializer.
    fn visit_item_static(&mut self, node: &'ast syn::ItemStatic) {
        self.initializer(node.ident.to_string(), node.span(), node.expr.span());
        syn::visit::visit_item_static(self, node);
    }

    /// Record an associated constant's initializer.
    fn visit_impl_item_const(&mut self, node: &'ast syn::ImplItemConst) {
        self.initializer(node.ident.to_string(), node.span(), node.expr.span());
        syn::visit::visit_impl_item_const(self, node);
    }

    /// Record a trait constant's default initializer.
    fn visit_trait_item_const(&mut self, node: &'ast syn::TraitItemConst) {
        if let Some((_equals, default)) = &node.default {
            self.initializer(node.ident.to_string(), node.span(), default.span());
        }
        syn::visit::visit_trait_item_const(self, node);
    }
}
