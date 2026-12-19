//! Built-in call template implementations ("meta-blocks").
//!
//! Call blocks (`::name`, optionally with an indented body) invoke
//! templates during expansion. The block expander ([`crate::expand`])
//! dispatches call blocks by template name through an
//! [`ExpanderRegistry`].
//!
//! The built-in templates are called meta-blocks. `register_meta_blocks`
//! registers them when a registry is created, so external registrations
//! can override a meta-block by registering the same name afterwards.
//!
//! The core meta-templates are:
//! `element`, `style`, `text`, `inline`, `if`, `each`, `rows`, `problem`,
//! `guard` and `variants`. Built-in content primitives live in `blocks`, while
//! the standard component templates are OrionML template pages embedded from
//! the crate's `stdlib/` directory.

mod args;
mod blocks;
mod body;
mod control;
mod each;
mod guard;
mod inline;
mod page;
pub mod pages;
mod problem;
mod rows;
mod sections;
mod style;
mod variants;
mod wrapper;

use crate::expand::registry::ExpanderRegistry;

pub(crate) use guard::collapse_guards;
pub(crate) use page::expand_unregistered;

/// Builds a structured block diagnostic for the call node currently expanded.
pub(crate) fn call_diagnostic(
    ctx: &crate::expand::ExpandContext,
    kind: crate::syntax::ast::DiagnosticKind,
    why: impl Into<String>,
    content: Option<String>,
) -> crate::syntax::ast::Fragment {
    use crate::syntax::ast::{BlockKind, Fragment, Node};
    let header = match ctx.arena.get(ctx.id).map(|node| node.get()) {
        Some(Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            ..
        }) => Some(header),
        _ => None,
    };
    let name = header.map(|header| header.name.clone());
    let params = header
        .map(|header| echo_params(ctx, header))
        .unwrap_or_default();
    Fragment::leaf(Node::Diagnostic {
        kind,
        name,
        params,
        why: why.into(),
        content,
    })
}

/// Resolves call arguments for diagnostic parameter echo.
pub(crate) fn echo_params(
    ctx: &crate::expand::ExpandContext,
    header: &crate::syntax::call::CallHeader,
) -> Vec<(String, String)> {
    header
        .args
        .iter()
        .map(|arg| {
            let value = match &arg.value {
                None => "on".to_string(),
                Some(value) => value.resolve(&ctx.env.scope).unwrap_or_default(),
            };
            (arg.key.clone(), value)
        })
        .collect()
}

/// Registers the built-in meta-blocks in `registry`.
///
/// Called first when an [`ExpanderRegistry`] is created: meta-blocks are in
/// the registry before any external registration, so external callers can
/// override them by registering the same name.
pub(crate) fn register_meta_blocks(registry: &mut ExpanderRegistry) {
    registry.register_fragments("element", wrapper::expand_element);
    registry.register_fragments("style", wrapper::expand_style);
    registry.register_fragments("text", inline::expand_text);
    registry.register_fragments("inline", inline::expand_inline);
    registry.register_fragments("if", control::expand_if);
    registry.register_fragments("each", each::expand_each);
    registry.register_fragments("rows", rows::expand_rows);
    registry.register_fragments("problem", problem::expand_problem);
    registry.register_fragments("guard", guard::expand_guard);
    registry.register_fragments("variants", variants::expand_variants);
    blocks::register(registry);
}

#[cfg(test)]
mod test;
