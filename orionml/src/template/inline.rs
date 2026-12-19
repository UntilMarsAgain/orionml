//! `::text` and `::inline`: literal/inline content meta-templates.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::inline::parse_inline_with_scope;

use super::args::{self, call_parts};
use crate::syntax::scope::resolve_placeholders_literal;

pub(super) fn expand_text(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    if let Some(arg) = header.args.first() {
        return args::error_fragments(
            ctx,
            format!("`::text` does not accept parameters (got `{}`)", arg.key),
        );
    }
    let text = body.trim();
    if text.is_empty() {
        return args::error_fragments(ctx, "content is empty: `::text` needs some text");
    }
    let content = resolve_placeholders_literal(text, &ctx.env.scope);
    vec![Fragment::new(
        Node::InlineContent,
        vec![Fragment::leaf(Node::Text { content })],
    )]
}

pub(super) fn expand_inline(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    if let Some(arg) = header.args.first() {
        return args::error_fragments(
            ctx,
            format!("`::inline` does not accept parameters (got `{}`)", arg.key),
        );
    }
    let text = body.trim();
    if text.is_empty() {
        return args::error_fragments(ctx, "content is empty: `::inline` needs some text");
    }
    if text.contains("\n\n") {
        return args::error_fragments(
            ctx,
            "`::inline` only accepts a single paragraph of inline content",
        );
    }
    let children = parse_inline_with_scope(text, &ctx.env.scope, ctx.env.recognize_placeholders);
    vec![Fragment::new(Node::InlineContent, children)]
}
