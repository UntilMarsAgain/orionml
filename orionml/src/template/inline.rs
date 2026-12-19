//! `::text` and `::inline`: literal/inline content meta-templates.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::inline::parse_inline_with_scope;

use super::args::{self, call_parts};

pub(super) fn expand_text(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    if let Some(arg) = header.args.first() {
        return args::error_fragments(format!(
            "`::text` does not accept parameters (got `{}`)",
            arg.key
        ));
    }
    let text = body.trim();
    if text.is_empty() {
        return args::error_fragments("content is empty: `::text` needs some text");
    }
    vec![Fragment::new(
        Node::InlineContent,
        vec![Fragment::leaf(Node::Text {
            content: text.to_string(),
        })],
    )]
}

pub(super) fn expand_inline(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    if let Some(arg) = header.args.first() {
        return args::error_fragments(format!(
            "`::inline` does not accept parameters (got `{}`)",
            arg.key
        ));
    }
    let text = body.trim();
    if text.is_empty() {
        return args::error_fragments("content is empty: `::inline` needs some text");
    }
    if text.contains("\n\n") {
        return args::error_fragments(
            "`::inline` only accepts a single paragraph of inline content",
        );
    }
    let children = parse_inline_with_scope(text, &ctx.env.scope, ctx.env.recognize_placeholders);
    vec![Fragment::new(Node::InlineContent, children)]
}
