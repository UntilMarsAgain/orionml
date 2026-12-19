//! Natural block expander: parses a natural block's text content into a
//! paragraph whose children are the inline syntax tree.

use crate::syntax::ast::{Fragment, Node};
use crate::syntax::inline::parse_inline;

use super::context::ExpandContext;

/// Natural block expander: expands a natural block one level into a
/// [`Node::Paragraph`] whose children are the parsed inline nodes.
pub(super) fn expand_natural(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some(Node::UnexpandedBlock { content, .. }) = ctx.arena.get(ctx.id).map(|n| n.get()) else {
        return Vec::new();
    };

    let text = paragraph_text(content);
    let children = parse_inline(&text);
    vec![Fragment::new(Node::Paragraph, children)]
}

/// Normalizes a natural block's raw content into paragraph text: strips each
/// line's leading indentation and the block's trailing line terminator.
fn paragraph_text(content: &str) -> String {
    let content = content.strip_suffix('\n').unwrap_or(content);
    content
        .split('\n')
        .map(|line| line.trim_start_matches(&[' ', '\t'][..]))
        .collect::<Vec<_>>()
        .join("\n")
}
